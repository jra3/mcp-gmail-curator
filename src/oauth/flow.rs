use crate::config::{OAUTH_CLIENT_ID, SCOPES};
use serde::Deserialize;
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Result of generating a PKCE pair.
pub struct PkceChallenge {
    pub code_verifier: String,
    pub code_challenge: String,
    pub method: &'static str,
}

/// Generate a PKCE code verifier (43-128 chars, unreserved) and S256 challenge.
pub fn generate_pkce() -> PkceChallenge {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use rand::RngCore;
    use sha2::{Digest, Sha256};

    let mut bytes = [0u8; 64];
    rand::thread_rng().fill_bytes(&mut bytes);
    let code_verifier = URL_SAFE_NO_PAD.encode(bytes);
    let challenge_bytes = Sha256::digest(code_verifier.as_bytes());
    let code_challenge = URL_SAFE_NO_PAD.encode(challenge_bytes);

    PkceChallenge {
        code_verifier,
        code_challenge,
        method: "S256",
    }
}

/// Build the Google OAuth authorize URL with PKCE + offline access + forced consent.
pub fn build_authorize_url(redirect_uri: &str, state: &str, code_challenge: &str) -> String {
    let scope = SCOPES.join(" ");
    let params = [
        ("client_id", OAUTH_CLIENT_ID),
        ("redirect_uri", redirect_uri),
        ("response_type", "code"),
        ("scope", scope.as_str()),
        ("state", state),
        ("code_challenge", code_challenge),
        ("code_challenge_method", "S256"),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    let qs = serde_urlencoded::to_string(params).expect("encoding cannot fail");
    format!("https://accounts.google.com/o/oauth2/v2/auth?{qs}")
}

/// Parsed OAuth redirect query parameters.
#[derive(Debug, Eq, PartialEq)]
pub struct OauthCallbackParams {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

/// Parse the request line of an HTTP request like `GET /?code=abc&state=xyz HTTP/1.1`.
/// Returns the query parameters from the path.
pub fn parse_callback_request_line(line: &str) -> Result<OauthCallbackParams, String> {
    // Format: METHOD SP path SP HTTP/version
    let mut parts = line.split_whitespace();
    let _method = parts.next().ok_or("missing method")?;
    let path = parts.next().ok_or("missing path")?;
    let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
        match k.as_ref() {
            "code" => code = Some(v.to_string()),
            "state" => state = Some(v.to_string()),
            "error" => error = Some(v.to_string()),
            _ => {}
        }
    }
    Ok(OauthCallbackParams { code, state, error })
}

#[derive(Debug, Error)]
pub enum ListenerError {
    #[error("failed to bind loopback listener: {0}")]
    Bind(std::io::Error),
    #[error("connection error: {0}")]
    Io(std::io::Error),
    #[error("invalid request: {0}")]
    BadRequest(String),
    #[error("oauth error returned by Google: {0}")]
    OAuthError(String),
    #[error("state mismatch: expected {expected}, got {got:?}")]
    StateMismatch {
        expected: String,
        got: Option<String>,
    },
}

/// Bind a loopback listener on a random port.
/// Returns the listener and the redirect URI to advertise to Google.
pub async fn bind_loopback() -> Result<(TcpListener, String), ListenerError> {
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .map_err(ListenerError::Bind)?;
    let port = listener.local_addr().map_err(ListenerError::Bind)?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}");
    Ok((listener, redirect_uri))
}

