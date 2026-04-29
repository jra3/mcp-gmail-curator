use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::config::{ACCOUNT_FILE, CONFIG_DIR};

#[derive(Debug, Serialize, Deserialize)]
pub struct AccountConfig {
    pub email: String,
    pub granted_at: String, // RFC3339
}

pub fn config_dir() -> Result<PathBuf> {
    let base = dirs::config_dir().context("could not determine config dir")?;
    Ok(base.join(CONFIG_DIR))
}

pub fn account_path() -> Result<PathBuf> {
    Ok(config_dir()?.join(ACCOUNT_FILE))
}

pub fn save_account(cfg: &AccountConfig) -> Result<()> {
    let dir = config_dir()?;
    std::fs::create_dir_all(&dir)?;
    let path = account_path()?;
    let toml = toml::to_string_pretty(cfg)?;
    std::fs::write(path, toml)?;
    Ok(())
}

pub fn load_account() -> Result<AccountConfig> {
    let path = account_path()?;
    let raw = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?;
    let cfg: AccountConfig = toml::from_str(&raw)?;
    Ok(cfg)
}

pub fn load_email_from_config() -> Result<String> {
    if let Ok(e) = std::env::var("MCP_GMAIL_CURATOR_TEST_EMAIL") {
        return Ok(e);
    }
    Ok(load_account()?.email)
}
