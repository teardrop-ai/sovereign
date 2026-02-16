use anyhow::{Context, Result};
use chrono::Utc;

use crate::api::CoinGeckoClient;
use crate::models::{Portfolio, Token, Transaction};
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
    pub total_profit_loss: f64,
    pub total_profit_loss_percentage: f64,
}

#[derive(Debug)]
pub struct HoldingSummary {
    pub token_symbol: String,
    pub token_name: String,
    pub amount: f64,
    pub average_buy_price: f64,
    pub current_price: f64,
    pub total_invested: f64,
    pub current_value: f64,
    pub profit_loss: f64,
    pub profit_loss_percentage: f64,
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

    pub fn get_summary(&self) -> Result<PortfolioSummary> {
        let holdings = self.portfolio.get_holdings();
        
        if holdings.is_empty() {
            return Ok(PortfolioSummary {
                holdings: Vec::new(),
                total_invested: 0.0,
                total_current_value: 0.0,
                total_profit_loss: 0.0,
                total_profit_loss_percentage: 0.0,
            });
        }

        let coingecko_ids: Vec<String> = holdings
            .values()
            .map(|h| h.token.coingecko_id.clone())
            .collect();

        let prices = self.api_client.get_prices(&coingecko_ids)?;

        let mut holding_summaries = Vec::new();
        let mut total_invested = 0.0;
        let mut total_current_value = 0.0;

        for (symbol, holding) in holdings {
            let current_price = prices
                .get(&holding.token.coingecko_id)
                .copied()
                .context(format!("Failed to get price for {}", symbol))?;

            let current_value = holding.amount * current_price;
            let profit_loss = current_value - holding.total_invested;
            let profit_loss_percentage = (profit_loss / holding.total_invested) * 100.0;

            holding_summaries.push(HoldingSummary {
                token_symbol: symbol.clone(),
                token_name: holding.token.name.clone(),
                amount: holding.amount,
                average_buy_price: holding.average_buy_price,
                current_price,
                total_invested: holding.total_invested,
                current_value,
                profit_loss,
                profit_loss_percentage,
            });

            total_invested += holding.total_invested;
            total_current_value += current_value;
        }

        let total_profit_loss = total_current_value - total_invested;
        let total_profit_loss_percentage = if total_invested > 0.0 {
            (total_profit_loss / total_invested) * 100.0
        } else {
            0.0
        };

        Ok(PortfolioSummary {
            holdings: holding_summaries,
            total_invested,
            total_current_value,
            total_profit_loss,
            total_profit_loss_percentage,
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
