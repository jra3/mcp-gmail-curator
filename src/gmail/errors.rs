use thiserror::Error;

use crate::oauth::flow::ExchangeError;
use rmcp::Error as McpError;

/// Stable error codes surfaced to MCP clients.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub enum ErrorCode {
    TokenRevoked,
    RateLimited,
    NotFound,
    InvalidArgument,
    PermissionDenied,
    Internal,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::TokenRevoked => "TOKEN_REVOKED",
            ErrorCode::RateLimited => "RATE_LIMITED",
            ErrorCode::NotFound => "NOT_FOUND",
            ErrorCode::InvalidArgument => "INVALID_ARGUMENT",
            ErrorCode::PermissionDenied => "PERMISSION_DENIED",
            ErrorCode::Internal => "INTERNAL",
        }
    }
}

#[derive(Debug, Error)]
pub enum GmailError {
    #[error("token revoked")]
    TokenRevoked,
    #[error("rate limited (retry after {retry_after_secs:?}s)")]
    RateLimited { retry_after_secs: Option<u64> },
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("internal error: {0}")]
    Internal(String),
}

impl GmailError {
    pub fn code(&self) -> ErrorCode {
        match self {
            GmailError::TokenRevoked => ErrorCode::TokenRevoked,
            GmailError::RateLimited { .. } => ErrorCode::RateLimited,
            GmailError::NotFound(_) => ErrorCode::NotFound,
            GmailError::InvalidArgument(_) => ErrorCode::InvalidArgument,
            GmailError::PermissionDenied(_) => ErrorCode::PermissionDenied,
            GmailError::Internal(_) => ErrorCode::Internal,
        }
    }

    pub fn from_status(status: reqwest::StatusCode, body: &str) -> Self {
        match status.as_u16() {
            400 => GmailError::InvalidArgument(body.to_string()),
            401 => GmailError::TokenRevoked,
            403 => GmailError::PermissionDenied(body.to_string()),
            404 => GmailError::NotFound(body.to_string()),
            429 => GmailError::RateLimited {
                retry_after_secs: None,
            },
            _ => GmailError::Internal(format!("HTTP {status}: {body}")),
        }
    }

    pub fn from_reqwest(e: reqwest::Error) -> Self {
        GmailError::Internal(e.to_string())
    }

    pub fn from_exchange(e: ExchangeError) -> Self {
        match e {
            ExchangeError::Revoked => GmailError::TokenRevoked,
            other => GmailError::Internal(other.to_string()),
        }
    }
}

impl From<GmailError> for McpError {
    fn from(e: GmailError) -> Self {
        let code_str = e.code().as_str();
        let data = Some(serde_json::json!({ "code": code_str }));
        match &e {
            GmailError::TokenRevoked => McpError::invalid_request(
                format!(
                    "{code_str}: refresh token expired or revoked. Run `mcp-gmail-curator reauth`."
                ),
                data,
            ),
            GmailError::RateLimited { retry_after_secs } => {
                let data = Some(serde_json::json!({
                    "code": code_str,
                    "retry_after_secs": retry_after_secs,
                }));
                McpError::internal_error(format!("{code_str}: Gmail API rate limit hit"), data)
            }
            GmailError::NotFound(msg) => {
                McpError::invalid_params(format!("{code_str}: {msg}"), data)
            }
            GmailError::InvalidArgument(msg) => {
                McpError::invalid_params(format!("{code_str}: {msg}"), data)
            }
            GmailError::PermissionDenied(msg) => {
                McpError::invalid_request(format!("{code_str}: {msg}"), data)
            }
            GmailError::Internal(msg) => {
                McpError::internal_error(format!("{code_str}: {msg}"), data)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_401_to_token_revoked() {
        let e = GmailError::from_status(reqwest::StatusCode::UNAUTHORIZED, "");
        assert!(matches!(e, GmailError::TokenRevoked));
        assert_eq!(e.code().as_str(), "TOKEN_REVOKED");
    }

    #[test]
    fn maps_404_to_not_found() {
        let e = GmailError::from_status(reqwest::StatusCode::NOT_FOUND, "thread missing");
        assert!(matches!(e, GmailError::NotFound(_)));
    }

    #[test]
    fn maps_500_to_internal() {
        let e = GmailError::from_status(reqwest::StatusCode::INTERNAL_SERVER_ERROR, "x");
        assert!(matches!(e, GmailError::Internal(_)));
    }

    #[test]
    fn from_exchange_revoked_maps_to_token_revoked() {
        let e = GmailError::from_exchange(ExchangeError::Revoked);
        assert!(matches!(e, GmailError::TokenRevoked));
    }
}
