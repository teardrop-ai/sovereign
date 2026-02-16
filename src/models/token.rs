use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    pub symbol: String,
    pub coingecko_id: String,
    pub name: String,
}

impl Token {
    pub fn new(symbol: String, coingecko_id: String, name: String) -> Self {
        Self {
            symbol,
            coingecko_id,
            name,
        }
    }
}
