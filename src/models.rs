use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    #[serde(default)]
    pub ok: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VersionResponse {
    #[serde(default)]
    pub current_version: String,
    #[serde(default)]
    pub latest_version: Option<String>,
    #[serde(default)]
    pub has_update: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatusResponse {
    #[serde(default = "default_true")]
    pub require_login: bool,
    #[serde(default)]
    pub authenticated: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    #[serde(default)]
    pub success: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProvidersResponse {
    #[serde(default)]
    pub connections: Vec<ProviderConnection>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConnection {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub auth_type: Option<String>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub test_status: Option<String>,
}

impl ProviderConnection {
    pub fn display_name(&self) -> String {
        self.name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| self.email.as_deref().filter(|s| !s.trim().is_empty()))
            .unwrap_or(&self.provider)
            .to_string()
    }

    pub fn active(&self) -> bool {
        self.is_active.unwrap_or(true)
    }

    /// Mirrors /dashboard/quota eligibility: OAuth connections plus apikey providers
    /// that 9router exposes via `/api/usage/[connectionId]`.
    pub fn supports_quota(&self) -> bool {
        if !self.active() {
            return false;
        }
        matches!(
            self.auth_type.as_deref(),
            Some("oauth") | Some("apikey") | Some("api_key")
        )
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UsageStatsResponse {
    #[serde(default)]
    pub total_requests: u64,
    #[serde(default)]
    pub total_prompt_tokens: u64,
    #[serde(default)]
    pub total_completion_tokens: u64,
    #[serde(default)]
    pub total_cost: f64,
    #[serde(default)]
    pub active_requests: Vec<ActiveRequest>,
    #[serde(default)]
    pub recent_requests: Vec<RecentRequest>,
    #[serde(default)]
    pub error_provider: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RecentRequest {
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
    #[serde(default)]
    pub cached_tokens: u64,
    #[serde(default)]
    pub status: String,
}

impl RecentRequest {
    /// Mirrors UsageStats.js: `!r.status || r.status === "ok" || r.status === "success"`.
    pub fn is_ok(&self) -> bool {
        self.status.is_empty() || self.status == "ok" || self.status == "success"
    }

    /// Mirrors `timeAgo(timestamp)` in 9router's `UsageStats.js`.
    pub fn time_ago(&self) -> String {
        let Ok(dt) = DateTime::parse_from_rfc3339(&self.timestamp) else {
            return "—".to_string();
        };
        let diff = Utc::now()
            .signed_duration_since(dt.with_timezone(&Utc))
            .num_seconds()
            .max(0);
        if diff < 60 {
            format!("{diff}s ago")
        } else if diff < 3600 {
            format!("{}m ago", diff / 60)
        } else if diff < 86400 {
            format!("{}h ago", diff / 3600)
        } else {
            format!("{}d ago", diff / 86400)
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ActiveRequest {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub count: u64,
}

/// Normalized quota bar row matching 9router's `QuotaProgressBar.js`.
#[derive(Debug, Clone)]
pub struct QuotaBar {
    pub label: String,
    pub used: Option<f64>,
    pub total: Option<f64>,
    pub remaining_pct: f32,
    pub unlimited: bool,
    pub reset_at: Option<String>,
    pub recurring: bool,
}

impl QuotaBar {
    /// Human-friendly countdown matching 9router's `/dashboard/quota`.
    pub fn reset_countdown(&self) -> Option<String> {
        let raw = self.reset_at.as_deref()?;
        let dt = DateTime::parse_from_rfc3339(raw).ok()?.with_timezone(&Utc);
        let diff = dt.signed_duration_since(Utc::now());
        if diff.num_seconds() <= 0 {
            return Some("now".to_string());
        }
        let total_mins = diff.num_minutes();
        let days = total_mins / (60 * 24);
        let hours = (total_mins % (60 * 24)) / 60;
        let mins = total_mins % 60;

        let word = if self.recurring { "Reset" } else { "Expires" };
        let span = if days > 0 {
            format!("{days}d {hours}h")
        } else if hours > 0 {
            format!("{hours}h {mins}m")
        } else {
            format!("{}m", mins.max(1))
        };
        Some(format!("{word} in {span}"))
    }
}

/// One provider account's quota card as returned by `/api/usage/[connectionId]`.
#[derive(Debug, Clone)]
pub struct AccountQuota {
    pub provider: String,
    pub account_name: String,
    pub plan: Option<String>,
    pub quotas: Vec<QuotaBar>,
    pub error: Option<String>,
}

/// Parses 9router's flexible `/api/usage/[connectionId]` payload into normalized quota bars.
pub fn parse_account_quota(conn: &ProviderConnection, data: &Value) -> Option<AccountQuota> {
    let plan = data
        .get("plan")
        .or_else(|| data.get("planName"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    // Skip connections explicitly reporting "Usage not available for this connection".
    if let Some(msg) = data.get("message").and_then(|v| v.as_str()) {
        if msg.to_lowercase().contains("not available") {
            return None;
        }
    }

    if let Some(err) = data.get("error").and_then(|v| v.as_str()) {
        if !err.trim().is_empty() {
            return Some(AccountQuota {
                provider: conn.provider.clone(),
                account_name: conn.display_name(),
                plan,
                quotas: Vec::new(),
                error: Some(err.to_string()),
            });
        }
    }

    let mut quotas = Vec::new();
    match data.get("quotas") {
        Some(Value::Object(map)) => {
            for (key, val) in map {
                if let Some(bar) = parse_quota_entry(key, val) {
                    quotas.push(bar);
                }
            }
        }
        Some(Value::Array(arr)) => {
            for (idx, val) in arr.iter().enumerate() {
                let fallback = format!("Quota {}", idx + 1);
                if let Some(bar) = parse_quota_entry(&fallback, val) {
                    quotas.push(bar);
                }
            }
        }
        _ => {
            // Some providers return used/total/remainingPercentage at top level.
            if let Some(bar) = parse_quota_entry("Quota", data) {
                quotas.push(bar);
            }
        }
    }

    if quotas.is_empty() && plan.is_none() {
        return None;
    }

    quotas.sort_by(|a, b| a.label.cmp(&b.label));

    Some(AccountQuota {
        provider: conn.provider.clone(),
        account_name: conn.display_name(),
        plan,
        quotas,
        error: None,
    })
}

fn parse_quota_entry(default_key: &str, v: &Value) -> Option<QuotaBar> {
    let obj = v.as_object()?;
    let label = obj
        .get("displayName")
        .or_else(|| obj.get("name"))
        .or_else(|| obj.get("label"))
        .and_then(|x| x.as_str())
        .map(prettify_quota_label)
        .unwrap_or_else(|| prettify_quota_label(default_key));

    let unlimited = obj
        .get("unlimited")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    let recurring = obj
        .get("recurring")
        .and_then(|x| x.as_bool())
        .unwrap_or(true);
    let used = obj.get("used").and_then(value_to_f64);
    let total = obj.get("total").and_then(value_to_f64);
    let remaining_pct_raw = obj.get("remainingPercentage").and_then(value_to_f64);
    let remaining_val = obj.get("remaining").and_then(value_to_f64);
    let reset_at = obj
        .get("resetAt")
        .or_else(|| obj.get("resetTime"))
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty());

    let remaining_pct = if unlimited {
        100.0
    } else if let Some(rp) = remaining_pct_raw {
        rp.clamp(0.0, 100.0) as f32
    } else if let (Some(u), Some(t)) = (used, total) {
        if t > 0.0 {
            (((t - u) / t) * 100.0).clamp(0.0, 100.0) as f32
        } else {
            return None;
        }
    } else if let (Some(r), Some(t)) = (remaining_val, total) {
        if t > 0.0 {
            ((r / t) * 100.0).clamp(0.0, 100.0) as f32
        } else {
            return None;
        }
    } else {
        return None;
    };

    Some(QuotaBar {
        label,
        used,
        total,
        remaining_pct,
        unlimited,
        reset_at,
        recurring,
    })
}

fn value_to_f64(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_i64().map(|n| n as f64))
        .or_else(|| v.as_u64().map(|n| n as f64))
        .filter(|n| n.is_finite())
}

fn prettify_quota_label(raw: &str) -> String {
    match raw {
        "five_hour" => "5h Session".to_string(),
        "seven_day" => "Weekly".to_string(),
        "seven_day_opus" => "Opus Weekly".to_string(),
        "seven_day_sonnet" => "Sonnet Weekly".to_string(),
        "gemini_session" => "Gemini Session".to_string(),
        "gemini_weekly" => "Gemini Weekly".to_string(),
        "claude_gpt_session" => "Claude/GPT Session".to_string(),
        "claude_gpt_weekly" => "Claude/GPT Weekly".to_string(),
        other => other.replace('_', " "),
    }
}

/// Complete snapshot fetched by the background worker (Usage + Quotas only).
#[derive(Debug, Clone, Default)]
pub struct DashboardSnapshot {
    pub online: bool,
    pub auth_required: bool,
    pub authenticated: bool,
    pub version: Option<VersionResponse>,
    pub usage: Option<UsageStatsResponse>,
    pub quotas: Vec<AccountQuota>,
    pub quotas_updated: Option<String>,
    pub last_error: Option<String>,
    pub last_updated: Option<String>,
}

/// Mirrors 9router's `DEPLETED_QUOTA_THRESHOLD = 5` in ProviderLimits/utils.js.
pub const DEPLETED_QUOTA_THRESHOLD: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    /// At least one quota bar has free quota remaining (> 5% or unlimited).
    QuotaFree,
    /// Measured quotas exist and every single one is depleted (<= 5%).
    QuotaDepleted,
    /// Connected, waiting for dashboard sign-in.
    AuthRequired,
    /// Offline or no quota measurements available yet.
    NoData,
}

impl DashboardSnapshot {
    pub fn quota_summary(&self) -> (usize, usize) {
        let mut total_bars = 0usize;
        let mut free_bars = 0usize;
        for account in &self.quotas {
            for q in &account.quotas {
                total_bars += 1;
                if q.unlimited || q.remaining_pct > DEPLETED_QUOTA_THRESHOLD {
                    free_bars += 1;
                }
            }
        }
        (free_bars, total_bars)
    }

    pub fn state(&self) -> ConnectionState {
        if self.online && self.auth_required && !self.authenticated {
            return ConnectionState::AuthRequired;
        }
        if !self.online {
            return ConnectionState::NoData;
        }
        let (free_bars, total_bars) = self.quota_summary();
        if total_bars == 0 {
            return ConnectionState::NoData;
        }
        if free_bars > 0 {
            ConnectionState::QuotaFree
        } else {
            ConnectionState::QuotaDepleted
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn usage_stats_deserializes_with_and_without_recent_requests() {
        let with_recent = r#"{
            "totalRequests": 42,
            "totalPromptTokens": 1000,
            "totalCompletionTokens": 500,
            "totalCost": 0.1234,
            "recentRequests": [
                {
                    "timestamp": "2026-01-01T00:00:00Z",
                    "model": "claude-sonnet-4-5",
                    "provider": "anthropic",
                    "promptTokens": 1200,
                    "completionTokens": 340,
                    "cachedTokens": 500,
                    "status": "ok"
                }
            ]
        }"#;
        let parsed: UsageStatsResponse = serde_json::from_str(with_recent).unwrap();
        assert_eq!(parsed.recent_requests.len(), 1);
        assert_eq!(parsed.recent_requests[0].model, "claude-sonnet-4-5");
        assert_eq!(parsed.recent_requests[0].prompt_tokens, 1200);
        assert_eq!(parsed.recent_requests[0].completion_tokens, 340);
        assert_eq!(parsed.recent_requests[0].cached_tokens, 500);
        assert!(parsed.recent_requests[0].is_ok());

        let without_recent = r#"{"totalRequests": 1}"#;
        let parsed_empty: UsageStatsResponse = serde_json::from_str(without_recent).unwrap();
        assert!(parsed_empty.recent_requests.is_empty());
    }

    #[test]
    fn recent_request_is_ok_and_time_ago() {
        let ok_empty = RecentRequest {
            status: String::new(),
            ..Default::default()
        };
        assert!(ok_empty.is_ok());
        assert_eq!(ok_empty.time_ago(), "—");

        let ok_success = RecentRequest {
            status: "success".to_string(),
            timestamp: (Utc::now() - Duration::seconds(15)).to_rfc3339(),
            ..Default::default()
        };
        assert!(ok_success.is_ok());
        assert!(ok_success.time_ago().ends_with("s ago"));

        let err_req = RecentRequest {
            status: "error".to_string(),
            timestamp: (Utc::now() - Duration::minutes(5)).to_rfc3339(),
            ..Default::default()
        };
        assert!(!err_req.is_ok());
        assert_eq!(err_req.time_ago(), "5m ago");

        let old_req = RecentRequest {
            timestamp: (Utc::now() - Duration::hours(3)).to_rfc3339(),
            ..Default::default()
        };
        assert_eq!(old_req.time_ago(), "3h ago");

        let day_req = RecentRequest {
            timestamp: (Utc::now() - Duration::days(2)).to_rfc3339(),
            ..Default::default()
        };
        assert_eq!(day_req.time_ago(), "2d ago");
    }
}
