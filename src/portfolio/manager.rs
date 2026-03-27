use anyhow::{Context, Result};
use chrono::Utc;

use crate::api::CoinGeckoClient;
use crate::models::{Portfolio, Token, Transaction};
use crate::models::portfolio::RealizedGains;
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
    pub total_invested: f64,
    pub total_current_value: f64,
    pub total_current_value_eth: f64,
    pub eth_price_usd: f64,
    pub total_profit_loss: f64,
    pub total_profit_loss_percentage: f64,
    pub realized_gains: RealizedGains,
}

#[derive(Debug, Clone)]
pub struct HoldingSummary {
    pub token_symbol: String,
    pub token_name: String,
    pub coingecko_id: String,
    pub amount: f64,
    pub average_buy_price: f64,
    pub current_price: f64,
    pub total_invested: f64,
    pub current_value: f64,
    pub profit_loss: f64,
    pub profit_loss_percentage: f64,
    pub portfolio_percentage: f64,
    pub realized_gain: f64,
    pub total_cost_basis: f64,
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
        self.portfolio.add_token(token);
        self.save()?;
        Ok(())
    }

    pub fn add_buy_transaction(
        &mut self,
        token_symbol: String,
        amount: f64,
        price_usd: f64,
    ) -> Result<()> {
        if !self.portfolio.tokens.contains_key(&token_symbol) {
            anyhow::bail!("Token {} not found in portfolio. Please add the token first.", token_symbol);
        }

        let transaction = Transaction::new_buy(token_symbol, amount, price_usd, Utc::now());
        self.portfolio.add_transaction(transaction);
        self.save()?;
        Ok(())
    }

    pub fn add_sell_transaction(
        &mut self,
        token_symbol: String,
        amount: f64,
        price_usd: f64,
    ) -> Result<(f64, f64)> {
        if !self.portfolio.tokens.contains_key(&token_symbol) {
            anyhow::bail!("Token {} not found in portfolio. Please add the token first.", token_symbol);
        }

        // Check if user has enough tokens to sell
        let holdings = self.portfolio.get_holdings();
        let current_holding = holdings.get(&token_symbol);
        
        match current_holding {
            Some(holding) if holding.amount >= amount => {
                // Calculate realized gain before recording transaction
                let avg_buy_price = holding.average_buy_price;
                let cost_basis = amount * avg_buy_price;
                let proceeds = amount * price_usd;
                let realized_gain = proceeds - cost_basis;
                let gain_percentage = if cost_basis > 0.0 {
                    (realized_gain / cost_basis) * 100.0
                } else {
                    0.0
                };

                let transaction = Transaction::new_sell(token_symbol, amount, price_usd, Utc::now());
                self.portfolio.add_transaction(transaction);
                self.save()?;
                
                Ok((realized_gain, gain_percentage))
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
    }

    pub fn clear_portfolio(&mut self) -> Result<()> {
        self.portfolio.clear();
        self.save()?;
        Ok(())
    }

    pub fn get_summary(&self) -> Result<PortfolioSummary> {
        let holdings = self.portfolio.get_holdings();
        let realized_gains = self.portfolio.get_realized_gains();
        
        if holdings.is_empty() {
            return Ok(PortfolioSummary {
                holdings: Vec::new(),
                total_invested: 0.0,
                total_current_value: 0.0,
                total_current_value_eth: 0.0,
                eth_price_usd: 0.0,
                total_profit_loss: 0.0,
                total_profit_loss_percentage: 0.0,
                realized_gains,
            });
        }

        let coingecko_ids: Vec<String> = holdings
            .values()
            .map(|h| h.token.coingecko_id.clone())
            .collect();

        let (prices, eth_price_usd) = self.api_client.get_prices_with_eth(&coingecko_ids)?;

        // First pass: calculate total current value for portfolio percentage
        struct HoldingWithPrice {
            symbol: String,
            holding: crate::models::portfolio::Holding,
            current_price: f64,
            current_value: f64,
        }
        
        let mut total_current_value_first_pass = 0.0;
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
        let mut total_invested = 0.0;
        let mut total_current_value = 0.0;

        for hwp in holding_values {
            let profit_loss = hwp.current_value - hwp.holding.total_invested;
            let profit_loss_percentage = if hwp.holding.total_invested > 0.0 {
                (profit_loss / hwp.holding.total_invested) * 100.0
            } else {
                0.0
            };
            let portfolio_percentage = if total_current_value_first_pass > 0.0 {
                (hwp.current_value / total_current_value_first_pass) * 100.0
            } else {
                0.0
            };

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
                profit_loss_percentage,
                portfolio_percentage,
                realized_gain: hwp.holding.realized_gain,
                total_cost_basis: hwp.holding.total_cost_basis,
            });

            total_invested += hwp.holding.total_invested;
            total_current_value += hwp.current_value;
        }

        // Sort descending by current USD value (largest position first)
        holding_summaries.sort_by(|a, b| {
            b.current_value
                .partial_cmp(&a.current_value)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let total_profit_loss = total_current_value - total_invested;
        let total_profit_loss_percentage = if total_invested > 0.0 {
            (total_profit_loss / total_invested) * 100.0
        } else {
            0.0
        };

        let total_current_value_eth = if eth_price_usd > 0.0 {
            total_current_value / eth_price_usd
        } else {
            0.0
        };

        // Log this price check to the local history database
        let now = Utc::now();
        let history_entries: Vec<PriceCheckEntry> = holding_summaries
            .iter()
            .map(|h| PriceCheckEntry {
                timestamp: now,
                token_symbol: h.token_symbol.clone(),
                coingecko_id: h.coingecko_id.clone(),
                price_usd: h.current_price,
                price_eth: if eth_price_usd > 0.0 {
                    h.current_price / eth_price_usd
                } else {
                    0.0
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

        Ok(PortfolioSummary {
            holdings: holding_summaries,
            total_invested,
            total_current_value,
            total_current_value_eth,
            eth_price_usd,
            total_profit_loss,
            total_profit_loss_percentage,
            realized_gains,
        })
    }

    pub fn list_tokens(&self) -> Vec<&Token> {
        self.portfolio.tokens.values().collect()
    }

    pub fn list_transactions(&self) -> &[Transaction] {
        &self.portfolio.transactions
    }

    pub fn get_data_location(&self) -> &std::path::PathBuf {
        self.storage.get_data_dir()
    }

    fn save(&self) -> Result<()> {
        self.storage.save_portfolio(&self.portfolio)
    }
}

