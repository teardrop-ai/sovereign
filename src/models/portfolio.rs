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
    pub realized_gain: f64,
    pub total_cost_basis: f64,
}

#[derive(Debug, Clone, Default)]
pub struct RealizedGains {
    pub total_proceeds: f64,
    pub total_cost_basis: f64,
    pub net_gain: f64,
    pub gain_percentage: f64,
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
        // Track: (amount, total_cost_of_buys, realized_gain, total_cost_basis_sold)
        let mut holdings: HashMap<String, (f64, f64, f64, f64)> = HashMap::new();

        for tx in &self.transactions {
            let entry = holdings.entry(tx.token_symbol.clone()).or_insert((0.0, 0.0, 0.0, 0.0));
            match tx.transaction_type {
                super::transaction::TransactionType::Buy => {
                    entry.0 += tx.amount;
                    entry.1 += tx.total_cost();
                }
                super::transaction::TransactionType::Sell => {
                    // Calculate average buy price at time of sell
                    let avg_buy_price = if entry.0 > 0.0 { entry.1 / entry.0 } else { 0.0 };
                    let cost_basis = tx.amount * avg_buy_price;
                    let proceeds = tx.total_cost();
                    let gain = proceeds - cost_basis;
                    
                    entry.0 -= tx.amount;
                    // Reduce total invested proportionally
                    entry.1 -= cost_basis;
                    // Track realized gain
                    entry.2 += gain;
                    // Track total cost basis sold
                    entry.3 += cost_basis;
                }
            }
        }

