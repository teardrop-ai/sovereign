use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::{Token, Transaction};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Portfolio {
    pub tokens: HashMap<String, Token>,
    pub transactions: Vec<Transaction>,
}

#[derive(Debug, Clone)]
pub struct Holding {
    pub token: Token,
    pub amount: f64,
    pub average_buy_price: f64,
    pub total_invested: f64,
}

impl Portfolio {
    pub fn new() -> Self {
        Self {
            tokens: HashMap::new(),
            transactions: Vec::new(),
        }
    }

    pub fn add_token(&mut self, token: Token) {
        self.tokens.insert(token.symbol.clone(), token);
    }

    pub fn add_transaction(&mut self, transaction: Transaction) {
        self.transactions.push(transaction);
    }

    pub fn get_holdings(&self) -> HashMap<String, Holding> {
        let mut holdings: HashMap<String, (f64, f64)> = HashMap::new();

        for tx in &self.transactions {
            let entry = holdings.entry(tx.token_symbol.clone()).or_insert((0.0, 0.0));
            match tx.transaction_type {
                super::transaction::TransactionType::Buy => {
                    entry.0 += tx.amount;
                    entry.1 += tx.total_cost();
                }
                super::transaction::TransactionType::Sell => {
                    entry.0 -= tx.amount;
                }
            }
        }

        holdings
            .into_iter()
            .filter(|(_, (amount, _))| *amount > 0.0)
            .filter_map(|(symbol, (amount, invested))| {
                self.tokens.get(&symbol).map(|token| {
                    (
                        symbol.clone(),
                        Holding {
                            token: token.clone(),
                            amount,
                            average_buy_price: invested / amount,
                            total_invested: invested,
                        },
                    )
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Transaction;
    use chrono::Utc;

    #[test]
    fn test_new_portfolio() {
        let portfolio = Portfolio::new();
        assert!(portfolio.tokens.is_empty());
        assert!(portfolio.transactions.is_empty());
    }

    #[test]
    fn test_add_token() {
        let mut portfolio = Portfolio::new();
        let token = Token::new("BTC".to_string(), "bitcoin".to_string(), "Bitcoin".to_string());
        
        portfolio.add_token(token.clone());
        
        assert_eq!(portfolio.tokens.len(), 1);
        assert!(portfolio.tokens.contains_key("BTC"));
    }

    #[test]
    fn test_add_transaction() {
        let mut portfolio = Portfolio::new();
        let tx = Transaction::new_buy("BTC".to_string(), 1.0, 50000.0, Utc::now());
        
        portfolio.add_transaction(tx);
        
        assert_eq!(portfolio.transactions.len(), 1);
    }

    #[test]
    fn test_get_holdings_empty() {
        let portfolio = Portfolio::new();
        let holdings = portfolio.get_holdings();
        
        assert!(holdings.is_empty());
    }

    #[test]
    fn test_get_holdings_single_buy() {
        let mut portfolio = Portfolio::new();
        let token = Token::new("BTC".to_string(), "bitcoin".to_string(), "Bitcoin".to_string());
        portfolio.add_token(token);
        
        let tx = Transaction::new_buy("BTC".to_string(), 2.0, 50000.0, Utc::now());
        portfolio.add_transaction(tx);
        
        let holdings = portfolio.get_holdings();
        
        assert_eq!(holdings.len(), 1);
        let btc_holding = holdings.get("BTC").unwrap();
        assert_eq!(btc_holding.amount, 2.0);
        assert_eq!(btc_holding.average_buy_price, 50000.0);
        assert_eq!(btc_holding.total_invested, 100000.0);
    }

    #[test]
    fn test_get_holdings_multiple_buys() {
        let mut portfolio = Portfolio::new();
        let token = Token::new("BTC".to_string(), "bitcoin".to_string(), "Bitcoin".to_string());
        portfolio.add_token(token);
        
        let tx1 = Transaction::new_buy("BTC".to_string(), 1.0, 40000.0, Utc::now());
        let tx2 = Transaction::new_buy("BTC".to_string(), 1.0, 60000.0, Utc::now());
        portfolio.add_transaction(tx1);
        portfolio.add_transaction(tx2);
        
        let holdings = portfolio.get_holdings();
        
        assert_eq!(holdings.len(), 1);
        let btc_holding = holdings.get("BTC").unwrap();
        assert_eq!(btc_holding.amount, 2.0);
        assert_eq!(btc_holding.average_buy_price, 50000.0); // Average of 40k and 60k
        assert_eq!(btc_holding.total_invested, 100000.0);
    }
}
