use anyhow::{Context, Result};
use chrono::Utc;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::collections::HashMap;

use crate::api::CoinGeckoClient;
use crate::models::portfolio::RealizedGains;
use crate::models::{Portfolio, Token, Transaction};
use crate::storage::history::{PriceCheckEntry, PriceHistoryStore};
use crate::storage::LocalStorage;

pub struct PortfolioManager {
    portfolio: Portfolio,
    storage: LocalStorage,
    api_client: CoinGeckoClient,
}

#[derive(Debug)]
pub struct PortfolioSummary {
    pub holdings: Vec<HoldingSummary>,
    pub total_invested: Decimal,
    pub total_current_value: Decimal,
    pub total_current_value_eth: Decimal,
    pub eth_price_usd: Decimal,
    pub total_profit_loss: Decimal,
    pub total_profit_loss_percentage: f64,
    pub realized_gains: RealizedGains,
}

#[derive(Debug, Clone)]
pub struct HoldingSummary {
    pub token_symbol: String,
    pub token_name: String,
    pub coingecko_id: String,
    pub amount: Decimal,
    pub average_buy_price: Decimal,
    pub current_price: Decimal,
    pub total_invested: Decimal,
    pub current_value: Decimal,
    pub profit_loss: Decimal,
    pub profit_loss_percentage: f64,
    pub portfolio_percentage: f64,
    pub realized_gain: Decimal,
    pub total_cost_basis: Decimal,
}

fn percentage(value: Decimal, base: Decimal) -> f64 {
    if base > Decimal::ZERO {
        ((value / base) * Decimal::new(100, 0))
            .to_f64()
            .unwrap_or(0.0)
    } else {
        0.0
    }
}

impl PortfolioManager {
    pub fn new() -> Result<Self> {
        let storage = LocalStorage::new()?;
        let portfolio = storage.load_portfolio()?;
        let api_client = CoinGeckoClient::new()?;

        Ok(Self {
            portfolio,
            storage,
            api_client,
        })
    }

    pub fn add_token(&mut self, symbol: String, coingecko_id: String, name: String) -> Result<()> {
        let token = Token::new(symbol, coingecko_id, name);
        let stored = token.clone();
        self.storage.mutate_snapshot(move |portfolio| {
            portfolio.add_token(stored);
            Ok(())
        })?;
        self.portfolio.add_token(token);
        Ok(())
    }

    pub fn add_buy_transaction(
        &mut self,
        token_symbol: String,
        amount: Decimal,
        price_usd: Decimal,
    ) -> Result<()> {
        let (transaction, _) = self.storage.append_transaction_from(move |portfolio| {
            if !portfolio.tokens.contains_key(&token_symbol) {
                anyhow::bail!(
                    "Token {} not found in portfolio. Please add the token first.",
                    token_symbol
                );
            }

            Ok((
                Transaction::new_buy(token_symbol, amount, price_usd, Utc::now()),
                (),
            ))
        })?;

        self.portfolio.add_transaction(transaction);
        Ok(())
    }

    pub fn add_sell_transaction(
        &mut self,
        token_symbol: String,
        amount: Decimal,
        price_usd: Decimal,
    ) -> Result<(Decimal, f64)> {
        let (transaction, result) = self.storage.append_transaction_from(move |portfolio| {
            if !portfolio.tokens.contains_key(&token_symbol) {
                anyhow::bail!(
                    "Token {} not found in portfolio. Please add the token first.",
                    token_symbol
                );
            }

            let holdings = portfolio.get_holdings();
            let current_holding = holdings.get(&token_symbol);

            match current_holding {
                Some(holding) if holding.amount >= amount => {
                    let cost_basis = amount * holding.average_buy_price;
                    let proceeds = amount * price_usd;
                    let realized_gain = proceeds - cost_basis;

                    Ok((
                        Transaction::new_sell(token_symbol, amount, price_usd, Utc::now()),
                        (realized_gain, percentage(realized_gain, cost_basis)),
                    ))
                }
                Some(holding) => {
                    anyhow::bail!(
                        "Insufficient holdings. You have {} {} but tried to sell {}.",
                        holding.amount,
                        token_symbol,
                        amount
                    );
                }
                None => {
                    anyhow::bail!("No holdings found for {}.", token_symbol);
                }
            }
        })?;

        self.portfolio.add_transaction(transaction);
        Ok(result)
    }

    pub fn clear_portfolio(&mut self) -> Result<()> {
        self.storage.mutate_snapshot(|portfolio| {
            portfolio.clear();
            Ok(())
        })?;
        self.portfolio.clear();
        Ok(())
    }

    pub fn price_ids(&self) -> Vec<String> {
        self.portfolio
            .get_holdings()
            .values()
            .map(|h| h.token.coingecko_id.clone())
            .collect()
    }

    pub fn fetch_prices(&self) -> Result<(HashMap<String, Decimal>, Decimal)> {
        let ids = self.price_ids();
        if ids.is_empty() {
            return Ok((HashMap::new(), Decimal::ZERO));
        }
        self.api_client.get_prices_with_eth(&ids)
    }

