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

        fs::create_dir_all(&data_dir).context("Failed to create data directory")?;

        Ok(Self { data_dir })
    }

    fn portfolio_path(&self) -> PathBuf {
        self.data_dir.join("portfolio.json")
    }

    fn journal_path(&self) -> PathBuf {
        self.data_dir.join("transactions.jsonl")
    }

    fn lock_db_path(&self) -> PathBuf {
        self.data_dir.join("portfolio.lock.db")
    }

    fn process_guard() -> MutexGuard<'static, ()> {
        PORTFOLIO_MUTEX.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn open_lock(&self) -> Result<Connection> {
        let conn = Connection::open(self.lock_db_path())
            .context("Failed to open portfolio lock database")?;
        conn.busy_timeout(Duration::from_secs(5))
            .context("Failed to configure portfolio lock timeout")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS portfolio_lock (id INTEGER PRIMARY KEY);
             INSERT OR IGNORE INTO portfolio_lock (id) VALUES (1);",
        )
        .context("Failed to initialize portfolio lock database")?;
        Ok(conn)
    }

    fn with_lock<T>(&self, f: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        let _guard = Self::process_guard();
        let conn = self.open_lock()?;
        conn.execute_batch("BEGIN EXCLUSIVE")
            .context("Failed to acquire portfolio lock")?;

        match f(self) {
            Ok(value) => {
                conn.execute_batch("COMMIT")
                    .context("Failed to commit portfolio lock")?;
                Ok(value)
            }
            Err(e) => {
                let _ = conn.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    pub fn load_portfolio(&self) -> Result<Portfolio> {
        self.with_lock(|this| this.load_portfolio_unlocked())
    }

    fn load_portfolio_unlocked(&self) -> Result<Portfolio> {
        let path = self.portfolio_path();
        let mut portfolio = if path.exists() {
            let json = fs::read_to_string(&path).context("Failed to read portfolio from disk")?;
            serde_json::from_str(&json).context("Failed to deserialize portfolio")?
        } else {
            Portfolio::new()
        };

        let journal = self.journal_path();
        if journal.exists() {
            let file = File::open(&journal).context("Failed to open transaction journal")?;
            let mut seen: HashSet<String> = portfolio
                .transactions
                .iter()
                .map(|tx| tx.id.clone())
                .collect();

            for line in BufReader::new(file).lines() {
                let line = line.context("Failed to read transaction journal")?;
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<Transaction>(&line) {
                    Ok(tx) => {
                        if seen.insert(tx.id.clone()) {
                            portfolio.transactions.push(tx);
                        }
                    }
                    Err(e) => eprintln!("Warning: skipping invalid journal line: {}", e),
                }
            }
        }

        Ok(portfolio)
    }

    fn save_portfolio_unlocked(&self, portfolio: &Portfolio) -> Result<()> {
        let path = self.portfolio_path();
        let parent = path
            .parent()
            .context("Portfolio path has no parent directory")?;

        let json =
            serde_json::to_string_pretty(portfolio).context("Failed to serialize portfolio")?;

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

    pub fn mutate_snapshot<T>(&self, f: impl FnOnce(&mut Portfolio) -> Result<T>) -> Result<T> {
        self.with_lock(|this| {
            let mut portfolio = this.load_portfolio_unlocked()?;
            let result = f(&mut portfolio)?;
            this.save_portfolio_unlocked(&portfolio)?;
            Ok(result)
        })
    }

    pub fn append_transaction_from<T>(
        &self,
        build: impl FnOnce(&Portfolio) -> Result<(Transaction, T)>,
    ) -> Result<(Transaction, T)> {
        self.with_lock(|this| {
            let portfolio = this.load_portfolio_unlocked()?;
            let (tx, result) = build(&portfolio)?;
            this.append_transaction_unlocked(&tx)?;
            Ok((tx, result))
        })
    }

    fn append_transaction_unlocked(&self, tx: &Transaction) -> Result<()> {
        self.recover_journal_unlocked()?;

        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(self.journal_path())
            .context("Failed to open transaction journal")?;

        if file.metadata()?.len() > 0 {
            file.seek(SeekFrom::End(-1))?;
            let mut last = [0u8; 1];
            file.read_exact(&mut last)?;
            if last[0] != b'\n' {
                file.write_all(b"\n")?;
            }
        }

        let line = serde_json::to_string(tx).context("Failed to serialize transaction")?;
        file.write_all(line.as_bytes())
            .context("Failed to append transaction")?;
        file.write_all(b"\n")
            .context("Failed to terminate journal line")?;
        file.flush()
            .context("Failed to flush transaction journal")?;
        file.sync_all()
            .context("Failed to sync transaction journal")?;
        drop(file);

        self.compact_if_needed_unlocked()
    }

    pub fn compact(&self) -> Result<usize> {
        self.with_lock(|this| this.compact_unlocked())
    }

    fn recover_journal_unlocked(&self) -> Result<usize> {
        let path = self.journal_path();
        if !path.exists() {
            return Ok(0);
        }

        let file = File::open(&path).context("Failed to open transaction journal")?;
        let mut valid = Vec::new();
        let mut removed = 0;

        for line in BufReader::new(file).lines() {
            let line = line.context("Failed to read transaction journal")?;
            if line.trim().is_empty() {
                removed += 1;
                continue;
            }
            if serde_json::from_str::<Transaction>(&line).is_ok() {
                valid.push(line);
            } else {
                removed += 1;
            }
        }

        if removed == 0 {
            return Ok(0);
        }

        let parent = path
            .parent()
            .context("Journal path has no parent directory")?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)
            .context("Failed to create temporary journal")?;
        for line in valid {
            writeln!(temp, "{}", line).context("Failed to rewrite journal")?;
        }
        temp.as_file()
            .sync_all()
            .context("Failed to sync recovered journal")?;
        temp.persist(&path)
            .context("Failed to persist recovered journal")?;

        Ok(removed)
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

    fn compact_unlocked(&self) -> Result<usize> {
        let recovered = self.recover_journal_unlocked()?;
        let portfolio = self.load_portfolio_unlocked()?;
        self.save_portfolio_unlocked(&portfolio)?;
        Ok(recovered)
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

    #[test]
    fn test_journal_recovery_removes_invalid_tail() {
        let dir = tempfile::tempdir().unwrap();
        let storage = storage(&dir);

        storage
            .append_transaction_from(|_| {
                Ok((
                    Transaction::new_buy(
                        "BTC".to_string(),
                        Decimal::new(1, 0),
                        Decimal::new(50000, 0),
                        Utc::now(),
                    ),
                    (),
                ))
            })
            .unwrap();

        let mut file = OpenOptions::new()
            .append(true)
            .open(storage.journal_path())
            .unwrap();
        writeln!(file, "{{broken").unwrap();
        drop(file);

        let removed = storage.recover_journal_unlocked().unwrap();
        assert_eq!(removed, 1);
        let journal = fs::read_to_string(storage.journal_path()).unwrap();
        let lines: Vec<_> = journal.lines().collect();
        assert_eq!(lines.len(), 1);
        assert!(serde_json::from_str::<Transaction>(lines[0]).is_ok());
    }
}
