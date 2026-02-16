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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_token() {
        let token = Token::new(
            "BTC".to_string(),
            "bitcoin".to_string(),
            "Bitcoin".to_string(),
        );

        assert_eq!(token.symbol, "BTC");
        assert_eq!(token.coingecko_id, "bitcoin");
        assert_eq!(token.name, "Bitcoin");
    }
}
