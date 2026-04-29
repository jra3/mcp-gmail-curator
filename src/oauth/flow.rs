use crate::config::{OAUTH_CLIENT_ID, SCOPES};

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

    PkceChallenge { code_verifier, code_challenge, method: "S256" }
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
