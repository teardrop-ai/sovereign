use anyhow::{Context, Result};
use rusqlite::Connection;
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use crate::models::{Portfolio, Transaction};

const JOURNAL_LIMIT: usize = 500;
static PORTFOLIO_MUTEX: Mutex<()> = Mutex::new(());

pub struct LocalStorage {
    data_dir: PathBuf,
}

impl LocalStorage {
    pub fn new() -> Result<Self> {
        let data_dir = dirs::data_local_dir()
            .context("Failed to get local data directory")?
            .join("sovereign");

        fs::create_dir_all(&data_dir)
            .context("Failed to create data directory")?;

        Ok(Self { data_dir })
    }

    fn portfolio_path(&self) -> PathBuf {
        self.data_dir.join("portfolio.json")
    }

    pub fn save_portfolio(&self, portfolio: &Portfolio) -> Result<()> {
        let json = serde_json::to_string_pretty(portfolio)
            .context("Failed to serialize portfolio")?;

        let mut temp = tempfile::NamedTempFile::new_in(parent)
            .context("Failed to create temporary portfolio file")?;
        temp.write_all(json.as_bytes())
            .context("Failed to write temporary portfolio file")?;
        temp.as_file()
            .sync_all()
            .context("Failed to sync temporary portfolio file")?;
        temp.persist(&path)
            .context("Failed to persist portfolio snapshot")?;

        self.truncate_journal()?;
        Ok(())
    }

    fn truncate_journal(&self) -> Result<()> {
        File::create(self.journal_path()).context("Failed to reset transaction journal")?;
        Ok(())
    }

        if !path.exists() {
            return Ok(Portfolio::new());
        }

        let json = fs::read_to_string(path)
            .context("Failed to read portfolio from disk")?;

        self.compact_if_needed_unlocked()
    }

    fn compact_if_needed_unlocked(&self) -> Result<()> {
        let path = self.journal_path();
        if !path.exists() {
            return Ok(());
        }
        let file = File::open(&path).context("Failed to open transaction journal")?;
        let lines = BufReader::new(file).lines().count();
        if lines > JOURNAL_LIMIT {
            self.compact_unlocked()?;
        }
        Ok(())
    }

    fn compact_unlocked(&self) -> Result<()> {
        let portfolio = self.load_portfolio_unlocked()?;
        self.save_portfolio_unlocked(&portfolio)
    }

    pub fn get_data_dir(&self) -> &PathBuf {
        &self.data_dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use rust_decimal::Decimal;
    use tempfile::TempDir;

    fn storage(dir: &TempDir) -> LocalStorage {
        LocalStorage {
            data_dir: dir.path().to_path_buf(),
        }
    }

    #[test]
    fn test_journal_replay_and_compaction() {
        let dir = tempfile::tempdir().unwrap();
        let storage = storage(&dir);

        let mut portfolio = Portfolio::new();
        portfolio.add_token(crate::models::Token::new(
            "BTC".to_string(),
            "bitcoin".to_string(),
            "Bitcoin".to_string(),
        ));
        storage
            .with_lock(|this| this.save_portfolio_unlocked(&portfolio))
            .unwrap();

        for price in [Decimal::new(50000, 0), Decimal::new(55000, 0)] {
            storage
                .append_transaction_from(move |_| {
                    Ok((
                        Transaction::new_buy(
                            "BTC".to_string(),
                            Decimal::new(1, 0),
                            price,
                            Utc::now(),
                        ),
                        (),
                    ))
                })
                .unwrap();
        }

        let loaded = storage.load_portfolio().unwrap();
        assert_eq!(loaded.transactions.len(), 2);

        storage.compact_unlocked().unwrap();
        let compacted = storage.load_portfolio().unwrap();
        assert_eq!(compacted.transactions.len(), 2);
        assert_eq!(fs::metadata(storage.journal_path()).unwrap().len(), 0);
    }

    #[test]
    fn test_snapshot_save_is_atomic_and_readable() {
        let dir = tempfile::tempdir().unwrap();
        let storage = storage(&dir);

        let mut portfolio = Portfolio::new();
        portfolio.add_token(crate::models::Token::new(
            "ETH".to_string(),
            "ethereum".to_string(),
            "Ethereum".to_string(),
        ));
        storage
            .with_lock(|this| this.save_portfolio_unlocked(&portfolio))
            .unwrap();

        let loaded = storage.load_portfolio().unwrap();
        assert!(loaded.tokens.contains_key("ETH"));
        assert!(!storage.portfolio_path().with_extension("tmp").exists());
    }
}
