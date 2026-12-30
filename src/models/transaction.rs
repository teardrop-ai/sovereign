use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub token_symbol: String,
    pub amount: Decimal,
    pub price_usd: Decimal,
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
        amount: Decimal,
        price_usd: Decimal,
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

    pub fn new_sell(
        token_symbol: String,
        amount: Decimal,
        price_usd: Decimal,
        timestamp: DateTime<Utc>,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            token_symbol,
            amount,
            price_usd,
            timestamp,
            transaction_type: TransactionType::Sell,
        }
    }

    pub fn total_cost(&self) -> Decimal {
        self.amount * self.price_usd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_buy_transaction() {
        let timestamp = Utc::now();
        let tx = Transaction::new_buy(
            "BTC".to_string(),
            Decimal::new(5, 1),
            Decimal::new(50000, 0),
            timestamp,
        );

        assert_eq!(tx.token_symbol, "BTC");
        assert_eq!(tx.amount, Decimal::new(5, 1));
        assert_eq!(tx.price_usd, Decimal::new(50000, 0));
        assert!(!tx.id.is_empty());
    }

    #[test]
    fn test_total_cost() {
        let timestamp = Utc::now();
        let tx = Transaction::new_buy(
            "ETH".to_string(),
            Decimal::new(10, 0),
            Decimal::new(3000, 0),
            timestamp,
        );

        assert_eq!(tx.total_cost(), Decimal::new(30000, 0));
    }

    #[test]
    fn test_new_sell_transaction() {
        let timestamp = Utc::now();
        let tx = Transaction::new_sell(
            "BTC".to_string(),
            Decimal::new(5, 1),
            Decimal::new(55000, 0),
            timestamp,
        );

        assert_eq!(tx.token_symbol, "BTC");
        assert_eq!(tx.amount, Decimal::new(5, 1));
        assert_eq!(tx.price_usd, Decimal::new(55000, 0));
        assert!(!tx.id.is_empty());
        assert!(matches!(tx.transaction_type, TransactionType::Sell));
    }

    #[test]
    fn test_sell_total_cost() {
        let timestamp = Utc::now();
        let tx = Transaction::new_sell(
            "ETH".to_string(),
            Decimal::new(5, 0),
            Decimal::new(4000, 0),
            timestamp,
        );

        assert_eq!(tx.total_cost(), Decimal::new(20000, 0));
    }
}
