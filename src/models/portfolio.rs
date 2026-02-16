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
