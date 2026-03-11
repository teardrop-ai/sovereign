use anyhow::Result;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceCheckEntry {
    pub timestamp: DateTime<Utc>,
    pub token_symbol: String,
    pub coingecko_id: String,
    pub price_usd: f64,
    pub price_eth: f64,
}

pub struct PriceHistoryStore {
    db_path: PathBuf,
}

impl PriceHistoryStore {
    pub fn new(data_dir: &Path) -> Result<Self> {
        let db_path = data_dir.join("history.db");
        let store = Self { db_path };
        store.initialize()?;
        Ok(store)
    }

    fn open_conn(&self) -> Result<Connection> {
        Ok(Connection::open(&self.db_path)?)
    }

    fn initialize(&self) -> Result<()> {
        let conn = self.open_conn()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS price_checks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                token_symbol TEXT NOT NULL,
                coingecko_id TEXT NOT NULL,
                price_usd REAL NOT NULL,
                price_eth REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_price_checks_symbol
                ON price_checks(token_symbol);
            CREATE INDEX IF NOT EXISTS idx_price_checks_timestamp
                ON price_checks(timestamp);",
        )?;
        Ok(())
    }

    pub fn log_price_check(&self, entries: &[PriceCheckEntry]) -> Result<()> {
        let mut conn = self.open_conn()?;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO price_checks (timestamp, token_symbol, coingecko_id, price_usd, price_eth)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for entry in entries {
                stmt.execute(params![
                    entry.timestamp.to_rfc3339(),
                    entry.token_symbol,
                    entry.coingecko_id,
                    entry.price_usd,
                    entry.price_eth,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_history(&self, symbol: Option<&str>) -> Result<Vec<PriceCheckEntry>> {
        let conn = self.open_conn()?;
        let entries = if let Some(s) = symbol {
            let mut stmt = conn.prepare(
                "SELECT timestamp, token_symbol, coingecko_id, price_usd, price_eth
                 FROM price_checks WHERE token_symbol = ?1 ORDER BY timestamp DESC",
            )?;
            let rows: Vec<_> = stmt.query_map(params![s], map_row)?
                .filter_map(|r| r.ok())
                .filter_map(parse_entry)
                .collect();
            rows
        } else {
            let mut stmt = conn.prepare(
                "SELECT timestamp, token_symbol, coingecko_id, price_usd, price_eth
                 FROM price_checks ORDER BY timestamp DESC",
            )?;
            let rows: Vec<_> = stmt.query_map([], map_row)?
                .filter_map(|r| r.ok())
                .filter_map(parse_entry)
                .collect();
            rows
        };
        Ok(entries)
    }
}

type RowTuple = (String, String, String, f64, f64);

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RowTuple> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

fn parse_entry((ts_str, token_symbol, coingecko_id, price_usd, price_eth): RowTuple) -> Option<PriceCheckEntry> {
    let timestamp = ts_str.parse::<DateTime<Utc>>().ok()?;
    Some(PriceCheckEntry {
        timestamp,
        token_symbol,
        coingecko_id,
        price_usd,
        price_eth,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn temp_store() -> (PriceHistoryStore, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let store = PriceHistoryStore::new(dir.path()).unwrap();
        (store, dir)
    }

    #[test]
    fn test_log_and_retrieve_all() {
        let (store, _dir) = temp_store();
        let now = Utc::now();
        let entries = vec![
            PriceCheckEntry {
                timestamp: now,
                token_symbol: "BTC".to_string(),
                coingecko_id: "bitcoin".to_string(),
                price_usd: 50000.0,
                price_eth: 17.24,
            },
            PriceCheckEntry {
                timestamp: now,
                token_symbol: "ETH".to_string(),
                coingecko_id: "ethereum".to_string(),
                price_usd: 2900.0,
                price_eth: 1.0,
            },
        ];

        store.log_price_check(&entries).unwrap();

        let history = store.get_history(None).unwrap();
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn test_filter_by_symbol() {
        let (store, _dir) = temp_store();
        let now = Utc::now();
        let entries = vec![
            PriceCheckEntry {
                timestamp: now,
                token_symbol: "BTC".to_string(),
                coingecko_id: "bitcoin".to_string(),
                price_usd: 50000.0,
                price_eth: 17.24,
            },
            PriceCheckEntry {
                timestamp: now,
                token_symbol: "ETH".to_string(),
                coingecko_id: "ethereum".to_string(),
                price_usd: 2900.0,
                price_eth: 1.0,
            },
        ];

        store.log_price_check(&entries).unwrap();

        let btc_history = store.get_history(Some("BTC")).unwrap();
        assert_eq!(btc_history.len(), 1);
        assert_eq!(btc_history[0].token_symbol, "BTC");
    }

    #[test]
    fn test_empty_history() {
        let (store, _dir) = temp_store();
        let history = store.get_history(None).unwrap();
        assert!(history.is_empty());
    }

    #[test]
    fn test_multiple_price_checks() {
        let (store, _dir) = temp_store();
        let now = Utc::now();
        for i in 0..3 {
            let entry = PriceCheckEntry {
                timestamp: now,
                token_symbol: "BTC".to_string(),
                coingecko_id: "bitcoin".to_string(),
                price_usd: 50000.0 + (i as f64 * 1000.0),
                price_eth: 17.0,
            };
            store.log_price_check(&[entry]).unwrap();
        }
        let history = store.get_history(Some("BTC")).unwrap();
        assert_eq!(history.len(), 3);
    }
}
