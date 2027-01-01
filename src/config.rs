use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Base URL of the remote 9router instance (e.g. http://192.168.1.50:20128)
    pub endpoint: String,
    /// Dashboard polling interval in seconds
    pub poll_interval_secs: u64,
    /// Period sent to /api/usage/stats (today, 24h, 7d, 30d, 60d, all)
    pub usage_period: String,
    /// Close button hides window to Windows tray instead of exiting
    pub minimize_to_tray: bool,
    /// Start hidden in the system tray when launched
    pub start_minimized: bool,
    /// Optional password remembered locally (plain JSON; leave empty to prompt per session)
    pub remembered_password: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            endpoint: "http://127.0.0.1:20128".to_string(),
            poll_interval_secs: 5,
            usage_period: "24h".to_string(),
            minimize_to_tray: true,
            start_minimized: false,
            remembered_password: None,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        let proj = ProjectDirs::from("", "", "9router-indicator")?;
        Some(proj.config_dir().join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str::<AppConfig>(&raw).unwrap_or_default().normalized(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        let path = Self::config_path().ok_or_else(|| "Unable to resolve %APPDATA% config path".to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        let cleaned = self.clone().normalized();
        let json = serde_json::to_string_pretty(&cleaned)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        fs::write(&path, json).map_err(|e| format!("Failed to write config: {e}"))?;
        Ok(path)
    }

    pub fn normalized(mut self) -> Self {
        let trimmed = self.endpoint.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            self.endpoint = "http://127.0.0.1:20128".to_string();
        } else if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
            self.endpoint = format!("http://{trimmed}");
        } else {
            self.endpoint = trimmed.to_string();
        }
        self.poll_interval_secs = self.poll_interval_secs.clamp(2, 300);
        if !matches!(
            self.usage_period.as_str(),
            "today" | "24h" | "7d" | "30d" | "60d" | "all"
        ) {
            self.usage_period = "24h".to_string();
        }
        self
    }

    pub fn dashboard_url(&self) -> String {
        format!("{}/dashboard", self.endpoint.trim_end_matches('/'))
    }
}
