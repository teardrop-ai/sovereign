use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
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
    pub amount: Decimal,
    pub average_buy_price: Decimal,
    pub total_invested: Decimal,
    pub realized_gain: Decimal,
    pub total_cost_basis: Decimal,
}

#[derive(Debug, Clone, Default)]
pub struct RealizedGains {
    pub total_proceeds: Decimal,
    pub total_cost_basis: Decimal,
    pub net_gain: Decimal,
    pub gain_percentage: f64,
}

#[derive(Debug, Clone, Default)]
struct HoldingAccumulator {
    amount: Decimal,
    total_cost: Decimal,
    realized_gain: Decimal,
    cost_basis_sold: Decimal,
}

impl HoldingAccumulator {
    fn avg_buy_price(&self) -> Decimal {
        if self.amount > Decimal::ZERO {
            self.total_cost / self.amount
        } else {
            Decimal::ZERO
        }
    }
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

    fn calculate_holdings_accumulator(&self) -> HashMap<String, HoldingAccumulator> {
        let mut holdings: HashMap<String, HoldingAccumulator> = HashMap::new();

        for tx in &self.transactions {
            let entry = holdings.entry(tx.token_symbol.clone()).or_default();
            match tx.transaction_type {
                super::transaction::TransactionType::Buy => {
                    entry.amount += tx.amount;
                    entry.total_cost += tx.total_cost();
                }
                super::transaction::TransactionType::Sell => {
                    let avg_buy_price = entry.avg_buy_price();
                    let cost_basis = tx.amount * avg_buy_price;
                    let gain = tx.total_cost() - cost_basis;

                    entry.amount -= tx.amount;
                    entry.total_cost -= cost_basis;
                    entry.realized_gain += gain;
                    entry.cost_basis_sold += cost_basis;
                }
            }
        }

        holdings
    }

    pub fn get_holdings(&self) -> HashMap<String, Holding> {
        self.calculate_holdings_accumulator()
            .into_iter()
            .filter(|(_, acc)| acc.amount > Decimal::ZERO)
            .filter_map(|(symbol, acc)| {
                self.tokens.get(&symbol).map(|token| {
                    (
                        symbol.clone(),
                        Holding {
                            token: token.clone(),
                            amount: acc.amount,
                            average_buy_price: acc.avg_buy_price(),
                            total_invested: acc.total_cost,
                            realized_gain: acc.realized_gain,
                            total_cost_basis: acc.cost_basis_sold,
                        },
                    )
                })
            })
            .collect()
    }

    pub fn get_realized_gains(&self) -> RealizedGains {
        let mut total_proceeds = Decimal::ZERO;
        let mut total_cost_basis = Decimal::ZERO;

        let mut accumulators: HashMap<String, HoldingAccumulator> = HashMap::new();

        for tx in &self.transactions {
            let entry = accumulators.entry(tx.token_symbol.clone()).or_default();
            match tx.transaction_type {
                super::transaction::TransactionType::Buy => {
                    entry.amount += tx.amount;
                    entry.total_cost += tx.total_cost();
                }
                super::transaction::TransactionType::Sell => {
                    let cost_basis = tx.amount * entry.avg_buy_price();

                    total_proceeds += tx.total_cost();
                    total_cost_basis += cost_basis;

                    entry.amount -= tx.amount;
                    entry.total_cost -= cost_basis;
                }
            }
        }

        let net_gain = total_proceeds - total_cost_basis;
        let gain_percentage = if total_cost_basis > Decimal::ZERO {
            ((net_gain / total_cost_basis) * Decimal::new(100, 0))
                .to_f64()
                .unwrap_or(0.0)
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
        let token = Token::new(
            "BTC".to_string(),
            "bitcoin".to_string(),
            "Bitcoin".to_string(),
        );

        portfolio.add_token(token.clone());

        assert_eq!(portfolio.tokens.len(), 1);
        assert!(portfolio.tokens.contains_key("BTC"));
    }

    #[test]
    fn test_add_transaction() {
        let mut portfolio = Portfolio::new();
        let tx = Transaction::new_buy(
            "BTC".to_string(),
            Decimal::new(1, 0),
            Decimal::new(50000, 0),
            Utc::now(),
        );

        portfolio.add_transaction(tx);

        assert_eq!(portfolio.transactions.len(), 1);
    }

    #[test]
    fn test_decimal_money_precision() {
        let a = Decimal::new(1, 1);
        let b = Decimal::new(2, 1);
        assert_eq!(a + b, Decimal::new(3, 1));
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
        let token = Token::new(
            "BTC".to_string(),
            "bitcoin".to_string(),
            "Bitcoin".to_string(),
        );
        portfolio.add_token(token);

        let tx = Transaction::new_buy(
            "BTC".to_string(),
            Decimal::new(2, 0),
            Decimal::new(50000, 0),
            Utc::now(),
        );
        portfolio.add_transaction(tx);

        let holdings = portfolio.get_holdings();

        assert_eq!(holdings.len(), 1);
        let btc_holding = holdings.get("BTC").unwrap();
        assert_eq!(btc_holding.amount, Decimal::new(2, 0));
        assert_eq!(btc_holding.average_buy_price, Decimal::new(50000, 0));
        assert_eq!(btc_holding.total_invested, Decimal::new(100000, 0));
    }

    #[test]
    fn test_get_holdings_multiple_buys() {
        let mut portfolio = Portfolio::new();
        let token = Token::new(
            "BTC".to_string(),
            "bitcoin".to_string(),
            "Bitcoin".to_string(),
        );
        portfolio.add_token(token);

        let tx1 = Transaction::new_buy(
            "BTC".to_string(),
            Decimal::new(1, 0),
            Decimal::new(40000, 0),
            Utc::now(),
        );
        let tx2 = Transaction::new_buy(
            "BTC".to_string(),
            Decimal::new(1, 0),
            Decimal::new(60000, 0),
            Utc::now(),
        );
        portfolio.add_transaction(tx1);
        portfolio.add_transaction(tx2);

        let holdings = portfolio.get_holdings();

        assert_eq!(holdings.len(), 1);
        let btc_holding = holdings.get("BTC").unwrap();
        assert_eq!(btc_holding.amount, Decimal::new(2, 0));
        assert_eq!(btc_holding.average_buy_price, Decimal::new(50000, 0));
        assert_eq!(btc_holding.total_invested, Decimal::new(100000, 0));
    }

    #[test]
    fn test_get_holdings_with_sell() {
        let mut portfolio = Portfolio::new();
        let token = Token::new(
            "BTC".to_string(),
            "bitcoin".to_string(),
            "Bitcoin".to_string(),
        );
        portfolio.add_token(token);

        let tx1 = Transaction::new_buy(
            "BTC".to_string(),
            Decimal::new(2, 0),
            Decimal::new(50000, 0),
            Utc::now(),
        );
        let tx2 = Transaction::new_sell(
            "BTC".to_string(),
            Decimal::new(1, 0),
            Decimal::new(60000, 0),
            Utc::now(),
        );
        portfolio.add_transaction(tx1);
        portfolio.add_transaction(tx2);

        let holdings = portfolio.get_holdings();

        assert_eq!(holdings.len(), 1);
        let btc_holding = holdings.get("BTC").unwrap();
        assert_eq!(btc_holding.amount, Decimal::new(1, 0));
        assert_eq!(btc_holding.average_buy_price, Decimal::new(50000, 0));
        assert_eq!(btc_holding.total_invested, Decimal::new(50000, 0));
        assert_eq!(btc_holding.realized_gain, Decimal::new(10000, 0));
    }
}
