use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

use crate::oauth::flow::{refresh_access_token, ExchangeError};
use crate::oauth::tokens::TokenStore;

/// Auth-aware Gmail HTTP client. Holds a refresh token (via TokenStore lookup)
/// and lazily refreshes the access token when needed.
pub struct GmailClient {
    http: reqwest::Client,
    email: String,
    token_store: Arc<dyn TokenStore>,
    cache: Mutex<Option<CachedAccessToken>>,
}

struct CachedAccessToken {
    access_token: String,
    expires_at: Instant,
}

impl GmailClient {
    pub fn new(email: String, token_store: Arc<dyn TokenStore>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("mcp-gmail-curator/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .expect("reqwest client");
        Self {
            http,
            email,
            token_store,
            cache: Mutex::new(None),
        }
    }

    pub fn email(&self) -> &str {
        &self.email
    }

    /// Get a current access token, refreshing if needed.
    pub async fn access_token(&self) -> Result<String, ExchangeError> {
        let mut cache = self.cache.lock().await;
        if let Some(c) = cache.as_ref() {
            if Instant::now() < c.expires_at {
                return Ok(c.access_token.clone());
            }
        }
        let refresh_token = self
            .token_store
            .get_refresh_token(&self.email)
            .map_err(|e| ExchangeError::TokenStore(e.to_string()))?;
        let refreshed = refresh_access_token(&self.http, &refresh_token).await?;
        *cache = Some(CachedAccessToken {
            access_token: refreshed.access_token.clone(),
            expires_at: refreshed.expires_at,
        });
        Ok(refreshed.access_token)
    }

    /// Issue a Gmail API request to `users/me/<path>` with auth header attached
    /// and a typed JSON response.
    pub async fn request<T>(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<serde_json::Value>,
    ) -> Result<T, super::errors::GmailError>
    where
        T: serde::de::DeserializeOwned,
    {
        let token = self
            .access_token()
            .await
            .map_err(super::errors::GmailError::from_exchange)?;
        let url = format!("https://gmail.googleapis.com/gmail/v1/users/me/{path}");
        let mut req = self.http.request(method, &url).bearer_auth(&token);
        if !query.is_empty() {
            req = req.query(query);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req
            .send()
            .await
            .map_err(super::errors::GmailError::from_reqwest)?;
        let status = resp.status();
        let body_text = resp
            .text()
            .await
            .map_err(super::errors::GmailError::from_reqwest)?;
        if !status.is_success() {
            return Err(super::errors::GmailError::from_status(status, &body_text));
        }
        serde_json::from_str::<T>(&body_text).map_err(|e| {
            super::errors::GmailError::Internal(format!("response parse: {e}; body: {body_text}"))
        })
    }

    /// Like `request` but for endpoints that return 204 No Content.
    pub async fn request_no_body(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<serde_json::Value>,
    ) -> Result<(), super::errors::GmailError> {
        let token = self
            .access_token()
            .await
            .map_err(super::errors::GmailError::from_exchange)?;
        let url = format!("https://gmail.googleapis.com/gmail/v1/users/me/{path}");
        let mut req = self.http.request(method, &url).bearer_auth(&token);
        if !query.is_empty() {
            req = req.query(query);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req
            .send()
            .await
            .map_err(super::errors::GmailError::from_reqwest)?;
        let status = resp.status();
        if !status.is_success() {
            let body_text = resp.text().await.unwrap_or_default();
            return Err(super::errors::GmailError::from_status(status, &body_text));
        }
        Ok(())
    }
}
