use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    pub github: GitHubConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "auth_type")]
pub enum GitHubAuth {
    #[serde(rename = "token")]
    PersonalAccessToken { token: String },
    #[serde(rename = "github_app")]
    GitHubApp {
        app_id: u64,
        private_key_path: String,
        #[serde(default)]
        installation_id: Option<u64>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GitHubConfig {
    #[serde(flatten)]
    pub auth: GitHubAuth,
    #[serde(default)]
    pub default_owner: Option<String>,
    #[serde(default)]
    pub default_repo: Option<String>,
}

impl Config {
    pub fn load() -> Result<Self> {
        // Try to load from current directory first
        let local_path = PathBuf::from("config.toml");
        if local_path.exists() {
            return Self::load_from_path(&local_path);
        }

        // Try to load from home directory
        if let Some(home_dir) = dirs::home_dir() {
            let home_path = home_dir.join(".ghtui").join("config.toml");
            if home_path.exists() {
                return Self::load_from_path(&home_path);
            }
        }

        anyhow::bail!(
            "Config file not found. Please create config.toml in the current directory or ~/.ghtui/config.toml"
        )
    }

    fn load_from_path(path: &PathBuf) -> Result<Self> {
        let contents = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {:?}", path))?;

        let config: Config = toml::from_str(&contents)
            .with_context(|| format!("Failed to parse config file: {:?}", path))?;

        Ok(config)
    }
}