    pub fn get_summary(&self) -> Result<PortfolioSummary> {
        let (prices, eth_price_usd) = self.fetch_prices()?;
        let summary = self.get_summary_from_prices(&prices, eth_price_usd)?;
        self.record_price_history(&summary);
        Ok(summary)
    }

    pub fn get_summary_from_prices(
        &self,
        prices: &HashMap<String, Decimal>,
        eth_price_usd: Decimal,
    ) -> Result<PortfolioSummary> {
        let holdings = self.portfolio.get_holdings();
        let realized_gains = self.portfolio.get_realized_gains();

        if holdings.is_empty() {
            return Ok(PortfolioSummary {
                holdings: Vec::new(),
                total_invested: Decimal::ZERO,
                total_current_value: Decimal::ZERO,
                total_current_value_eth: Decimal::ZERO,
                eth_price_usd: Decimal::ZERO,
                total_profit_loss: Decimal::ZERO,
                total_profit_loss_percentage: 0.0,
                realized_gains,
            });
        }

        struct HoldingWithPrice {
            symbol: String,
            holding: crate::models::portfolio::Holding,
            current_price: Decimal,
            current_value: Decimal,
        }

        let mut total_current_value_first_pass = Decimal::ZERO;
        let mut holding_values: Vec<HoldingWithPrice> = Vec::new();

        for (symbol, holding) in &holdings {
            let current_price = prices
                .get(&holding.token.coingecko_id)
                .copied()
                .context(format!("Failed to get price for {}", symbol))?;

            let current_value = holding.amount * current_price;
            total_current_value_first_pass += current_value;
            holding_values.push(HoldingWithPrice {
                symbol: symbol.clone(),
                holding: holding.clone(),
                current_price,
                current_value,
            });
        }

        let mut holding_summaries = Vec::new();
        let mut total_invested = Decimal::ZERO;
        let mut total_current_value = Decimal::ZERO;

        for hwp in holding_values {
            let profit_loss = hwp.current_value - hwp.holding.total_invested;

            holding_summaries.push(HoldingSummary {
                token_symbol: hwp.symbol.clone(),
                token_name: hwp.holding.token.name.clone(),
                coingecko_id: hwp.holding.token.coingecko_id.clone(),
                amount: hwp.holding.amount,
                average_buy_price: hwp.holding.average_buy_price,
                current_price: hwp.current_price,
                total_invested: hwp.holding.total_invested,
                current_value: hwp.current_value,
                profit_loss,
                profit_loss_percentage: percentage(profit_loss, hwp.holding.total_invested),
                portfolio_percentage: percentage(hwp.current_value, total_current_value_first_pass),
                realized_gain: hwp.holding.realized_gain,
                total_cost_basis: hwp.holding.total_cost_basis,
            });

            total_invested += hwp.holding.total_invested;
            total_current_value += hwp.current_value;
        }

        holding_summaries.sort_by(|a, b| {
            b.current_value
                .partial_cmp(&a.current_value)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let total_profit_loss = total_current_value - total_invested;
        let total_current_value_eth = if eth_price_usd > Decimal::ZERO {
            total_current_value / eth_price_usd
        } else {
            Decimal::ZERO
        };

        Ok(PortfolioSummary {
            holdings: holding_summaries,
            total_invested,
            total_current_value,
            total_current_value_eth,
            eth_price_usd,
            total_profit_loss,
            total_profit_loss_percentage: percentage(total_profit_loss, total_invested),
            realized_gains,
        })
    }

    pub fn record_price_history(&self, summary: &PortfolioSummary) {
        if summary.holdings.is_empty() {
            return;
        }

        let now = Utc::now();
        let history_entries: Vec<PriceCheckEntry> = summary
            .holdings
            .iter()
            .map(|h| PriceCheckEntry {
                timestamp: now,
                token_symbol: h.token_symbol.clone(),
                coingecko_id: h.coingecko_id.clone(),
                price_usd: h.current_price,
                price_eth: if summary.eth_price_usd > Decimal::ZERO {
                    h.current_price / summary.eth_price_usd
                } else {
                    Decimal::ZERO
                },
            })
            .collect();

        match PriceHistoryStore::new(self.storage.get_data_dir()) {
            Ok(history_store) => {
                if let Err(e) = history_store.log_price_check(&history_entries) {
                    eprintln!("Warning: failed to log price history: {}", e);
                }
            }
            Err(e) => eprintln!("Warning: failed to open price history store: {}", e),
        }
    }

    pub fn list_tokens(&self) -> Vec<&Token> {
        self.portfolio.tokens.values().collect()
    }

    pub fn list_transactions(&self) -> &[Transaction] {
        self.portfolio.transactions.as_slice()
    }

    pub fn get_data_location(&self) -> &std::path::PathBuf {
        self.storage.get_data_dir()
    }

    pub fn compact_storage(&self) -> Result<usize> {
        self.storage.compact()
    }
}
