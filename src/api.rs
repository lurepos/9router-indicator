use crate::models::{
    parse_account_quota, AccountQuota, AuthStatusResponse, DashboardSnapshot, HealthResponse,
    LoginResponse, ProvidersResponse, UsageStatsResponse, VersionResponse,
};
use chrono::Local;
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone)]
pub struct NineRouterClient {
    http: Client,
    base_url: String,
}

impl NineRouterClient {
    pub fn new(base_url: &str) -> Result<Self, String> {
        let http = Client::builder()
            .cookie_store(true)
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

        Ok(Self {
            http,
            base_url: base_url.trim().trim_end_matches('/').to_string(),
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        let resp = self
            .http
            .get(self.url(path))
            .send()
            .await
            .map_err(|e| format!("GET {path} failed: {e}"))?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("GET {path} returned {status}: {}", extract_error(&body)));
        }

        resp.json::<T>()
            .await
            .map_err(|e| format!("Invalid JSON from {path}: {e}"))
    }

    pub async fn health(&self) -> Result<HealthResponse, String> {
        self.get_json("/api/health").await
    }

    pub async fn version(&self) -> Result<VersionResponse, String> {
        self.get_json("/api/version").await
    }

    pub async fn auth_status(&self) -> Result<AuthStatusResponse, String> {
        self.get_json("/api/auth/status").await
    }

    pub async fn login(&self, password: &str) -> Result<LoginResponse, String> {
        let resp = self
            .http
            .post(self.url("/api/auth/login"))
            .json(&json!({ "password": password }))
            .send()
            .await
            .map_err(|e| format!("Login request failed: {e}"))?;

        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        let parsed: LoginResponse = serde_json::from_str(&text).unwrap_or_default();

        if status.is_success() && parsed.success {
            return Ok(parsed);
        }

        let err = parsed
            .error
            .clone()
            .unwrap_or_else(|| extract_error(&text));
        Err(format!("Login failed ({status}): {err}"))
    }

    pub async fn logout(&self) -> Result<(), String> {
        let resp = self
            .http
            .post(self.url("/api/auth/logout"))
            .send()
            .await
            .map_err(|e| format!("Logout failed: {e}"))?;
        if resp.status().is_success() {
            Ok(())
        } else {
            Err(format!("Logout returned {}", resp.status()))
        }
    }

    /// Mirrors `/dashboard/quota`: lists provider connections and fetches `/api/usage/{id}`
    /// for each eligible active account.
    pub async fn fetch_quotas(&self, force: bool) -> Result<Vec<AccountQuota>, String> {
        let providers = self.get_json::<ProvidersResponse>("/api/providers").await?;
        let eligible: Vec<_> = providers
            .connections
            .into_iter()
            .filter(|c| c.supports_quota() && !c.id.is_empty())
            .collect();

        let mut results = Vec::new();
        for conn in eligible {
            let path = if force {
                format!("/api/usage/{}?force=1", conn.id)
            } else {
                format!("/api/usage/{}", conn.id)
            };
            match self.get_json::<Value>(&path).await {
                Ok(data) => {
                    if let Some(aq) = parse_account_quota(&conn, &data) {
                        results.push(aq);
                    }
                }
                Err(e) => {
                    // Only surface error if it isn't a 404/unsupported message.
                    if !e.contains("404") {
                        let account_name = conn.display_name();
                        results.push(AccountQuota {
                            provider: conn.provider,
                            account_name,
                            plan: None,
                            quotas: Vec::new(),
                            error: Some(e),
                        });
                    }
                }
            }
        }

        results.sort_by(|a, b| {
            a.provider
                .cmp(&b.provider)
                .then_with(|| a.account_name.cmp(&b.account_name))
        });

        Ok(results)
    }

    pub async fn fetch_snapshot(
        &self,
        usage_period: &str,
        fetch_quotas_now: bool,
        force_quotas: bool,
        cached_quotas: &[AccountQuota],
        cached_quotas_updated: &Option<String>,
    ) -> DashboardSnapshot {
        let mut snap = DashboardSnapshot {
            last_updated: Some(Local::now().format("%H:%M:%S").to_string()),
            quotas: cached_quotas.to_vec(),
            quotas_updated: cached_quotas_updated.clone(),
            ..Default::default()
        };

        // 1. Check health first
        match self.health().await {
            Ok(h) if h.ok => snap.online = true,
            Ok(_) => {
                snap.online = false;
                snap.last_error = Some("Health endpoint returned ok=false".to_string());
                return snap;
            }
            Err(e) => {
                snap.online = false;
                snap.last_error = Some(e);
                return snap;
            }
        }

        // 2. Public endpoints
        if let Ok(v) = self.version().await {
            snap.version = Some(v);
        }

        if let Ok(auth) = self.auth_status().await {
            snap.auth_required = auth.require_login;
            snap.authenticated = auth.authenticated || !auth.require_login;
        } else {
            snap.auth_required = false;
            snap.authenticated = true;
        }

        if snap.auth_required && !snap.authenticated {
            snap.last_error = Some("Authentication required — open Settings (⚙) to sign in.".to_string());
            return snap;
        }

        // 3. Usage stats + (optional/throttled) quotas
        let usage_path = format!("/api/usage/stats?period={usage_period}");
        let mut errors = Vec::new();

        match self.get_json::<UsageStatsResponse>(&usage_path).await {
            Ok(u) => snap.usage = Some(u),
            Err(e) => errors.push(e),
        }

        if fetch_quotas_now {
            match self.fetch_quotas(force_quotas).await {
                Ok(q) => {
                    snap.quotas = q;
                    snap.quotas_updated = Some(Local::now().format("%H:%M:%S").to_string());
                }
                Err(e) => errors.push(e),
            }
        }

        if !errors.is_empty() {
            snap.last_error = Some(errors.join(" | "));
        }

        snap
    }
}

fn extract_error(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if let Some(msg) = v.get("error").and_then(|e| e.as_str()) {
            return msg.to_string();
        }
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "empty response".to_string()
    } else if trimmed.len() > 140 {
        format!("{}...", &trimmed[..140])
    } else {
        trimmed.to_string()
    }
}
