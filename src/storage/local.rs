use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

use crate::models::Portfolio;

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

        fs::write(self.portfolio_path(), json)
            .context("Failed to write portfolio to disk")?;

        Ok(())
    }

    pub fn load_portfolio(&self) -> Result<Portfolio> {
        let path = self.portfolio_path();

        if !path.exists() {
            return Ok(Portfolio::new());
        }

        let json = fs::read_to_string(path)
            .context("Failed to read portfolio from disk")?;

        let portfolio: Portfolio = serde_json::from_str(&json)
            .context("Failed to deserialize portfolio")?;

        Ok(portfolio)
    }

    pub fn get_data_dir(&self) -> &PathBuf {
        &self.data_dir
    }
}
