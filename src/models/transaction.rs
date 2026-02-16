use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub token_symbol: String,
    pub amount: f64,
    pub price_usd: f64,
    pub timestamp: DateTime<Utc>,
    pub transaction_type: TransactionType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransactionType {
    Buy,
    Sell,
}

impl Transaction {
    pub fn new_buy(
        token_symbol: String,
        amount: f64,
        price_usd: f64,
        timestamp: DateTime<Utc>,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            token_symbol,
            amount,
            price_usd,
            timestamp,
            transaction_type: TransactionType::Buy,
        }
    }

    pub fn total_cost(&self) -> f64 {
        self.amount * self.price_usd
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn test_new_buy_transaction() {
        let timestamp = Utc::now();
        let tx = Transaction::new_buy("BTC".to_string(), 0.5, 50000.0, timestamp);

        assert_eq!(tx.token_symbol, "BTC");
        assert_eq!(tx.amount, 0.5);
        assert_eq!(tx.price_usd, 50000.0);
        assert!(!tx.id.is_empty());
    }

    #[test]
    fn test_total_cost() {
        let timestamp = Utc::now();
        let tx = Transaction::new_buy("ETH".to_string(), 10.0, 3000.0, timestamp);

        assert_eq!(tx.total_cost(), 30000.0);
    }
}
