//! Build-time configuration baked into the binary.

/// Google OAuth Desktop client ID. Public; safe to embed in binary per Google's
/// guidance on Desktop OAuth flows under PKCE.
pub const OAUTH_CLIENT_ID: &str =
    "REDACTED-CLIENT-ID.apps.googleusercontent.com";

/// OAuth Desktop client "secret". Not actually secret under PKCE; embedded for
/// convenience following Google's own documentation pattern.
pub const OAUTH_CLIENT_SECRET: &str = "REDACTED-CLIENT-SECRET";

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
