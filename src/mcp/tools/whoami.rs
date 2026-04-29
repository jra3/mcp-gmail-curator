//! whoami tool — returns authenticated email and granted OAuth scopes.
//!
//! No Gmail API call is made. All data comes from `GmailClient::email()`
//! (a plain string getter) and the static `SCOPES` slice baked into the binary.

use serde::Serialize;

/// Response payload returned by the `whoami` tool.
#[derive(Debug, Serialize)]
pub struct WhoamiResponse {
    pub email: String,
    pub scopes: Vec<&'static str>,
    pub note: &'static str,
}

/// Build the whoami response for the given email address.
pub fn build_response(email: &str) -> WhoamiResponse {
    WhoamiResponse {
        email: email.to_string(),
        scopes: crate::config::SCOPES.to_vec(),
        note: "Refresh tokens for sensitive scopes expire 7 days after grant in OAuth Testing \
               mode. Run `mcp-gmail-curator reauth` if calls start returning TOKEN_REVOKED.",
    }
}
