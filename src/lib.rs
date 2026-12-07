//! Instantly.ai API v1 client for Laravel for Rust: campaigns, leads, sending accounts and
//! warmup, campaign analytics and the blocklist.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// Package config, read from `INSTANTLY_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantlyConfig {
    /// `INSTANTLY_API_KEY`, sent as `api_key` (query on GET, body on POST).
    pub api_key: String,
    /// `INSTANTLY_BASE_URL`, default `https://api.instantly.ai/api/v1`.
    pub base_url: String,
}

impl Default for InstantlyConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: "https://api.instantly.ai/api/v1".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum InstantlyError {
    /// A required argument is missing; nothing was sent.
    InvalidArgument(&'static str),
    /// Instantly refused the call: its `message`, `error` or first error title, the HTTP status
    /// and the whole JSON body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for InstantlyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => f.write_str(message),
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Instantly request failed: {error}"),
        }
    }
}

impl std::error::Error for InstantlyError {}

pub type Result<T> = std::result::Result<T, InstantlyError>;

/// Paging; `None` fields aren't sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Page {
    pub limit: Option<u32>,
    pub skip: Option<u32>,
}

impl Page {
    fn query(self) -> Vec<(&'static str, String)> {
        [("limit", self.limit), ("skip", self.skip)]
            .into_iter()
            .filter_map(|(k, v)| Some((k, v?.to_string())))
            .collect()
    }
}

/// Instantly.ai API v1 client.
#[derive(Debug, Clone, Default)]
pub struct Instantly {
    config: InstantlyConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Instantly {
    #[must_use]
    pub fn new(config: InstantlyConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let pending = PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .accept_json();
        let response = request(pending)
            .send()
            .await
            .map_err(InstantlyError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"]
                .as_str()
                .or_else(|| body["error"].as_str())
                .or_else(|| body["errors"][0]["title"].as_str())
                .map_or_else(
                    || format!("Instantly API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(InstantlyError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, mut query: Vec<(&str, String)>) -> Result<Value> {
        query.push(("api_key", self.config.api_key.clone()));
        self.send(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        let mut body = match body {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        body.insert("api_key".into(), json!(self.config.api_key));
        self.send(|r| r.post(path).json(Value::Object(body))).await
    }

    #[must_use]
    pub const fn campaigns(&self) -> Campaigns<'_> {
        Campaigns(self)
    }

    #[must_use]
    pub const fn leads(&self) -> Leads<'_> {
        Leads(self)
    }

    #[must_use]
    pub const fn accounts(&self) -> Accounts<'_> {
        Accounts(self)
    }

    /// Campaign totals; dates are `YYYY-MM-DD`.
    pub async fn campaign_summary(
        &self,
        campaign_id: &str,
        start_date: Option<&str>,
        end_date: Option<&str>,
    ) -> Result<Value> {
        self.post(
            "/analytics/campaign/summary",
            dated(campaign_id, start_date, end_date),
        )
        .await
    }

    /// Per-step campaign stats.
    pub async fn campaign_steps(
        &self,
        campaign_id: &str,
        start_date: Option<&str>,
        end_date: Option<&str>,
    ) -> Result<Value> {
        self.post(
            "/analytics/campaign/step",
            dated(campaign_id, start_date, end_date),
        )
        .await
    }

    /// Campaign counts for the whole account.
    pub async fn account_count(&self, start_date: &str, end_date: &str) -> Result<Value> {
        self.post(
            "/analytics/campaign/count",
            json!({ "start_date": start_date, "end_date": end_date }),
        )
        .await
    }

    pub async fn blocklist(&self) -> Result<Value> {
        self.get("/blocklist", Vec::new()).await
    }

    /// Block emails or domains.
    pub async fn block(&self, entries: &[&str]) -> Result<Value> {
        if entries.is_empty() {
            return Err(InstantlyError::InvalidArgument(
                "The \"entries\" array must not be empty.",
            ));
        }
        self.post("/blocklist/add", json!({ "entries": entries }))
            .await
    }
}

fn dated(campaign_id: &str, start_date: Option<&str>, end_date: Option<&str>) -> Value {
    let mut body = json!({ "campaign_id": campaign_id });
    if let Some(start) = start_date {
        body["start_date"] = json!(start);
    }
    if let Some(end) = end_date {
        body["end_date"] = json!(end);
    }
    body
}

/// Campaigns.
pub struct Campaigns<'a>(&'a Instantly);

#[allow(clippy::missing_errors_doc)]
impl Campaigns<'_> {
    pub async fn list(&self, page: Page) -> Result<Value> {
        self.0.get("/campaign/list", page.query()).await
    }

    pub async fn get(&self, campaign_id: &str) -> Result<Value> {
        self.0
            .get(
                "/campaign/get",
                vec![("campaign_id", campaign_id.to_owned())],
            )
            .await
    }

    pub async fn status(&self, campaign_id: &str) -> Result<Value> {
        self.0
            .get(
                "/campaign/get/status",
                vec![("campaign_id", campaign_id.to_owned())],
            )
            .await
    }

    pub async fn launch(&self, campaign_id: &str) -> Result<Value> {
        self.0
            .post("/campaign/launch", json!({ "campaign_id": campaign_id }))
            .await
    }

    pub async fn pause(&self, campaign_id: &str) -> Result<Value> {
        self.0
            .post("/campaign/pause", json!({ "campaign_id": campaign_id }))
            .await
    }
}

/// Leads of a campaign.
pub struct Leads<'a>(&'a Instantly);