        holdings
            .into_iter()
            .filter(|(_, (amount, _, _, _))| *amount > 0.0)
            .filter_map(|(symbol, (amount, invested, realized_gain, cost_basis_sold))| {
                self.tokens.get(&symbol).map(|token| {
                    (
                        symbol.clone(),
                        Holding {
                            token: token.clone(),
                            amount,
                            average_buy_price: if amount > 0.0 { invested / amount } else { 0.0 },
                            total_invested: invested,
                            realized_gain,
                            total_cost_basis: cost_basis_sold,
                        },
                    )
                })
            })
            .collect()
    }

    pub fn get_realized_gains(&self) -> RealizedGains {
        let mut total_proceeds = 0.0;
        let mut total_cost_basis = 0.0;
        
        // Track average cost per token for cost basis calculation
        let mut avg_costs: HashMap<String, (f64, f64)> = HashMap::new(); // (amount, total_cost)
        
        for tx in &self.transactions {
            let entry = avg_costs.entry(tx.token_symbol.clone()).or_insert((0.0, 0.0));
            match tx.transaction_type {
                super::transaction::TransactionType::Buy => {
                    entry.0 += tx.amount;
                    entry.1 += tx.total_cost();
                }
                super::transaction::TransactionType::Sell => {
                    let avg_price = if entry.0 > 0.0 { entry.1 / entry.0 } else { 0.0 };
                    let cost_basis = tx.amount * avg_price;
                    
                    total_proceeds += tx.total_cost();
                    total_cost_basis += cost_basis;
                    
                    entry.0 -= tx.amount;
                    entry.1 -= cost_basis;
                }
            }
        }
        
        let net_gain = total_proceeds - total_cost_basis;
        let gain_percentage = if total_cost_basis > 0.0 {
            (net_gain / total_cost_basis) * 100.0
        } else {
            0.0
        };
        
        RealizedGains {
            total_proceeds,
            total_cost_basis,
            net_gain,
            gain_percentage,
        }
    }

    pub fn clear(&mut self) {
        self.tokens.clear();
        self.transactions.clear();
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

    #[test]
    fn test_get_holdings_with_sell() {
        let mut portfolio = Portfolio::new();
        let token = Token::new("BTC".to_string(), "bitcoin".to_string(), "Bitcoin".to_string());
        portfolio.add_token(token);
        
        // Buy 2 BTC at $50,000 each ($100,000 total)
        let tx1 = Transaction::new_buy("BTC".to_string(), 2.0, 50000.0, Utc::now());
        portfolio.add_transaction(tx1);
        
        // Sell 1 BTC at $60,000 
        let tx2 = Transaction::new_sell("BTC".to_string(), 1.0, 60000.0, Utc::now());
        portfolio.add_transaction(tx2);
        
        let holdings = portfolio.get_holdings();
        
        assert_eq!(holdings.len(), 1);
        let btc_holding = holdings.get("BTC").unwrap();
        assert_eq!(btc_holding.amount, 1.0);
        assert_eq!(btc_holding.average_buy_price, 50000.0);
        assert_eq!(btc_holding.total_invested, 50000.0); // Only half remains invested
        assert_eq!(btc_holding.realized_gain, 10000.0); // Sold for 60k, cost was 50k
    }

    #[test]
    fn test_get_realized_gains() {
        let mut portfolio = Portfolio::new();
        let token = Token::new("BTC".to_string(), "bitcoin".to_string(), "Bitcoin".to_string());
        portfolio.add_token(token);
        
        // Buy 2 BTC at $50,000 each
        let tx1 = Transaction::new_buy("BTC".to_string(), 2.0, 50000.0, Utc::now());
        portfolio.add_transaction(tx1);
        
        // Sell 1 BTC at $60,000 (gain of $10,000)
        let tx2 = Transaction::new_sell("BTC".to_string(), 1.0, 60000.0, Utc::now());
        portfolio.add_transaction(tx2);
        
        let gains = portfolio.get_realized_gains();
        
        assert_eq!(gains.total_proceeds, 60000.0);
        assert_eq!(gains.total_cost_basis, 50000.0);
        assert_eq!(gains.net_gain, 10000.0);
        assert_eq!(gains.gain_percentage, 20.0); // 10k / 50k = 20%
    }

    #[test]
    fn test_get_realized_gains_with_loss() {
        let mut portfolio = Portfolio::new();
        let token = Token::new("BTC".to_string(), "bitcoin".to_string(), "Bitcoin".to_string());
        portfolio.add_token(token);
        
        // Buy 1 BTC at $50,000
        let tx1 = Transaction::new_buy("BTC".to_string(), 1.0, 50000.0, Utc::now());
        portfolio.add_transaction(tx1);
        
        // Sell 1 BTC at $40,000 (loss of $10,000)
        let tx2 = Transaction::new_sell("BTC".to_string(), 1.0, 40000.0, Utc::now());
        portfolio.add_transaction(tx2);
        
        let gains = portfolio.get_realized_gains();
        
        assert_eq!(gains.total_proceeds, 40000.0);
        assert_eq!(gains.total_cost_basis, 50000.0);
        assert_eq!(gains.net_gain, -10000.0);
        assert_eq!(gains.gain_percentage, -20.0); // -10k / 50k = -20%
    }

    #[test]
    fn test_clear_portfolio() {
        let mut portfolio = Portfolio::new();
        let token = Token::new("BTC".to_string(), "bitcoin".to_string(), "Bitcoin".to_string());
        portfolio.add_token(token);
        
        let tx = Transaction::new_buy("BTC".to_string(), 1.0, 50000.0, Utc::now());
        portfolio.add_transaction(tx);
        
        assert!(!portfolio.tokens.is_empty());
        assert!(!portfolio.transactions.is_empty());
        
        portfolio.clear();
        
        assert!(portfolio.tokens.is_empty());
        assert!(portfolio.transactions.is_empty());
    }

    #[test]
    fn test_holdings_empty_after_full_sell() {
        let mut portfolio = Portfolio::new();
        let token = Token::new("BTC".to_string(), "bitcoin".to_string(), "Bitcoin".to_string());
        portfolio.add_token(token);
        
        // Buy 1 BTC
        let tx1 = Transaction::new_buy("BTC".to_string(), 1.0, 50000.0, Utc::now());
        portfolio.add_transaction(tx1);
        
        // Sell all 1 BTC
        let tx2 = Transaction::new_sell("BTC".to_string(), 1.0, 60000.0, Utc::now());
        portfolio.add_transaction(tx2);
        
        let holdings = portfolio.get_holdings();
        
        // Should be empty since we sold everything
        assert!(holdings.is_empty());
    }
}