/// Wait for the OAuth redirect callback. Returns the auth code on success.
/// Verifies that the state in the callback matches `expected_state`.
pub async fn wait_for_callback(
    listener: TcpListener,
    expected_state: &str,
) -> Result<String, ListenerError> {
    let (mut stream, _) = listener.accept().await.map_err(ListenerError::Io)?;
    let (read_half, mut write_half) = stream.split();
    let mut reader = tokio::io::BufReader::new(read_half);
    let mut request_line = String::new();
    reader
        .read_line(&mut request_line)
        .await
        .map_err(ListenerError::Io)?;
    let params =
        parse_callback_request_line(request_line.trim_end()).map_err(ListenerError::BadRequest)?;

    let body = b"<html><body><h1>Authentication complete.</h1><p>You can close this window.</p></body></html>";
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    write_half
        .write_all(response.as_bytes())
        .await
        .map_err(ListenerError::Io)?;
    write_half
        .write_all(body)
        .await
        .map_err(ListenerError::Io)?;
    write_half.shutdown().await.ok();

    if let Some(err) = params.error {
        return Err(ListenerError::OAuthError(err));
    }
    if params.state.as_deref() != Some(expected_state) {
        return Err(ListenerError::StateMismatch {
            expected: expected_state.to_string(),
            got: params.state,
        });
    }
    params
        .code
        .ok_or_else(|| ListenerError::BadRequest("missing code".into()))
}

#[derive(Debug, Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
    scope: String,
    #[allow(dead_code)]
    token_type: String,
}

#[derive(Debug, Clone)]
pub struct AuthorizedTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub scopes: Vec<String>,
    pub expires_at: Instant,
}

#[derive(Debug, Clone)]
pub struct RefreshedToken {
    pub access_token: String,
    pub expires_at: Instant,
}

#[derive(Debug, Error)]
pub enum ExchangeError {
    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("token endpoint returned status {status}: {body}")]
    HttpStatus { status: u16, body: String },
    #[error(
        "missing refresh_token in response (did you forget access_type=offline + prompt=consent?)"
    )]
    MissingRefreshToken,
    #[error("token revoked (invalid_grant)")]
    Revoked,
    #[error("token store error: {0}")]
    TokenStore(String),
}

const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";

/// Exchange the authorization code for tokens (initial grant).
pub async fn exchange_code(
    http: &reqwest::Client,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
) -> Result<AuthorizedTokens, ExchangeError> {
    let resp = http
        .post(TOKEN_ENDPOINT)
        .form(&[
            ("client_id", crate::config::OAUTH_CLIENT_ID),
            ("client_secret", crate::config::OAUTH_CLIENT_SECRET),
            ("code", code),
            ("code_verifier", code_verifier),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri),
        ])
        .send()
        .await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        return Err(ExchangeError::HttpStatus {
            status: status.as_u16(),
            body,
        });
    }
    let parsed: GoogleTokenResponse =
        serde_json::from_str(&body).map_err(|e| ExchangeError::HttpStatus {
            status: 200,
            body: format!("malformed JSON: {e}"),
        })?;
    let refresh_token = parsed
        .refresh_token
        .ok_or(ExchangeError::MissingRefreshToken)?;
    let expires_at = Instant::now() + Duration::from_secs(parsed.expires_in.saturating_sub(60));
    Ok(AuthorizedTokens {
        access_token: parsed.access_token,
        refresh_token,
        scopes: parsed
            .scope
            .split_whitespace()
            .map(str::to_string)
            .collect(),
        expires_at,
    })
}