#[allow(clippy::missing_errors_doc)]
impl Leads<'_> {
    pub async fn list(&self, campaign_id: &str, page: Page) -> Result<Value> {
        let mut query = vec![("campaign_id", campaign_id.to_owned())];
        query.extend(page.query());
        self.0.get("/lead/get", query).await
    }

    /// `lead` needs `email`; e.g. `{"email": .., "first_name": .., "company_name": ..}`.
    pub async fn add(&self, campaign_id: &str, lead: Value) -> Result<Value> {
        if !lead["email"].as_str().is_some_and(|e| !e.is_empty()) {
            return Err(InstantlyError::InvalidArgument(
                "The \"email\" key is required.",
            ));
        }
        self.0
            .post(
                "/lead/add",
                json!({ "campaign_id": campaign_id, "leads": [lead] }),
            )
            .await
    }

    pub async fn delete(&self, campaign_id: &str, email: &str) -> Result<Value> {
        self.0
            .post(
                "/lead/delete",
                json!({ "campaign_id": campaign_id, "delete_list": [email] }),
            )
            .await
    }

    pub async fn status(&self, campaign_id: &str, email: &str) -> Result<Value> {
        self.0
            .get(
                "/lead/get/status",
                vec![
                    ("campaign_id", campaign_id.to_owned()),
                    ("email", email.to_owned()),
                ],
            )
            .await
    }
}

/// Sending accounts.
pub struct Accounts<'a>(&'a Instantly);

#[allow(clippy::missing_errors_doc)]
impl Accounts<'_> {
    pub async fn list(&self, page: Page) -> Result<Value> {
        self.0.get("/account/list", page.query()).await
    }

    pub async fn status(&self, email: &str) -> Result<Value> {
        self.0
            .get("/account/get/status", vec![("email", email.to_owned())])
            .await
    }

    pub async fn warmup_status(&self, email: &str) -> Result<Value> {
        self.0
            .get("/account/get/warmup", vec![("email", email.to_owned())])
            .await
    }
}

/// Reads `INSTANTLY_*` and registers a shared [`Instantly`] (`Inject<Instantly>`).
pub struct InstantlyServiceProvider;

impl ServiceProvider for InstantlyServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = InstantlyConfig::default();
        config.set(InstantlyConfig {
            api_key: env.get("INSTANTLY_API_KEY").unwrap_or_default(),
            base_url: env
                .get::<String>("INSTANTLY_BASE_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.base_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<InstantlyConfig>().clone();
        app.instance(Instantly::new(config));
    }
}
