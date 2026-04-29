//! Build-time configuration baked into the binary.
//!
//! OAuth client credentials are read from gitignored files under `.secrets/`
//! at compile time via `include_str!`. The repo never ships credentials;
//! anyone building the binary must register their own GCP OAuth Desktop
//! client and populate `.secrets/oauth_client_id` and
//! `.secrets/oauth_client_secret` (single-line, no quotes). See README.

/// Google OAuth Desktop client ID, baked in at compile time.
pub fn oauth_client_id() -> &'static str {
    include_str!("../.secrets/oauth_client_id").trim()
}

/// OAuth Desktop client "secret", baked in at compile time. Not truly secret
/// under PKCE per Google's Desktop OAuth guidance, but per-installer.
pub fn oauth_client_secret() -> &'static str {
    include_str!("../.secrets/oauth_client_secret").trim()
}

/// Scopes requested at consent. `gmail.modify` subsumes `gmail.readonly` but
/// both are listed for clarity on the consent screen.
pub const SCOPES: &[&str] = &[
    "https://www.googleapis.com/auth/gmail.readonly",
    "https://www.googleapis.com/auth/gmail.modify",
    "https://www.googleapis.com/auth/gmail.settings.basic",
];

/// Keyring service prefix; per-account slot is `<KEYRING_SERVICE>:<email>:refresh-token`.
pub const KEYRING_SERVICE: &str = "mcp-gmail-curator";

/// Per-user config dir relative to `dirs::config_dir()` (e.g. `~/.config`).
pub const CONFIG_DIR: &str = "mcp-gmail-curator";

/// Filename inside the config dir.
pub const ACCOUNT_FILE: &str = "account.toml";
