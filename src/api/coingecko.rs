use anyhow::{Context, Result};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const COINGECKO_API_BASE: &str = "https://api.coingecko.com/api/v3";
const ETHEREUM_ID: &str = "ethereum";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CoinPrice {
    usd: f64,
}

pub struct CoinGeckoClient {
    client: reqwest::blocking::Client,
}

impl CoinGeckoClient {
    pub fn new() -> Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .user_agent("Sovereign-Portfolio-Manager/0.1")
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self { client })
    }

    fn fetch_prices(&self, coingecko_ids: &[String]) -> Result<HashMap<String, Decimal>> {
        if coingecko_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let ids = coingecko_ids.join(",");
        let url = format!(
            "{}/simple/price?ids={}&vs_currencies=usd",
            COINGECKO_API_BASE, ids
        );

        let response: HashMap<String, CoinPrice> = self
            .client
            .get(&url)
            .send()
            .context("Failed to send request to CoinGecko")?
            .json()
            .context("Failed to parse CoinGecko response")?;

        response
            .into_iter()
            .map(|(id, price)| {
                let value = Decimal::from_f64_retain(price.usd)
                    .with_context(|| format!("Invalid price returned for {}", id))?;
                Ok((id, value))
            })
            .collect()
    }

    pub fn get_prices_with_eth(
        &self,
        coingecko_ids: &[String],
    ) -> Result<(HashMap<String, Decimal>, Decimal)> {
        let mut all_ids: Vec<String> = coingecko_ids.to_vec();
        if !all_ids.iter().any(|id| id == ETHEREUM_ID) {
            all_ids.push(ETHEREUM_ID.to_string());
        }

        let prices = self.fetch_prices(&all_ids)?;
        let eth_price_usd = prices.get(ETHEREUM_ID).copied().unwrap_or(Decimal::ZERO);

        Ok((prices, eth_price_usd))
    }
}
