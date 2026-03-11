use anyhow::Result;
use colored::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use warp::http::StatusCode;
use warp::reject::Reject;
use warp::{Filter, Rejection, Reply};

use crate::portfolio::PortfolioManager;
use crate::storage::history::PriceCheckEntry;
use crate::storage::{LocalStorage, PriceHistoryStore};

// ── API response types ────────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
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

#[derive(Debug, Serialize, Deserialize)]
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

#[derive(Debug, Serialize, Deserialize)]
pub struct HistoryApiResponse {
    pub entries: Vec<PriceCheckEntry>,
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

async fn handle_rejection(err: Rejection) -> Result<impl Reply, std::convert::Infallible> {
    let (code, message) = if err.find::<Unauthorized>().is_some() {
        (StatusCode::UNAUTHORIZED, "Unauthorized – invalid or missing X-API-Key header".to_string())
    } else if let Some(e) = err.find::<InternalError>() {
        (StatusCode::INTERNAL_SERVER_ERROR, e.0.clone())
    } else if err.find::<warp::reject::MethodNotAllowed>().is_some() {
        (StatusCode::METHOD_NOT_ALLOWED, "Method not allowed".to_string())
    } else {
        (StatusCode::NOT_FOUND, "Not found".to_string())
    };

    let json = warp::reply::json(&ErrorResponse { error: message });
    Ok(warp::reply::with_status(json, code))
}

// ── Route handlers ────────────────────────────────────────────────────────────

fn build_portfolio_response() -> Result<PortfolioApiResponse> {
    let manager = PortfolioManager::new()?;
    let summary = manager.get_summary()?;

    let eth_price = summary.eth_price_usd;

    let holdings = summary
        .holdings
        .into_iter()
        .map(|h| {
            let current_price_eth = if eth_price > 0.0 { h.current_price / eth_price } else { 0.0 };
            let current_value_eth = if eth_price > 0.0 { h.current_value / eth_price } else { 0.0 };
            HoldingApiResponse {
                token_symbol: h.token_symbol,
                token_name: h.token_name,
                coingecko_id: h.coingecko_id,
                amount: h.amount,
                average_buy_price_usd: h.average_buy_price,
                current_price_usd: h.current_price,
                current_price_eth,
                total_invested_usd: h.total_invested,
                current_value_usd: h.current_value,
                current_value_eth,
                profit_loss_usd: h.profit_loss,
                profit_loss_pct: h.profit_loss_percentage,
                portfolio_percentage: h.portfolio_percentage,
            }
        })
        .collect();

    Ok(PortfolioApiResponse {
        timestamp: chrono::Utc::now().to_rfc3339(),
        total_value_usd: summary.total_current_value,
        total_value_eth: summary.total_current_value_eth,
        eth_price_usd: summary.eth_price_usd,
        total_invested_usd: summary.total_invested,
        total_profit_loss_usd: summary.total_profit_loss,
        total_profit_loss_pct: summary.total_profit_loss_percentage,
        holdings,
    })
}

fn build_history_response(symbol: Option<String>) -> Result<HistoryApiResponse> {
    let storage = LocalStorage::new()?;
    let history_store = PriceHistoryStore::new(storage.get_data_dir())?;
    let entries = history_store.get_history(symbol.as_deref())?;
    Ok(HistoryApiResponse { entries })
}

// ── Interval price-check task ─────────────────────────────────────────────────

fn run_interval_price_check() -> Result<()> {
    let manager = PortfolioManager::new()?;
    let holdings = manager.list_tokens();

    if holdings.is_empty() {
        return Ok(());
    }

    // get_summary() already fetches prices and logs them to history
    manager.get_summary()?;
    Ok(())
}

// ── Server entry point ────────────────────────────────────────────────────────

pub async fn run_server(port: u16, interval_secs: Option<u64>, reset_key: bool) -> Result<()> {
    let storage = LocalStorage::new()?;
    let data_dir = storage.get_data_dir().clone();

    let api_key = if reset_key {
        reset_api_key(&data_dir)?
    } else {
        load_or_create_api_key(&data_dir)?
    };

    let api_key = Arc::new(api_key);

    println!("\n{}", "=== SOVEREIGN API SERVER ===".bold().cyan());
    println!("Listening on port  : {}", port.to_string().green());
    println!("API Key            : {}", api_key.as_str().yellow());
    println!(
        "Portfolio endpoint : {}",
        format!("http://0.0.0.0:{}/api/portfolio", port).green()
    );
    println!(
        "History endpoint   : {}",
        format!("http://0.0.0.0:{}/api/history", port).green()
    );
    println!(
        "\n  Include header: {}",
        format!("X-API-Key: {}", api_key).bold()
    );

    // Start background interval task if configured
    if let Some(secs) = interval_secs {
        println!(
            "\nHosted mode enabled – price checks every {} seconds.",
            secs
        );
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(secs));
            ticker.tick().await; // consume the immediate first tick
            loop {
                ticker.tick().await;
                match tokio::task::spawn_blocking(run_interval_price_check).await {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => eprintln!("Interval price check failed: {}", e),
                    Err(e) => eprintln!("Interval task panicked: {:?}", e),
                }
            }
        });
    }

    println!("\n{}", "Server running. Press Ctrl+C to stop.".italic());

    // ── Routes ────────────────────────────────────────────────────────────────

    // GET /api/portfolio
    let portfolio_route = warp::get()
        .and(warp::path!("api" / "portfolio"))
        .and(with_auth(api_key.clone()))
        .and_then(|| async move {
            match tokio::task::spawn_blocking(build_portfolio_response).await {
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
        .and_then(|params: std::collections::HashMap<String, String>| async move {
            let symbol = params.get("symbol").cloned();
            match tokio::task::spawn_blocking(move || build_history_response(symbol)).await {
                Ok(Ok(resp)) => Ok(warp::reply::json(&resp)),
                Ok(Err(e)) => Err(warp::reject::custom(InternalError(e.to_string()))),
                Err(e) => Err(warp::reject::custom(InternalError(e.to_string()))),
            }
        });

    let routes = portfolio_route
        .or(history_route)
        .recover(handle_rejection);

    warp::serve(routes).run(([0, 0, 0, 0], port)).await;

    Ok(())
}
