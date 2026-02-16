use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const COINGECKO_API_BASE: &str = "https://api.coingecko.com/api/v3";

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

    pub fn get_prices(&self, coingecko_ids: &[String]) -> Result<HashMap<String, f64>> {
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

        Ok(response
            .into_iter()
            .map(|(id, price)| (id, price.usd))
            .collect())
    }
}
