use anyhow::Result;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use rusqlite::{params, Connection};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const HISTORY_RETENTION_DAYS: i64 = 365;
const MAX_HISTORY_ROWS: i64 = 200_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceCheckEntry {
    pub timestamp: DateTime<Utc>,
    pub token_symbol: String,
    pub coingecko_id: String,
    pub price_usd: Decimal,
    pub price_eth: Decimal,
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
                    entry.price_usd.to_f64().unwrap_or(0.0),
                    entry.price_eth.to_f64().unwrap_or(0.0),
                ])?;
            }
        }
        let cutoff = (Utc::now() - ChronoDuration::days(HISTORY_RETENTION_DAYS)).to_rfc3339();
        prune(&tx, &cutoff, MAX_HISTORY_ROWS)?;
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
            let rows: Vec<_> = stmt
                .query_map(params![s], map_row)?
                .filter_map(|r| r.ok())
                .filter_map(parse_entry)
                .collect();
            rows
        } else {
            let mut stmt = conn.prepare(
                "SELECT timestamp, token_symbol, coingecko_id, price_usd, price_eth
                 FROM price_checks ORDER BY timestamp DESC",
            )?;
            let rows: Vec<_> = stmt
                .query_map([], map_row)?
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

fn prune(conn: &Connection, cutoff: &str, max_rows: i64) -> Result<usize> {
    let by_age = conn.execute(
        "DELETE FROM price_checks WHERE timestamp < ?1",
        params![cutoff],
    )?;
    let by_count = conn.execute(
        "DELETE FROM price_checks WHERE id IN (
            SELECT id FROM price_checks
            ORDER BY timestamp DESC, id DESC
            LIMIT -1 OFFSET ?1
         )",
        params![max_rows],
    )?;
    Ok(by_age + by_count)
}

fn parse_entry(
    (ts_str, token_symbol, coingecko_id, price_usd, price_eth): RowTuple,
) -> Option<PriceCheckEntry> {
    Some(PriceCheckEntry {
        timestamp: ts_str.parse::<DateTime<Utc>>().ok()?,
        token_symbol,
        coingecko_id,
        price_usd: Decimal::from_f64_retain(price_usd)?,
        price_eth: Decimal::from_f64_retain(price_eth)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
                price_usd: Decimal::new(50000, 0),
                price_eth: Decimal::new(1724, 2),
            },
            PriceCheckEntry {
                timestamp: now,
                token_symbol: "ETH".to_string(),
                coingecko_id: "ethereum".to_string(),
                price_usd: Decimal::new(2900, 0),
                price_eth: Decimal::new(1, 0),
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
                price_usd: Decimal::new(50000, 0),
                price_eth: Decimal::new(1724, 2),
            },
            PriceCheckEntry {
                timestamp: now,
                token_symbol: "ETH".to_string(),
                coingecko_id: "ethereum".to_string(),
                price_usd: Decimal::new(2900, 0),
                price_eth: Decimal::new(1, 0),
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
                price_usd: Decimal::new(50000, 0) + Decimal::new(1000 * i as i64, 0),
                price_eth: Decimal::new(17, 0),
            };
            store.log_price_check(&[entry]).unwrap();
        }
        let history = store.get_history(Some("BTC")).unwrap();
        assert_eq!(history.len(), 3);
    }

    #[test]
    fn test_old_entries_are_pruned() {
        let (store, _dir) = temp_store();
        let entries = vec![
            PriceCheckEntry {
                timestamp: Utc::now() - ChronoDuration::days(400),
                token_symbol: "OLD".to_string(),
                coingecko_id: "old".to_string(),
                price_usd: Decimal::new(1, 0),
                price_eth: Decimal::new(1, 0),
            },
            PriceCheckEntry {
                timestamp: Utc::now(),
                token_symbol: "NEW".to_string(),
                coingecko_id: "new".to_string(),
                price_usd: Decimal::new(2, 0),
                price_eth: Decimal::new(2, 0),
            },
        ];

        store.log_price_check(&entries).unwrap();

        let history = store.get_history(None).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].token_symbol, "NEW");
    }

    #[test]
    fn test_prune_enforces_row_cap() {
        let (store, _dir) = temp_store();
        let now = Utc::now();
        for i in 0..5 {
            let entry = PriceCheckEntry {
                timestamp: now,
                token_symbol: "BTC".to_string(),
                coingecko_id: "bitcoin".to_string(),
                price_usd: Decimal::new(i as i64, 0),
                price_eth: Decimal::new(1, 0),
            };
            store.log_price_check(&[entry]).unwrap();
        }

        let conn = store.open_conn().unwrap();
        let cutoff = (Utc::now() - ChronoDuration::days(HISTORY_RETENTION_DAYS)).to_rfc3339();
        let removed = prune(&conn, &cutoff, 2).unwrap();
        assert_eq!(removed, 3);
        assert_eq!(store.get_history(None).unwrap().len(), 2);
    }
}
