use anyhow::Result;
use colored::*;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime};
use warp::http::StatusCode;
use warp::reject::Reject;
use warp::{Filter, Rejection, Reply};

use crate::portfolio::manager::PortfolioSummary;
use crate::portfolio::PortfolioManager;
use crate::storage::{LocalStorage, PriceHistoryStore};

const CACHE_TTL: Duration = Duration::from_secs(60);

// ── API response types ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioApiResponse {
    pub timestamp: String,
    pub total_value_usd: f64,
    pub total_value_eth: f64,
    pub eth_price_usd: f64,
    pub total_invested_usd: f64,
    pub total_profit_loss_usd: f64,
    pub total_profit_loss_pct: f64,
    pub holdings: Vec<HoldingApiResponse>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HoldingApiResponse {
    pub token_symbol: String,
    pub token_name: String,
    pub coingecko_id: String,
    pub amount: f64,
    pub average_buy_price_usd: f64,
    pub current_price_usd: f64,
    pub current_price_eth: f64,
    pub total_invested_usd: f64,
    pub current_value_usd: f64,
    pub current_value_eth: f64,
    pub profit_loss_usd: f64,
    pub profit_loss_pct: f64,
    pub portfolio_percentage: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntryApiResponse {
    pub timestamp: String,
    pub token_symbol: String,
    pub coingecko_id: String,
    pub price_usd: f64,
    pub price_eth: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryApiResponse {
    pub entries: Vec<HistoryEntryApiResponse>,
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    error: String,
}

// ── Auth rejection type ───────────────────────────────────────────────────────

#[derive(Debug)]
struct Unauthorized;
impl Reject for Unauthorized {}

#[derive(Debug)]
struct InternalError(String);
impl Reject for InternalError {}

// ── API key management ────────────────────────────────────────────────────────

fn api_key_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("api_key.txt")
}

pub fn load_or_create_api_key(data_dir: &std::path::Path) -> Result<String> {
    let path = api_key_path(data_dir);
    if path.exists() {
        let key = std::fs::read_to_string(&path)?.trim().to_string();
        if !key.is_empty() {
            return Ok(key);
        }
    }
    let key = uuid::Uuid::new_v4().to_string();
    std::fs::write(&path, &key)?;
    Ok(key)
}

pub fn reset_api_key(data_dir: &std::path::Path) -> Result<String> {
    let key = uuid::Uuid::new_v4().to_string();
    std::fs::write(api_key_path(data_dir), &key)?;
    Ok(key)
}

// ── Warp filters ─────────────────────────────────────────────────────────────

fn with_auth(api_key: Arc<String>) -> impl Filter<Extract = (), Error = Rejection> + Clone {
    warp::header::<String>("x-api-key")
        .and(warp::any().map(move || api_key.clone()))
        .and_then(|supplied: String, expected: Arc<String>| async move {
            if supplied == expected.as_str() {
                Ok(())
            } else {
                Err(warp::reject::custom(Unauthorized))
            }
        })
        .untuple_one()
}

fn with_state(
    state: Arc<AppState>,
) -> impl Filter<Extract = (Arc<AppState>,), Error = Infallible> + Clone {
    warp::any().map(move || state.clone())
}

async fn handle_rejection(err: Rejection) -> Result<impl Reply, std::convert::Infallible> {
    let (code, message) = if err.find::<Unauthorized>().is_some() {
        (
            StatusCode::UNAUTHORIZED,
            "Unauthorized – invalid or missing X-API-Key header".to_string(),
        )
    } else if let Some(e) = err.find::<InternalError>() {
        (StatusCode::INTERNAL_SERVER_ERROR, e.0.clone())
    } else if err.find::<warp::reject::MethodNotAllowed>().is_some() {
        (
            StatusCode::METHOD_NOT_ALLOWED,
            "Method not allowed".to_string(),
        )
    } else {
        (StatusCode::NOT_FOUND, "Not found".to_string())
    };

    let json = warp::reply::json(&ErrorResponse { error: message });
    Ok(warp::reply::with_status(json, code))
}

// ── Read cache ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
struct SourceStamp {
    snapshot: Option<(SystemTime, u64)>,
    journal: Option<(SystemTime, u64)>,
}

#[derive(Clone)]
struct PriceSnapshot {
    prices: HashMap<String, Decimal>,
    eth_price_usd: Decimal,
    fetched_at: Instant,
}

#[derive(Default)]
struct PortfolioCache {
    response: Option<PortfolioApiResponse>,
    prices: Option<PriceSnapshot>,
    source_stamp: Option<SourceStamp>,
    built_at: Option<Instant>,
}

struct AppState {
    data_dir: PathBuf,
    cache: Arc<RwLock<PortfolioCache>>,
}

fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

fn portfolio_stamp(data_dir: &Path) -> SourceStamp {
    SourceStamp {
        snapshot: file_stamp(&data_dir.join("portfolio.json")),
        journal: file_stamp(&data_dir.join("transactions.jsonl")),
    }
}

fn fresh_response(cache: &PortfolioCache, stamp: &SourceStamp) -> Option<PortfolioApiResponse> {
    let response = cache.response.as_ref()?;
    let built_at = cache.built_at.as_ref()?;

    if built_at.elapsed() >= CACHE_TTL || cache.source_stamp.as_ref() != Some(stamp) {
        return None;
    }

    Some(response.clone())
}

fn as_f64(value: Decimal) -> f64 {
    value.to_f64().unwrap_or(0.0)
}

fn to_api_response(summary: PortfolioSummary) -> PortfolioApiResponse {
    let eth_price = summary.eth_price_usd;

    let holdings = summary
        .holdings
        .into_iter()
        .map(|h| {
            let current_price_eth = if eth_price > Decimal::ZERO {
                h.current_price / eth_price
            } else {
                Decimal::ZERO
            };
            let current_value_eth = if eth_price > Decimal::ZERO {
                h.current_value / eth_price
            } else {
                Decimal::ZERO
            };
            HoldingApiResponse {
                token_symbol: h.token_symbol,
                token_name: h.token_name,
                coingecko_id: h.coingecko_id,
                amount: as_f64(h.amount),
                average_buy_price_usd: as_f64(h.average_buy_price),
                current_price_usd: as_f64(h.current_price),
                current_price_eth: as_f64(current_price_eth),
                total_invested_usd: as_f64(h.total_invested),
                current_value_usd: as_f64(h.current_value),
                current_value_eth: as_f64(current_value_eth),
                profit_loss_usd: as_f64(h.profit_loss),
                profit_loss_pct: h.profit_loss_percentage,
                portfolio_percentage: h.portfolio_percentage,
            }
        })
        .collect();

    PortfolioApiResponse {
        timestamp: chrono::Utc::now().to_rfc3339(),
        total_value_usd: as_f64(summary.total_current_value),
        total_value_eth: as_f64(summary.total_current_value_eth),
        eth_price_usd: as_f64(eth_price),
        total_invested_usd: as_f64(summary.total_invested),
        total_profit_loss_usd: as_f64(summary.total_profit_loss),
        total_profit_loss_pct: summary.total_profit_loss_percentage,
        holdings,
    }
}

fn refresh_portfolio(
    state: &AppState,
    force_prices: bool,
    record_history: bool,
) -> Result<PortfolioApiResponse> {
    let stamp = portfolio_stamp(&state.data_dir);

    {
        let cache = state.cache.read().unwrap_or_else(|e| e.into_inner());
        if !force_prices {
            if let Some(response) = fresh_response(&cache, &stamp) {
                return Ok(response);
            }
        }
    }

    let mut cache = state.cache.write().unwrap_or_else(|e| e.into_inner());

    if !force_prices {
        if let Some(response) = fresh_response(&cache, &stamp) {
            return Ok(response);
        }
    }

    let manager = PortfolioManager::new()?;
    let ids = manager.price_ids();
    let cached_prices = cache.prices.clone();

    let need_fetch = force_prices
        || match &cached_prices {
            Some(p) => p.fetched_at.elapsed() >= CACHE_TTL,
            None => true,
        }
        || ids.iter().any(|id| match &cached_prices {
            Some(p) => !p.prices.contains_key(id),
            None => true,
        });

    let prices = if need_fetch {
        match manager.fetch_prices() {
            Ok((prices, eth_price_usd)) => {
                let snapshot = PriceSnapshot {
                    prices,
                    eth_price_usd,
                    fetched_at: Instant::now(),
                };
                cache.prices = Some(snapshot.clone());
                snapshot
            }
            Err(e) if !force_prices && cached_prices.is_some() => {
                eprintln!("Price refresh failed; using cached prices: {}", e);
                cached_prices.unwrap()
            }
            Err(e) => return Err(e),
        }
    } else {
        cached_prices.unwrap()
    };

    let summary = manager.get_summary_from_prices(&prices.prices, prices.eth_price_usd)?;

    if record_history {
        manager.record_price_history(&summary);
    }

    let response = to_api_response(summary);
    cache.response = Some(response.clone());
    cache.built_at = Some(Instant::now());
    cache.source_stamp = Some(stamp);

    Ok(response)
}

// ── Route helpers ────────────────────────────────────────────────────────────

fn build_history_response(symbol: Option<String>) -> Result<HistoryApiResponse> {
    let storage = LocalStorage::new()?;
    let history_store = PriceHistoryStore::new(storage.get_data_dir())?;
    let entries = history_store
        .get_history(symbol.as_deref())?
        .into_iter()
        .map(|entry| HistoryEntryApiResponse {
            timestamp: entry.timestamp.to_rfc3339(),
            token_symbol: entry.token_symbol,
            coingecko_id: entry.coingecko_id,
            price_usd: as_f64(entry.price_usd),
            price_eth: as_f64(entry.price_eth),
        })
        .collect();
    Ok(HistoryApiResponse { entries })
}

fn run_interval_price_check(state: Arc<AppState>) -> Result<()> {
    refresh_portfolio(&state, true, true)?;
    Ok(())
}

// ── Server entry point ────────────────────────────────────────────────────────

pub async fn run_server(
    port: u16,
    interval_secs: Option<u64>,
    reset_key: bool,
    bind: IpAddr,
) -> Result<()> {
    let storage = LocalStorage::new()?;
    let data_dir = storage.get_data_dir().clone();

    let api_key = if reset_key {
        reset_api_key(&data_dir)?
    } else {
        load_or_create_api_key(&data_dir)?
    };

    let api_key = Arc::new(api_key);
    let state = Arc::new(AppState {
        data_dir,
        cache: Arc::new(RwLock::new(PortfolioCache::default())),
    });

    println!("\n{}", "=== SOVEREIGN API SERVER ===".bold().cyan());
    println!("Bind address       : {}", bind.to_string().green());
    println!("Listening on port  : {}", port.to_string().green());
    println!("Cache TTL          : {}s", CACHE_TTL.as_secs());
    if bind.is_unspecified() {
        println!(
            "{}",
            "Warning: binding all interfaces; restrict with VPN/firewall.".yellow()
        );
    }
    println!("API Key            : {}", api_key.as_str().yellow());
    println!(
        "Portfolio endpoint : {}",
        format!("http://{}:{}/api/portfolio", bind, port).green()
    );
    println!(
        "History endpoint   : {}",
        format!("http://{}:{}/api/history", bind, port).green()
    );
    println!(
        "\n  Include header: {}",
        format!("X-API-Key: {}", api_key).bold()
    );

    if let Some(secs) = interval_secs {
        println!(
            "\nHosted mode enabled – price checks every {} seconds.",
            secs
        );
        let interval_state = Arc::clone(&state);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(secs));
            ticker.tick().await; // consume the immediate first tick
            loop {
                ticker.tick().await;
                let state = Arc::clone(&interval_state);
                match tokio::task::spawn_blocking(move || run_interval_price_check(state)).await {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => eprintln!("Interval price check failed: {}", e),
                    Err(e) => eprintln!("Interval task panicked: {:?}", e),
                }
            }
        });
    }

    println!("\n{}", "Server running. Press Ctrl+C to stop.".italic());

    // GET /api/portfolio
    let portfolio_route = warp::get()
        .and(warp::path!("api" / "portfolio"))
        .and(with_auth(api_key.clone()))
        .and(with_state(state.clone()))
        .and_then(|state: Arc<AppState>| async move {
            match tokio::task::spawn_blocking(move || refresh_portfolio(&state, false, false)).await
            {
                Ok(Ok(resp)) => Ok(warp::reply::json(&resp)),
                Ok(Err(e)) => Err(warp::reject::custom(InternalError(e.to_string()))),
                Err(e) => Err(warp::reject::custom(InternalError(e.to_string()))),
            }
        });

    // GET /api/history[?symbol=BTC]
    let history_route = warp::get()
        .and(warp::path!("api" / "history"))
        .and(with_auth(api_key.clone()))
        .and(warp::query::<std::collections::HashMap<String, String>>())
        .and_then(
            |params: std::collections::HashMap<String, String>| async move {
                let symbol = params.get("symbol").cloned();
                match tokio::task::spawn_blocking(move || build_history_response(symbol)).await {
                    Ok(Ok(resp)) => Ok(warp::reply::json(&resp)),
                    Ok(Err(e)) => Err(warp::reject::custom(InternalError(e.to_string()))),
                    Err(e) => Err(warp::reject::custom(InternalError(e.to_string()))),
                }
            },
        );

    let routes = portfolio_route.or(history_route).recover(handle_rejection);

    warp::serve(routes).run((bind, port)).await;

    Ok(())
}