/// Refresh an access token using a stored refresh token.
pub async fn refresh_access_token(
    http: &reqwest::Client,
    refresh_token: &str,
) -> Result<RefreshedToken, ExchangeError> {
    let resp = http
        .post(TOKEN_ENDPOINT)
        .form(&[
            ("client_id", crate::config::OAUTH_CLIENT_ID),
            ("client_secret", crate::config::OAUTH_CLIENT_SECRET),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        if body.contains("invalid_grant") {
            return Err(ExchangeError::Revoked);
        }
        return Err(ExchangeError::HttpStatus {
            status: status.as_u16(),
            body,
        });
    }
    let parsed: GoogleTokenResponse =
        serde_json::from_str(&body).map_err(|e| ExchangeError::HttpStatus {
            status: 200,
            body: format!("malformed JSON: {e}"),
        })?;
    let expires_at = Instant::now() + Duration::from_secs(parsed.expires_in.saturating_sub(60));
    Ok(RefreshedToken {
        access_token: parsed.access_token,
        expires_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // PKCE tests
    #[test]
    fn pkce_verifier_has_min_length() {
        let p = generate_pkce();
        assert!(p.code_verifier.len() >= 43);
        assert!(p.code_verifier.len() <= 128);
        assert_eq!(p.method, "S256");
    }

    #[test]
    fn pkce_challenge_differs_from_verifier() {
        let p = generate_pkce();
        assert_ne!(p.code_verifier, p.code_challenge);
    }

    #[test]
    fn authorize_url_has_required_params() {
        let url = build_authorize_url("http://127.0.0.1:54321", "abc123", "xyz789");
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(url.contains("client_id="));
        assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A54321"));
        assert!(url.contains("state=abc123"));
        assert!(url.contains("code_challenge=xyz789"));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("access_type=offline"));
        assert!(url.contains("prompt=consent"));
        // All three scopes must appear (`+`-separated in the encoded scope param).
        assert!(url.contains("gmail.readonly"));
        assert!(url.contains("gmail.modify"));
        assert!(url.contains("gmail.settings.basic"));
    }

    // Parser tests
    #[test]
    fn parses_success_redirect() {
        let line = "GET /?code=4/0AeanS&state=abc123&scope=foo HTTP/1.1";
        let p = parse_callback_request_line(line).unwrap();
        assert_eq!(p.code.as_deref(), Some("4/0AeanS"));
        assert_eq!(p.state.as_deref(), Some("abc123"));
        assert_eq!(p.error, None);
    }

    #[test]
    fn parses_error_redirect() {
        let line = "GET /?error=access_denied&state=abc HTTP/1.1";
        let p = parse_callback_request_line(line).unwrap();
        assert_eq!(p.error.as_deref(), Some("access_denied"));
        assert_eq!(p.code, None);
    }

    #[test]
    fn rejects_garbled_line() {
        let p = parse_callback_request_line("");
        assert!(p.is_err());
    }

    // Async listener tests
    #[tokio::test]
    async fn listener_round_trip() {
        let (listener, redirect_uri) = bind_loopback().await.unwrap();
        let url = redirect_uri.clone();
        // Simulate Google's redirect by hitting the listener with a GET.
        let server = tokio::spawn(async move { wait_for_callback(listener, "the-state").await });
        let client_response = reqwest::get(format!("{url}/?code=the-code&state=the-state"))
            .await
            .unwrap();
        assert!(client_response.status().is_success());
        let code = server.await.unwrap().unwrap();
        assert_eq!(code, "the-code");
    }

    #[tokio::test]
    async fn listener_rejects_state_mismatch() {
        let (listener, redirect_uri) = bind_loopback().await.unwrap();
        let url = redirect_uri.clone();
        let server =
            tokio::spawn(async move { wait_for_callback(listener, "expected-state").await });
        let _ = reqwest::get(format!("{url}/?code=c&state=wrong-state"))
            .await
            .unwrap();
        let err = server.await.unwrap().unwrap_err();
        assert!(matches!(err, ListenerError::StateMismatch { .. }));
    }

    // GoogleTokenResponse parsing tests
    #[test]
    fn parses_valid_token_response() {
        let body = r#"{"access_token":"a","expires_in":3600,"refresh_token":"r","scope":"https://www.googleapis.com/auth/gmail.modify","token_type":"Bearer"}"#;
        let parsed: GoogleTokenResponse = serde_json::from_str(body).unwrap();
        assert_eq!(parsed.access_token, "a");
        assert_eq!(parsed.refresh_token.as_deref(), Some("r"));
    }

    #[test]
    fn parses_refresh_response_without_refresh_token() {
        let body = r#"{"access_token":"a2","expires_in":3500,"scope":"x","token_type":"Bearer"}"#;
        let parsed: GoogleTokenResponse = serde_json::from_str(body).unwrap();
        assert!(parsed.refresh_token.is_none());
    }
}
