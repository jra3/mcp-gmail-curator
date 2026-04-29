# mcp-gmail-curator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust MCP server (`mcp-gmail-curator`) that gives Claude curation-level access to a single Gmail mailbox: read, label management, batch thread modification, and filter management. No send/compose. Single binary with `serve` / `configure` / `reauth` / `status` subcommands.

**Architecture:** rmcp-based MCP server speaking JSON-RPC over stdio. OAuth Desktop flow with PKCE; refresh tokens stored in OS keyring. Hand-rolled `reqwest` client against the Gmail REST API (~10 endpoints). 9 tools registered. Per-user install via `cargo install`; OAuth consent screen stays in Google's "Testing" status (7-day refresh-token expiry handled by a `reauth` subcommand).

**Tech Stack:** Rust 2021 edition, `rmcp` (MCP SDK), `tokio` + `reqwest` (HTTP), `oauth2` + `keyring` (auth & secrets), `clap` (CLI), `serde` (wire formats), `thiserror` (error enums), `tracing` (logging).

**Spec:** `docs/superpowers/specs/2026-04-29-mcp-gmail-curator-design.md`

---

## Repository conventions

- **Branch:** main (work directly on main for v1; use feature branches if collaborators arrive later)
- **Commit style:** Conventional commits (`feat:`, `fix:`, `test:`, `chore:`, `docs:`, `refactor:`)
- **Format:** `cargo fmt` on every commit (CI enforces)
- **Lint:** `cargo clippy -- -D warnings` (CI enforces)
- **Test command:** `cargo test` runs unit + protocol tests. `cargo test -- --ignored` runs integration tests against a real test mailbox (requires `GMAIL_TEST_REFRESH_TOKEN` env var)

---

## File map

```
mcp-gmail-curator/
├── Cargo.toml
├── .gitignore
├── .github/workflows/ci.yml
├── README.md                          (Task 22)
├── docs/superpowers/
│   ├── specs/2026-04-29-mcp-gmail-curator-design.md  (already exists)
│   └── plans/2026-04-29-mcp-gmail-curator.md         (this file)
├── src/
│   ├── main.rs                        # clap dispatch                 (Task 1, expanded Tasks 19-21)
│   ├── lib.rs                         # re-exports for tests          (Task 1)
│   ├── config.rs                      # baked-in OAuth client + scopes (Task 2)
│   ├── oauth/
│   │   ├── mod.rs                     (Task 3)
│   │   ├── tokens.rs                  # TokenStore trait + impls      (Task 3)
│   │   └── flow.rs                    # PKCE + loopback + exchange    (Tasks 4-6)
│   ├── gmail/
│   │   ├── mod.rs                     (Task 7)
│   │   ├── client.rs                  # auth-aware reqwest wrapper    (Task 7)
│   │   ├── errors.rs                  # typed errors                   (Task 8)
│   │   └── types.rs                   # Thread/Label/Filter shapes    (Task 9)
│   └── mcp/
│       ├── mod.rs                     (Task 10)
│       ├── server.rs                  # rmcp Server + tool registry    (Task 10)
│       └── tools/                     # one module per tool
│           ├── mod.rs                 (Task 11)
│           ├── whoami.rs              (Task 11)
│           ├── list_labels.rs         (Task 12)
│           ├── search_threads.rs      (Task 13)
│           ├── get_thread.rs          (Task 14)
│           ├── list_filters.rs        (Task 15)
│           ├── create_label.rs        (Task 16)
│           ├── batch_modify_threads.rs(Task 17)
│           ├── create_filter.rs       (Task 18)
│           └── delete_filter.rs       (Task 18)
└── tests/
    ├── protocol.rs                    # spawns binary, MCP wire tests  (Task 10)
    └── integration_gmail.rs           # #[ignore]'d real-API tests     (Task 23)
```

---

## Task 1: Project skeleton

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `src/main.rs`, `src/lib.rs`, `.github/workflows/ci.yml`

- [ ] **Step 1: Create `.gitignore`**

```
/target
/Cargo.lock.bak
.env
.DS_Store
*.swp
```

- [ ] **Step 2: Create `Cargo.toml`**

```toml
[package]
name = "mcp-gmail-curator"
version = "0.1.0"
edition = "2021"
description = "MCP server for curating Gmail (labels, threads, filters)"
license = "MIT OR Apache-2.0"
repository = "https://github.com/theactualjohnallen/mcp-gmail-curator"

[[bin]]
name = "mcp-gmail-curator"
path = "src/main.rs"

[lib]
path = "src/lib.rs"

[dependencies]
anyhow = "1"
clap = { version = "4", features = ["derive"] }
keyring = "3"
oauth2 = "5"
reqwest = { version = "0.12", features = ["json", "rustls-tls"], default-features = false }
rmcp = "0.1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
tokio = { version = "1", features = ["full"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
url = "2"

[dev-dependencies]
tempfile = "3"
tokio-test = "0.4"
```

- [ ] **Step 3: Create `src/main.rs`**

```rust
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "mcp-gmail-curator", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the MCP server over stdio (default)
    Serve,
    /// Initial OAuth flow; writes refresh token to OS keyring
    Configure,
    /// Force fresh OAuth grant (replaces existing refresh token)
    Reauth,
    /// Print authenticated email, scopes, and token status
    Status,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => {
            anyhow::bail!("serve not yet implemented");
        }
        Command::Configure => {
            anyhow::bail!("configure not yet implemented");
        }
        Command::Reauth => {
            anyhow::bail!("reauth not yet implemented");
        }
        Command::Status => {
            anyhow::bail!("status not yet implemented");
        }
    }
}
```

- [ ] **Step 4: Create `src/lib.rs`**

```rust
// Re-exports so integration tests under tests/ can use the same modules main.rs uses.
pub mod config;
pub mod gmail;
pub mod mcp;
pub mod oauth;
```

(The `pub mod` lines reference modules created in later tasks. To make this task compile, also create empty stub modules.)

- [ ] **Step 5: Create empty stub modules**

```bash
mkdir -p src/oauth src/gmail src/mcp/tools
touch src/config.rs
touch src/oauth/mod.rs src/gmail/mod.rs src/mcp/mod.rs src/mcp/tools/mod.rs
```

Each stub starts empty. Subsequent tasks fill them in.

- [ ] **Step 6: Create `.github/workflows/ci.yml`**

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:
  workflow_dispatch:

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
      - run: cargo fmt --all -- --check
      - run: cargo clippy --all-targets -- -D warnings
      - run: cargo test --all-targets

  integration:
    if: github.event_name == 'workflow_dispatch'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
      - run: cargo test -- --ignored
        env:
          GMAIL_TEST_REFRESH_TOKEN: ${{ secrets.GMAIL_TEST_REFRESH_TOKEN }}
          GMAIL_TEST_CLIENT_ID: ${{ secrets.GMAIL_TEST_CLIENT_ID }}
          GMAIL_TEST_CLIENT_SECRET: ${{ secrets.GMAIL_TEST_CLIENT_SECRET }}
```

- [ ] **Step 7: Verify it builds**

```bash
cargo build
```

Expected: clean compile with warnings about unused fields acceptable. No errors.

- [ ] **Step 8: Verify CLI parses**

```bash
cargo run -- --help
cargo run -- configure
```

Expected: help text shows all 4 subcommands; `configure` exits with `Error: configure not yet implemented`.

- [ ] **Step 9: Commit**

```bash
git add -A
git commit -m "chore: project skeleton with clap subcommand stubs"
```

---

## Task 2: Bake-in OAuth client config

**Files:**
- Modify: `src/config.rs`

The OAuth client_id and client_secret for a Desktop application are not actually secret under PKCE — Google's docs explicitly note Desktop clients ship the secret in the binary. We treat them as build-time constants.

**Pre-task action (out of band):** create a Google Cloud project, enable the Gmail API, configure the OAuth consent screen as External / Testing, add yourself as a test user, create OAuth Desktop credentials. Record the `client_id` and `client_secret`. For now, place them in an `.env`-style local file referenced by `build.rs` OR commit them directly. **Decision: commit directly.** (Public Desktop client credentials in source are explicitly the supported pattern.)

- [ ] **Step 1: Write the config module**

```rust
//! Build-time configuration baked into the binary.

/// Google OAuth Desktop client ID. Public; safe to embed in binary per Google's
/// guidance on Desktop OAuth flows under PKCE.
pub const OAUTH_CLIENT_ID: &str =
    "REPLACE_WITH_REAL_CLIENT_ID.apps.googleusercontent.com";

/// OAuth Desktop client "secret". Not actually secret under PKCE; embedded for
/// convenience following Google's own documentation pattern.
pub const OAUTH_CLIENT_SECRET: &str = "REPLACE_WITH_REAL_CLIENT_SECRET";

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
```

- [ ] **Step 2: Add `dirs` dependency**

Add to `Cargo.toml`:

```toml
dirs = "5"
```

- [ ] **Step 3: Verify it compiles**

```bash
cargo build
```

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml src/config.rs
git commit -m "feat(config): bake in OAuth client config and scope list

OAuth client_id/secret for Desktop apps are public per Google's
Desktop-flow guidance under PKCE. Replace placeholder values with
real GCP project credentials before first run."
```

---

## Task 3: Token storage (TokenStore trait + impls)

**Files:**
- Create: `src/oauth/tokens.rs`
- Modify: `src/oauth/mod.rs`

Define a small trait for refresh-token storage so the rest of the code is keyring-agnostic and we can use an in-memory fake in tests.

- [ ] **Step 1: Write the failing test**

Append to `src/oauth/tokens.rs`:

```rust
use std::collections::HashMap;
use std::sync::Mutex;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TokenStoreError {
    #[error("no token stored for {email}")]
    NotFound { email: String },
    #[error("backend error: {0}")]
    Backend(String),
}

pub trait TokenStore: Send + Sync {
    fn put_refresh_token(&self, email: &str, token: &str) -> Result<(), TokenStoreError>;
    fn get_refresh_token(&self, email: &str) -> Result<String, TokenStoreError>;
    fn delete_refresh_token(&self, email: &str) -> Result<(), TokenStoreError>;
}

/// In-memory store for tests. Not exposed in production.
pub struct MemoryTokenStore {
    inner: Mutex<HashMap<String, String>>,
}

impl Default for MemoryTokenStore {
    fn default() -> Self {
        Self { inner: Mutex::new(HashMap::new()) }
    }
}

impl TokenStore for MemoryTokenStore {
    fn put_refresh_token(&self, email: &str, token: &str) -> Result<(), TokenStoreError> {
        self.inner.lock().unwrap().insert(email.to_string(), token.to_string());
        Ok(())
    }

    fn get_refresh_token(&self, email: &str) -> Result<String, TokenStoreError> {
        self.inner
            .lock()
            .unwrap()
            .get(email)
            .cloned()
            .ok_or_else(|| TokenStoreError::NotFound { email: email.to_string() })
    }

    fn delete_refresh_token(&self, email: &str) -> Result<(), TokenStoreError> {
        self.inner.lock().unwrap().remove(email);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trip() {
        let s = MemoryTokenStore::default();
        s.put_refresh_token("a@b.com", "tok").unwrap();
        assert_eq!(s.get_refresh_token("a@b.com").unwrap(), "tok");
        s.delete_refresh_token("a@b.com").unwrap();
        assert!(matches!(
            s.get_refresh_token("a@b.com").unwrap_err(),
            TokenStoreError::NotFound { .. }
        ));
    }

    #[test]
    fn memory_store_overwrite() {
        let s = MemoryTokenStore::default();
        s.put_refresh_token("a@b.com", "tok1").unwrap();
        s.put_refresh_token("a@b.com", "tok2").unwrap();
        assert_eq!(s.get_refresh_token("a@b.com").unwrap(), "tok2");
    }
}
```

Modify `src/oauth/mod.rs`:

```rust
pub mod tokens;
```

- [ ] **Step 2: Run tests — they should pass**

```bash
cargo test --lib oauth::tokens
```

Expected: 2 passed.

- [ ] **Step 3: Add the keyring-backed implementation**

Append to `src/oauth/tokens.rs`:

```rust
use crate::config::KEYRING_SERVICE;

/// Keyring-backed store. Production default.
pub struct KeyringTokenStore;

impl TokenStore for KeyringTokenStore {
    fn put_refresh_token(&self, email: &str, token: &str) -> Result<(), TokenStoreError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &keyring_user(email))
            .map_err(|e| TokenStoreError::Backend(e.to_string()))?;
        entry.set_password(token).map_err(|e| TokenStoreError::Backend(e.to_string()))
    }

    fn get_refresh_token(&self, email: &str) -> Result<String, TokenStoreError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &keyring_user(email))
            .map_err(|e| TokenStoreError::Backend(e.to_string()))?;
        match entry.get_password() {
            Ok(s) => Ok(s),
            Err(keyring::Error::NoEntry) => {
                Err(TokenStoreError::NotFound { email: email.to_string() })
            }
            Err(e) => Err(TokenStoreError::Backend(e.to_string())),
        }
    }

    fn delete_refresh_token(&self, email: &str) -> Result<(), TokenStoreError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &keyring_user(email))
            .map_err(|e| TokenStoreError::Backend(e.to_string()))?;
        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(TokenStoreError::Backend(e.to_string())),
        }
    }
}

fn keyring_user(email: &str) -> String {
    format!("{email}:refresh-token")
}
```

- [ ] **Step 4: Verify it compiles**

```bash
cargo build
cargo test --lib oauth::tokens
```

Expected: still 2 passed; no new tests for KeyringTokenStore (it touches the host keyring, exercised manually + via integration tests later).

- [ ] **Step 5: Commit**

```bash
git add src/oauth/
git commit -m "feat(oauth): TokenStore trait with memory and keyring impls

Keyring impl uses 'mcp-gmail-curator' service and per-email user slots.
Memory impl is for unit tests only."
```

---

## Task 4: PKCE generation + authorize URL builder

**Files:**
- Create: `src/oauth/flow.rs`
- Modify: `src/oauth/mod.rs`

The OAuth flow has three pure functions and one effectful one. Build the pure parts first.

- [ ] **Step 1: Modify `src/oauth/mod.rs`**

```rust
pub mod flow;
pub mod tokens;
```

- [ ] **Step 2: Write the failing test**

Create `src/oauth/flow.rs`:

```rust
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
```

- [ ] **Step 3: Add the dependencies**

Add to `Cargo.toml` `[dependencies]`:

```toml
base64 = "0.22"
rand = "0.8"
sha2 = "0.10"
serde_urlencoded = "0.7"
```

- [ ] **Step 4: Run tests**

```bash
cargo test --lib oauth::flow
```

Expected: 3 passed.

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml src/oauth/
git commit -m "feat(oauth): PKCE generation and authorize URL builder

Pure functions for the OAuth flow's deterministic parts:
- generate_pkce produces a verifier+S256 challenge
- build_authorize_url assembles Google's consent URL"
```

---

## Task 5: Loopback redirect listener

**Files:**
- Modify: `src/oauth/flow.rs`

The redirect listener is the only stateful part of the flow. Split out an HTTP-request-line parser (pure) and tested separately, then wire to a tokio TCP listener.

- [ ] **Step 1: Write failing tests for the parser**

Append to `src/oauth/flow.rs`:

```rust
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

#[cfg(test)]
mod listener_tests {
    use super::*;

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
}
```

- [ ] **Step 2: Run tests**

```bash
cargo test --lib oauth::flow::listener_tests
```

Expected: 3 passed.

- [ ] **Step 3: Add the listener**

Append to `src/oauth/flow.rs`:

```rust
use std::net::SocketAddr;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader, AsyncBufReadExt};
use tokio::net::TcpListener;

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
    StateMismatch { expected: String, got: Option<String> },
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
    let mut reader = BufReader::new(read_half);
    let mut request_line = String::new();
    reader.read_line(&mut request_line).await.map_err(ListenerError::Io)?;
    let params = parse_callback_request_line(request_line.trim_end())
        .map_err(ListenerError::BadRequest)?;

    let body = b"<html><body><h1>Authentication complete.</h1><p>You can close this window.</p></body></html>";
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    write_half.write_all(response.as_bytes()).await.map_err(ListenerError::Io)?;
    write_half.write_all(body).await.map_err(ListenerError::Io)?;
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
    params.code.ok_or_else(|| ListenerError::BadRequest("missing code".into()))
}
```

- [ ] **Step 4: Add an integration-style test for the listener**

Append to `src/oauth/flow.rs`'s `listener_tests` module:

```rust
    #[tokio::test]
    async fn listener_round_trip() {
        let (listener, redirect_uri) = bind_loopback().await.unwrap();
        let url = redirect_uri.clone();
        // Simulate Google's redirect by hitting the listener with a GET.
        let server = tokio::spawn(async move {
            wait_for_callback(listener, "the-state").await
        });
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
        let server = tokio::spawn(async move {
            wait_for_callback(listener, "expected-state").await
        });
        let _ = reqwest::get(format!("{url}/?code=c&state=wrong-state")).await.unwrap();
        let err = server.await.unwrap().unwrap_err();
        assert!(matches!(err, ListenerError::StateMismatch { .. }));
    }
```

- [ ] **Step 5: Run tests**

```bash
cargo test --lib oauth::flow
```

Expected: 5 passed (3 unit + 2 async listener tests).

- [ ] **Step 6: Commit**

```bash
git add src/oauth/flow.rs
git commit -m "feat(oauth): loopback redirect listener with state verification

Tokio-based one-shot HTTP listener that accepts Google's redirect,
parses code/state, returns a friendly close-window page, and validates
the state nonce."
```

---

## Task 6: Code-to-token exchange + refresh

**Files:**
- Modify: `src/oauth/flow.rs`

- [ ] **Step 1: Add request/response types**

Append to `src/oauth/flow.rs`:

```rust
use serde::Deserialize;
use std::time::{Duration, Instant};

#[derive(Debug, Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
    scope: String,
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
    #[error("missing refresh_token in response (did you forget access_type=offline + prompt=consent?)")]
    MissingRefreshToken,
    #[error("token revoked (invalid_grant)")]
    Revoked,
}
```

- [ ] **Step 2: Implement exchange and refresh**

```rust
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
        return Err(ExchangeError::HttpStatus { status: status.as_u16(), body });
    }
    let parsed: GoogleTokenResponse =
        serde_json::from_str(&body).map_err(|e| ExchangeError::HttpStatus {
            status: 200,
            body: format!("malformed JSON: {e}"),
        })?;
    let refresh_token = parsed.refresh_token.ok_or(ExchangeError::MissingRefreshToken)?;
    let expires_at = Instant::now() + Duration::from_secs(parsed.expires_in.saturating_sub(60));
    Ok(AuthorizedTokens {
        access_token: parsed.access_token,
        refresh_token,
        scopes: parsed.scope.split_whitespace().map(str::to_string).collect(),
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
        return Err(ExchangeError::HttpStatus { status: status.as_u16(), body });
    }
    let parsed: GoogleTokenResponse =
        serde_json::from_str(&body).map_err(|e| ExchangeError::HttpStatus {
            status: 200,
            body: format!("malformed JSON: {e}"),
        })?;
    let expires_at = Instant::now() + Duration::from_secs(parsed.expires_in.saturating_sub(60));
    Ok(RefreshedToken { access_token: parsed.access_token, expires_at })
}
```

- [ ] **Step 3: Add tests using a stub HTTP server**

Append to `listener_tests`:

```rust
    use std::net::SocketAddr;

    /// Serve a single canned response, then shut down. Returns the URL the test
    /// should hit. (We can't easily monkey-patch `TOKEN_ENDPOINT`, so this test
    /// covers the parser by calling exchange_code via a wrapper. Instead, we
    /// unit-test the JSON parsing of GoogleTokenResponse directly here.)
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
```

- [ ] **Step 4: Run tests**

```bash
cargo test --lib oauth::flow
```

Expected: 7 passed.

- [ ] **Step 5: Commit**

```bash
git add src/oauth/flow.rs
git commit -m "feat(oauth): code-to-token exchange and refresh

Maps Google's OAuth token endpoint to typed AuthorizedTokens /
RefreshedToken structs. Detects 'invalid_grant' as ExchangeError::Revoked
to surface Testing-mode 7-day expiry as a typed error."
```

---

## Task 7: Gmail HTTP client with auth refresh

**Files:**
- Create: `src/gmail/client.rs`
- Modify: `src/gmail/mod.rs`

- [ ] **Step 1: Modify `src/gmail/mod.rs`**

```rust
pub mod client;
pub mod errors;
pub mod types;
```

(`errors.rs` and `types.rs` filled in by Tasks 8-9.)

- [ ] **Step 2: Stub the dependencies referenced**

Create empty files:

```bash
touch src/gmail/errors.rs src/gmail/types.rs
```

Each starts as a placeholder (filled in next tasks).

- [ ] **Step 3: Write the client**

Create `src/gmail/client.rs`:

```rust
use std::sync::Arc;
use std::time::Instant;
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
            .build()
            .expect("reqwest client");
        Self { http, email, token_store, cache: Mutex::new(None) }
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
            .map_err(|e| ExchangeError::HttpStatus { status: 0, body: e.to_string() })?;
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
        let token = self.access_token().await.map_err(super::errors::GmailError::from_exchange)?;
        let url = format!("https://gmail.googleapis.com/gmail/v1/users/me/{path}");
        let mut req = self.http.request(method, &url).bearer_auth(&token);
        if !query.is_empty() {
            req = req.query(query);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.map_err(super::errors::GmailError::from_reqwest)?;
        let status = resp.status();
        let body_text = resp.text().await.map_err(super::errors::GmailError::from_reqwest)?;
        if !status.is_success() {
            return Err(super::errors::GmailError::from_status(status, &body_text));
        }
        serde_json::from_str::<T>(&body_text)
            .map_err(|e| super::errors::GmailError::Internal(format!("response parse: {e}; body: {body_text}")))
    }
}
```

- [ ] **Step 4: This won't compile yet** — `GmailError` is referenced but not defined. We'll define it in Task 8. For now, leave `errors.rs` empty and skip the build step. Just commit the client wiring as-is.

- [ ] **Step 5: Commit (work-in-progress)**

```bash
git add src/gmail/
git commit -m "feat(gmail): auth-aware HTTP client (WIP — depends on Task 8)

Holds a TokenStore and email, refreshes access tokens lazily, issues
typed API calls. Will compile after errors.rs is filled in."
```

---

## Task 8: Typed Gmail errors

**Files:**
- Modify: `src/gmail/errors.rs`

- [ ] **Step 1: Write the failing test (in errors.rs itself)**

Replace `src/gmail/errors.rs` with:

```rust
use thiserror::Error;

use crate::oauth::flow::ExchangeError;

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
            429 => GmailError::RateLimited { retry_after_secs: None },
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
```

- [ ] **Step 2: Run tests**

```bash
cargo test --lib gmail::errors
```

Expected: 4 passed. Project should now compile fully.

```bash
cargo build
```

- [ ] **Step 3: Commit**

```bash
git add src/gmail/errors.rs
git commit -m "feat(gmail): typed errors with stable MCP error codes

GmailError variants map to ErrorCode strings (TOKEN_REVOKED,
RATE_LIMITED, NOT_FOUND, INVALID_ARGUMENT, PERMISSION_DENIED, INTERNAL)
that MCP clients can branch on."
```

---

## Task 9: Gmail wire types

**Files:**
- Modify: `src/gmail/types.rs`

- [ ] **Step 1: Write the types**

Replace `src/gmail/types.rs` with:

```rust
//! JSON shapes for the Gmail REST API endpoints we use.
//!
//! These mirror Google's documented response shapes but only include the fields
//! we actually consume. Keep tight to avoid bit-rot from upstream changes.

use serde::{Deserialize, Serialize};

// --- Threads ---

#[derive(Debug, Deserialize)]
pub struct ThreadList {
    pub threads: Option<Vec<ThreadStub>>,
    #[serde(rename = "nextPageToken")]
    pub next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ThreadStub {
    pub id: String,
    pub snippet: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ThreadFull {
    pub id: String,
    pub messages: Vec<MessageFull>,
}

#[derive(Debug, Deserialize)]
pub struct MessageFull {
    pub id: String,
    #[serde(rename = "threadId")]
    pub thread_id: String,
    #[serde(rename = "labelIds")]
    pub label_ids: Option<Vec<String>>,
    pub payload: Option<MessagePayload>,
    pub snippet: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MessagePayload {
    pub headers: Option<Vec<MessageHeader>>,
    #[serde(rename = "mimeType")]
    pub mime_type: Option<String>,
    pub body: Option<MessageBody>,
    pub parts: Option<Vec<MessagePayload>>,
}

#[derive(Debug, Deserialize)]
pub struct MessageHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Deserialize)]
pub struct MessageBody {
    pub data: Option<String>,         // base64url
    pub size: Option<u64>,
    #[serde(rename = "attachmentId")]
    pub attachment_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BatchModifyRequest {
    pub ids: Vec<String>,
    #[serde(rename = "addLabelIds", skip_serializing_if = "Option::is_none")]
    pub add_label_ids: Option<Vec<String>>,
    #[serde(rename = "removeLabelIds", skip_serializing_if = "Option::is_none")]
    pub remove_label_ids: Option<Vec<String>>,
}

// --- Labels ---

#[derive(Debug, Deserialize)]
pub struct LabelList {
    pub labels: Option<Vec<Label>>,
}

#[derive(Debug, Deserialize)]
pub struct Label {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub type_: Option<String>,
    #[serde(rename = "messagesUnread")]
    pub messages_unread: Option<u64>,
    #[serde(rename = "messagesTotal")]
    pub messages_total: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct CreateLabelRequest {
    pub name: String,
    #[serde(rename = "labelListVisibility", skip_serializing_if = "Option::is_none")]
    pub label_list_visibility: Option<String>,
    #[serde(rename = "messageListVisibility", skip_serializing_if = "Option::is_none")]
    pub message_list_visibility: Option<String>,
}

// --- Filters ---

#[derive(Debug, Deserialize)]
pub struct FilterList {
    pub filter: Option<Vec<Filter>>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Filter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub criteria: FilterCriteria,
    pub action: FilterAction,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct FilterCriteria {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(rename = "negatedQuery", skip_serializing_if = "Option::is_none")]
    pub negated_query: Option<String>,
    #[serde(rename = "hasAttachment", skip_serializing_if = "Option::is_none")]
    pub has_attachment: Option<bool>,
    #[serde(rename = "size", skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(rename = "sizeComparison", skip_serializing_if = "Option::is_none")]
    pub size_comparison: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct FilterAction {
    #[serde(rename = "addLabelIds", skip_serializing_if = "Option::is_none")]
    pub add_label_ids: Option<Vec<String>>,
    #[serde(rename = "removeLabelIds", skip_serializing_if = "Option::is_none")]
    pub remove_label_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forward: Option<String>,
}

// --- Profile (used for whoami / configure) ---

#[derive(Debug, Deserialize)]
pub struct UserProfile {
    #[serde(rename = "emailAddress")]
    pub email_address: String,
}
```

- [ ] **Step 2: Add a serde round-trip test**

Append to `src/gmail/types.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_round_trip() {
        let f = Filter {
            id: None,
            criteria: FilterCriteria {
                query: Some("from:foo@bar.com".into()),
                ..Default::default()
            },
            action: FilterAction {
                add_label_ids: Some(vec!["Label_X".into()]),
                remove_label_ids: Some(vec!["INBOX".into()]),
                ..Default::default()
            },
        };
        let json = serde_json::to_string(&f).unwrap();
        assert!(json.contains("\"addLabelIds\":[\"Label_X\"]"));
        assert!(!json.contains("\"id\":")); // omitted when None
        let back: Filter = serde_json::from_str(&json).unwrap();
        assert_eq!(back.action.add_label_ids.as_deref(), Some(&["Label_X".to_string()][..]));
    }

    #[test]
    fn label_parses_with_optional_fields() {
        let s = r#"{"id":"L1","name":"foo","type":"user"}"#;
        let l: Label = serde_json::from_str(s).unwrap();
        assert_eq!(l.name, "foo");
        assert!(l.messages_total.is_none());
    }
}
```

- [ ] **Step 3: Run tests**

```bash
cargo test --lib gmail::types
```

Expected: 2 passed.

- [ ] **Step 4: Commit**

```bash
git add src/gmail/types.rs
git commit -m "feat(gmail): wire types for threads, labels, filters, profile"
```

---

## Task 10: MCP server skeleton + protocol smoke test

**Files:**
- Create: `src/mcp/server.rs`, `tests/protocol.rs`
- Modify: `src/mcp/mod.rs`, `src/main.rs`

- [ ] **Step 1: Modify `src/mcp/mod.rs`**

```rust
pub mod server;
pub mod tools;
```

- [ ] **Step 2: Modify `src/mcp/tools/mod.rs`**

```rust
// Tool modules registered as they land in subsequent tasks.
```

- [ ] **Step 3: Write the server module**

Create `src/mcp/server.rs`:

```rust
use std::sync::Arc;

use rmcp::{
    model::{ServerCapabilities, ServerInfo},
    service::ServiceExt,
    transport::stdio,
    ServerHandler,
};

use crate::gmail::client::GmailClient;

#[derive(Clone)]
pub struct GmailMcp {
    pub client: Arc<GmailClient>,
}

impl ServerHandler for GmailMcp {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "Curate a Gmail mailbox: search, read, label, modify threads, manage filters."
                    .to_string(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}

/// Run the MCP server over stdio until the client disconnects.
pub async fn run_serve(client: Arc<GmailClient>) -> anyhow::Result<()> {
    let mcp = GmailMcp { client };
    let service = mcp.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
```

> Note: `rmcp` 0.1 may use slightly different type names. If `ServerCapabilities::builder().enable_tools()` doesn't exist, check the crate's `examples/` for the current shape and adapt — the structure (impl `ServerHandler`, return capabilities, register tools) stays the same.

- [ ] **Step 4: Wire `serve` in `main.rs`**

Replace the `Command::Serve` arm in `src/main.rs`:

```rust
Command::Serve => {
    let token_store: std::sync::Arc<dyn mcp_gmail_curator::oauth::tokens::TokenStore> =
        std::sync::Arc::new(mcp_gmail_curator::oauth::tokens::KeyringTokenStore);
    let email = mcp_gmail_curator::cli::load_email_from_config()?;
    let client = std::sync::Arc::new(mcp_gmail_curator::gmail::client::GmailClient::new(
        email, token_store,
    ));
    mcp_gmail_curator::mcp::server::run_serve(client).await
}
```

This forces us to add a tiny `cli` module for config helpers.

- [ ] **Step 5: Add `src/cli.rs` for config-file helpers**

Create `src/cli.rs`:

```rust
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::config::{ACCOUNT_FILE, CONFIG_DIR};

#[derive(Debug, Serialize, Deserialize)]
pub struct AccountConfig {
    pub email: String,
    pub granted_at: String, // RFC3339
}

pub fn config_dir() -> Result<PathBuf> {
    let base = dirs::config_dir().context("could not determine config dir")?;
    Ok(base.join(CONFIG_DIR))
}

pub fn account_path() -> Result<PathBuf> {
    Ok(config_dir()?.join(ACCOUNT_FILE))
}

pub fn save_account(cfg: &AccountConfig) -> Result<()> {
    let dir = config_dir()?;
    std::fs::create_dir_all(&dir)?;
    let path = account_path()?;
    let toml = toml::to_string_pretty(cfg)?;
    std::fs::write(path, toml)?;
    Ok(())
}

pub fn load_account() -> Result<AccountConfig> {
    let path = account_path()?;
    let raw = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?;
    let cfg: AccountConfig = toml::from_str(&raw)?;
    Ok(cfg)
}

pub fn load_email_from_config() -> Result<String> {
    Ok(load_account()?.email)
}
```

Add `pub mod cli;` to `src/lib.rs`.

Add to `Cargo.toml`:

```toml
toml = "0.8"
```

- [ ] **Step 6: Add `rmcp` to Cargo.toml with the right features**

Update the `rmcp` line in `Cargo.toml`:

```toml
rmcp = { version = "0.1", features = ["server", "transport-io"] }
```

(Adjust features to match the actual `rmcp` crate's feature names. See its README.)

- [ ] **Step 7: Build it**

```bash
cargo build
```

Expected: clean compile.

- [ ] **Step 8: Write the protocol smoke test**

Create `tests/protocol.rs`:

```rust
//! Spawns the binary in `serve` mode, sends an MCP `initialize` JSON-RPC
//! request over stdio, and asserts a successful response with our server name.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

#[test]
fn initialize_handshake_succeeds() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-gmail-curator"))
        .arg("serve")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn binary");

    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);

    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","clientInfo":{"name":"test","version":"0"},"capabilities":{}}}"#;
    writeln!(stdin, "{init}").expect("write initialize");
    stdin.flush().ok();

    let mut line = String::new();
    // Read with a generous timeout via the OS — if this hangs in CI, tighten via timeout crate.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) > 0 {
            break;
        }
    }

    assert!(line.contains("\"result\""), "unexpected response: {line}");
    assert!(line.contains("mcp-gmail-curator") || line.contains("ServerInfo"), "no server identity in: {line}");

    child.kill().ok();
}
```

> Note: this test currently requires `cli::load_email_from_config()` to succeed, which means an account.toml must exist on the test runner. To make the test self-contained, add a `MCP_GMAIL_CURATOR_TEST_EMAIL` env var override in `cli::load_email_from_config` that bypasses the file when set, and set it in this test. Wire that override now:

Update `src/cli.rs`'s `load_email_from_config`:

```rust
pub fn load_email_from_config() -> Result<String> {
    if let Ok(e) = std::env::var("MCP_GMAIL_CURATOR_TEST_EMAIL") {
        return Ok(e);
    }
    Ok(load_account()?.email)
}
```

And in the test, set the env var before spawning:

```rust
    let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-gmail-curator"))
        .arg("serve")
        .env("MCP_GMAIL_CURATOR_TEST_EMAIL", "test@example.com")
        .stdin(Stdio::piped())
        // ...
```

- [ ] **Step 9: Run tests**

```bash
cargo test --test protocol
```

Expected: 1 passed.

- [ ] **Step 10: Commit**

```bash
git add -A
git commit -m "feat(mcp): server skeleton over stdio + initialize protocol test

Wires rmcp's ServerHandler with our GmailClient. No tools registered yet.
Protocol test spawns the binary and asserts the initialize handshake
returns a result. Test bypasses keyring via MCP_GMAIL_CURATOR_TEST_EMAIL."
```

---

## Task 11: First tool — `whoami`

**Files:**
- Create: `src/mcp/tools/whoami.rs`
- Modify: `src/mcp/tools/mod.rs`, `src/mcp/server.rs`

`whoami` is the simplest tool — it touches no Gmail API. Use it to nail down the tool registration pattern; subsequent tools follow the same pattern.

- [ ] **Step 1: Write the tool**

Create `src/mcp/tools/whoami.rs`:

```rust
use std::sync::Arc;

use rmcp::{model::CallToolResult, schemars, tool, Error as McpError};
use serde::Serialize;

use crate::gmail::client::GmailClient;

#[derive(Clone)]
pub struct WhoamiTool {
    pub client: Arc<GmailClient>,
}

#[derive(Debug, Serialize)]
pub struct WhoamiResponse {
    pub email: String,
    pub scopes: Vec<&'static str>,
    pub note: &'static str,
}

#[tool(tool_box)]
impl WhoamiTool {
    #[tool(description = "Return the authenticated email and granted scopes for this MCP server.")]
    async fn whoami(&self) -> Result<CallToolResult, McpError> {
        let resp = WhoamiResponse {
            email: self.client.email().to_string(),
            scopes: crate::config::SCOPES.to_vec(),
            note: "Refresh tokens for sensitive scopes expire 7 days after grant in OAuth Testing mode. Run `mcp-gmail-curator reauth` if calls start returning TOKEN_REVOKED.",
        };
        Ok(CallToolResult::success(vec![rmcp::model::Content::json(resp)?]))
    }
}
```

> Note: the exact macro names and types from `rmcp` may differ between minor versions. The conceptual shape — a struct holding shared state, an async method per tool, registered via attribute — is what matters. Adapt to whatever `rmcp 0.1.x` actually exposes.

- [ ] **Step 2: Register it in `src/mcp/tools/mod.rs`**

```rust
pub mod whoami;
```

- [ ] **Step 3: Wire it into the server**

Modify `src/mcp/server.rs` so the `GmailMcp` struct registers the tool:

```rust
use crate::mcp::tools::whoami::WhoamiTool;

#[derive(Clone)]
pub struct GmailMcp {
    pub client: Arc<GmailClient>,
    pub whoami: WhoamiTool,
}

impl GmailMcp {
    pub fn new(client: Arc<GmailClient>) -> Self {
        Self {
            whoami: WhoamiTool { client: client.clone() },
            client,
        }
    }
}
```

And update `run_serve`:

```rust
pub async fn run_serve(client: Arc<GmailClient>) -> anyhow::Result<()> {
    let mcp = GmailMcp::new(client);
    let service = mcp.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
```

The actual `tool_box` registration may require an attribute on `GmailMcp` itself (e.g., `#[tool_box]`) — follow the `rmcp` examples.

- [ ] **Step 4: Add a protocol test for the tool**

Append to `tests/protocol.rs`:

```rust
#[test]
fn lists_whoami_tool() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-gmail-curator"))
        .arg("serve")
        .env("MCP_GMAIL_CURATOR_TEST_EMAIL", "test@example.com")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);

    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","clientInfo":{"name":"test","version":"0"},"capabilities":{}}}"#;
    writeln!(stdin, "{init}").unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();

    let list = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
    writeln!(stdin, "{list}").unwrap();
    line.clear();
    reader.read_line(&mut line).unwrap();
    assert!(line.contains("\"whoami\""), "tool whoami not in response: {line}");

    child.kill().ok();
}
```

- [ ] **Step 5: Run tests**

```bash
cargo test --test protocol
```

Expected: 2 passed.

- [ ] **Step 6: Commit**

```bash
git add -A
git commit -m "feat(tools): whoami tool with rmcp registration pattern

Smallest tool — no Gmail API call. Returns email, scopes, and a hint
about the 7-day Testing-mode reauth cadence. Establishes the
struct-per-tool pattern subsequent tools follow."
```

---

## Task 12: Tool — `list_labels`

**Files:**
- Create: `src/mcp/tools/list_labels.rs`
- Modify: `src/mcp/tools/mod.rs`, `src/mcp/server.rs`

- [ ] **Step 1: Write the tool**

Create `src/mcp/tools/list_labels.rs`:

```rust
use std::sync::Arc;

use rmcp::{model::CallToolResult, tool, Error as McpError};
use serde::Serialize;

use crate::gmail::client::GmailClient;
use crate::gmail::types::LabelList;

#[derive(Clone)]
pub struct ListLabelsTool {
    pub client: Arc<GmailClient>,
}

#[derive(Debug, Serialize)]
pub struct LabelOut {
    pub id: String,
    pub name: String,
    pub r#type: Option<String>,
    pub messages_unread: Option<u64>,
    pub messages_total: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct ListLabelsResponse {
    pub labels: Vec<LabelOut>,
}

#[tool(tool_box)]
impl ListLabelsTool {
    #[tool(description = "List all labels (system + user-defined) in the mailbox.")]
    async fn list_labels(&self) -> Result<CallToolResult, McpError> {
        let raw: LabelList = self
            .client
            .request(reqwest::Method::GET, "labels", &[], None)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let resp = ListLabelsResponse {
            labels: raw
                .labels
                .unwrap_or_default()
                .into_iter()
                .map(|l| LabelOut {
                    id: l.id,
                    name: l.name,
                    r#type: l.type_,
                    messages_unread: l.messages_unread,
                    messages_total: l.messages_total,
                })
                .collect(),
        };
        Ok(CallToolResult::success(vec![rmcp::model::Content::json(resp)?]))
    }
}
```

- [ ] **Step 2: Register it**

Modify `src/mcp/tools/mod.rs`:

```rust
pub mod list_labels;
pub mod whoami;
```

Modify `src/mcp/server.rs`:

```rust
use crate::mcp::tools::{list_labels::ListLabelsTool, whoami::WhoamiTool};

#[derive(Clone)]
pub struct GmailMcp {
    pub client: Arc<GmailClient>,
    pub whoami: WhoamiTool,
    pub list_labels: ListLabelsTool,
}

impl GmailMcp {
    pub fn new(client: Arc<GmailClient>) -> Self {
        Self {
            whoami: WhoamiTool { client: client.clone() },
            list_labels: ListLabelsTool { client: client.clone() },
            client,
        }
    }
}
```

- [ ] **Step 3: Extend the protocol test for tool count**

Modify the `lists_whoami_tool` test (rename to `lists_all_tools`) to assert all currently-registered tools appear:

```rust
    assert!(line.contains("\"whoami\""), "missing whoami: {line}");
    assert!(line.contains("\"list_labels\""), "missing list_labels: {line}");
```

- [ ] **Step 4: Run tests**

```bash
cargo test --test protocol
```

Expected: 2 passed.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(tools): list_labels — wraps users.labels.list"
```

---

## Task 13: Tool — `search_threads`

**Files:**
- Create: `src/mcp/tools/search_threads.rs`
- Modify: `src/mcp/tools/mod.rs`, `src/mcp/server.rs`

- [ ] **Step 1: Write the tool**

Create `src/mcp/tools/search_threads.rs`:

```rust
use std::sync::Arc;

use rmcp::{model::CallToolResult, schemars::JsonSchema, tool, Error as McpError};
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;
use crate::gmail::types::ThreadList;

#[derive(Clone)]
pub struct SearchThreadsTool {
    pub client: Arc<GmailClient>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchThreadsArgs {
    /// Gmail search syntax (e.g. "in:inbox newer_than:1d").
    pub query: String,
    /// Max results per page (capped at 50).
    #[serde(default)]
    pub page_size: Option<u32>,
    /// Pagination token returned from a previous call.
    #[serde(default)]
    pub page_token: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ThreadOut {
    pub id: String,
    pub snippet: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SearchThreadsResponse {
    pub threads: Vec<ThreadOut>,
    pub next_page_token: Option<String>,
}

#[tool(tool_box)]
impl SearchThreadsTool {
    #[tool(description = "List threads matching a Gmail search query.")]
    async fn search_threads(
        &self,
        #[tool(aggr)] args: SearchThreadsArgs,
    ) -> Result<CallToolResult, McpError> {
        let page_size = args.page_size.unwrap_or(20).min(50).to_string();
        let mut q: Vec<(&str, &str)> = vec![("q", &args.query), ("maxResults", &page_size)];
        if let Some(pt) = args.page_token.as_deref() {
            q.push(("pageToken", pt));
        }
        let raw: ThreadList = self
            .client
            .request(reqwest::Method::GET, "threads", &q, None)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let resp = SearchThreadsResponse {
            threads: raw
                .threads
                .unwrap_or_default()
                .into_iter()
                .map(|t| ThreadOut { id: t.id, snippet: t.snippet })
                .collect(),
            next_page_token: raw.next_page_token,
        };
        Ok(CallToolResult::success(vec![rmcp::model::Content::json(resp)?]))
    }
}
```

- [ ] **Step 2: Register, update protocol test, run, commit**

Same pattern as Task 12. Add `pub mod search_threads;` to `tools/mod.rs`, add `pub search_threads: SearchThreadsTool` field, update `GmailMcp::new`, add `assert!(line.contains("\"search_threads\""))` to the protocol test.

```bash
cargo test
git add -A && git commit -m "feat(tools): search_threads — wraps users.threads.list with paging"
```

---

## Task 14: Tool — `get_thread`

**Files:**
- Create: `src/mcp/tools/get_thread.rs`
- Modify: `src/mcp/tools/mod.rs`, `src/mcp/server.rs`

- [ ] **Step 1: Write the tool**

Create `src/mcp/tools/get_thread.rs`:

```rust
use std::sync::Arc;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rmcp::{model::CallToolResult, schemars::JsonSchema, tool, Error as McpError};
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;
use crate::gmail::types::{MessageHeader, MessagePayload, ThreadFull};

#[derive(Clone)]
pub struct GetThreadTool {
    pub client: Arc<GmailClient>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetThreadArgs {
    pub thread_id: String,
    /// "minimal" omits message bodies. Default "full".
    #[serde(default)]
    pub format: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GetThreadResponse {
    pub id: String,
    pub messages: Vec<MessageOut>,
}

#[derive(Debug, Serialize)]
pub struct MessageOut {
    pub id: String,
    pub label_ids: Vec<String>,
    pub snippet: String,
    pub headers: Vec<HeaderOut>,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct HeaderOut {
    pub name: String,
    pub value: String,
}

#[tool(tool_box)]
impl GetThreadTool {
    #[tool(description = "Fetch the full content of a thread by ID.")]
    async fn get_thread(
        &self,
        #[tool(aggr)] args: GetThreadArgs,
    ) -> Result<CallToolResult, McpError> {
        let path = format!("threads/{}", args.thread_id);
        let format_param = args.format.as_deref().unwrap_or("full");
        let q: Vec<(&str, &str)> = vec![("format", format_param)];
        let raw: ThreadFull = self
            .client
            .request(reqwest::Method::GET, &path, &q, None)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let messages = raw
            .messages
            .into_iter()
            .map(|m| {
                let payload = m.payload;
                let (body_text, body_html) = extract_bodies(payload.as_ref());
                MessageOut {
                    id: m.id,
                    label_ids: m.label_ids.unwrap_or_default(),
                    snippet: m.snippet.unwrap_or_default(),
                    headers: payload
                        .as_ref()
                        .and_then(|p| p.headers.clone())
                        .unwrap_or_default()
                        .into_iter()
                        .map(|h: MessageHeader| HeaderOut { name: h.name, value: h.value })
                        .collect(),
                    body_text,
                    body_html,
                }
            })
            .collect();

        Ok(CallToolResult::success(vec![rmcp::model::Content::json(
            GetThreadResponse { id: raw.id, messages },
        )?]))
    }
}

/// Walk the MIME tree, collect text/plain and text/html bodies.
fn extract_bodies(payload: Option<&MessagePayload>) -> (Option<String>, Option<String>) {
    let mut text = None;
    let mut html = None;
    let Some(p) = payload else { return (text, html); };
    walk(p, &mut text, &mut html);
    (text, html)
}

fn walk(p: &MessagePayload, text: &mut Option<String>, html: &mut Option<String>) {
    let mime = p.mime_type.as_deref().unwrap_or("");
    if let Some(body) = &p.body {
        if let Some(data) = &body.data {
            if let Ok(decoded) = URL_SAFE_NO_PAD.decode(data) {
                let s = String::from_utf8_lossy(&decoded).to_string();
                if mime.starts_with("text/plain") && text.is_none() {
                    *text = Some(s);
                } else if mime.starts_with("text/html") && html.is_none() {
                    *html = Some(s);
                }
            }
        }
    }
    if let Some(parts) = &p.parts {
        for part in parts {
            walk(part, text, html);
        }
    }
}
```

- [ ] **Step 2: Register, update protocol test, commit**

Same pattern as Tasks 12-13.

```bash
cargo test
git add -A && git commit -m "feat(tools): get_thread — full thread fetch with body decoding

Walks the MIME tree, extracts text/plain and text/html bodies via
base64url decode. Returns headers, label IDs, snippet."
```

---

## Task 15: Tool — `list_filters`

**Files:**
- Create: `src/mcp/tools/list_filters.rs`
- Modify: `src/mcp/tools/mod.rs`, `src/mcp/server.rs`

- [ ] **Step 1: Write the tool**

Create `src/mcp/tools/list_filters.rs`:

```rust
use std::sync::Arc;

use rmcp::{model::CallToolResult, tool, Error as McpError};
use serde::Serialize;

use crate::gmail::client::GmailClient;
use crate::gmail::types::{Filter, FilterList};

#[derive(Clone)]
pub struct ListFiltersTool {
    pub client: Arc<GmailClient>,
}

#[derive(Debug, Serialize)]
pub struct ListFiltersResponse {
    pub filters: Vec<Filter>,
}

#[tool(tool_box)]
impl ListFiltersTool {
    #[tool(description = "List all Gmail filters configured for the mailbox.")]
    async fn list_filters(&self) -> Result<CallToolResult, McpError> {
        let raw: FilterList = self
            .client
            .request(reqwest::Method::GET, "settings/filters", &[], None)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![rmcp::model::Content::json(
            ListFiltersResponse { filters: raw.filter.unwrap_or_default() },
        )?]))
    }
}
```

- [ ] **Step 2: Register, test, commit**

```bash
cargo test
git add -A && git commit -m "feat(tools): list_filters — wraps users.settings.filters.list"
```

---

## Task 16: Tool — `create_label`

**Files:**
- Create: `src/mcp/tools/create_label.rs`
- Modify: `src/mcp/tools/mod.rs`, `src/mcp/server.rs`

- [ ] **Step 1: Write the tool**

Create `src/mcp/tools/create_label.rs`:

```rust
use std::sync::Arc;

use rmcp::{model::CallToolResult, schemars::JsonSchema, tool, Error as McpError};
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;
use crate::gmail::types::{CreateLabelRequest, Label};

#[derive(Clone)]
pub struct CreateLabelTool {
    pub client: Arc<GmailClient>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateLabelArgs {
    pub name: String,
    /// Gmail UI visibility — defaults to "labelShow".
    #[serde(default)]
    pub label_list_visibility: Option<String>,
    /// Gmail UI visibility — defaults to "show".
    #[serde(default)]
    pub message_list_visibility: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CreateLabelResponse {
    pub id: String,
    pub name: String,
}

#[tool(tool_box)]
impl CreateLabelTool {
    #[tool(description = "Create a new user label and return its ID.")]
    async fn create_label(
        &self,
        #[tool(aggr)] args: CreateLabelArgs,
    ) -> Result<CallToolResult, McpError> {
        let req = CreateLabelRequest {
            name: args.name,
            label_list_visibility: args.label_list_visibility,
            message_list_visibility: args.message_list_visibility,
        };
        let body = serde_json::to_value(&req).unwrap();
        let raw: Label = self
            .client
            .request(reqwest::Method::POST, "labels", &[], Some(body))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![rmcp::model::Content::json(
            CreateLabelResponse { id: raw.id, name: raw.name },
        )?]))
    }
}
```

- [ ] **Step 2: Register, test, commit**

```bash
cargo test
git add -A && git commit -m "feat(tools): create_label — wraps users.labels.create"
```

---

## Task 17: Tool — `batch_modify_threads`

**Files:**
- Create: `src/mcp/tools/batch_modify_threads.rs`
- Modify: `src/mcp/tools/mod.rs`, `src/mcp/server.rs`

This is the high-leverage one — it's what collapses 28-call sequences into 1.

- [ ] **Step 1: Write the tool**

Create `src/mcp/tools/batch_modify_threads.rs`:

```rust
use std::sync::Arc;

use rmcp::{model::CallToolResult, schemars::JsonSchema, tool, Error as McpError};
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;
use crate::gmail::types::BatchModifyRequest;

#[derive(Clone)]
pub struct BatchModifyThreadsTool {
    pub client: Arc<GmailClient>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BatchModifyArgs {
    /// Up to 1000 thread IDs.
    pub thread_ids: Vec<String>,
    #[serde(default)]
    pub add_label_ids: Option<Vec<String>>,
    #[serde(default)]
    pub remove_label_ids: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct BatchModifyResponse {
    pub modified: usize,
}

#[tool(tool_box)]
impl BatchModifyThreadsTool {
    #[tool(description = "Add and/or remove labels on up to 1000 threads in one API call.")]
    async fn batch_modify_threads(
        &self,
        #[tool(aggr)] args: BatchModifyArgs,
    ) -> Result<CallToolResult, McpError> {
        if args.thread_ids.is_empty() {
            return Err(McpError::invalid_params("thread_ids cannot be empty", None));
        }
        if args.thread_ids.len() > 1000 {
            return Err(McpError::invalid_params(
                "thread_ids cannot exceed 1000 (Gmail API limit)",
                None,
            ));
        }
        if args.add_label_ids.as_ref().map_or(true, |v| v.is_empty())
            && args.remove_label_ids.as_ref().map_or(true, |v| v.is_empty())
        {
            return Err(McpError::invalid_params(
                "at least one of add_label_ids / remove_label_ids must be non-empty",
                None,
            ));
        }
        let count = args.thread_ids.len();
        let req = BatchModifyRequest {
            ids: args.thread_ids,
            add_label_ids: args.add_label_ids.filter(|v| !v.is_empty()),
            remove_label_ids: args.remove_label_ids.filter(|v| !v.is_empty()),
        };
        let body = serde_json::to_value(&req).unwrap();
        // batchModify returns 204 No Content on success.
        let _: serde_json::Value = self
            .client
            .request(reqwest::Method::POST, "threads/batchModify", &[], Some(body))
            .await
            .or_else(|e| match e {
                crate::gmail::errors::GmailError::Internal(msg) if msg.contains("response parse") => {
                    Ok(serde_json::Value::Null)
                }
                other => Err(other),
            })
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![rmcp::model::Content::json(
            BatchModifyResponse { modified: count },
        )?]))
    }
}
```

> Note: Gmail's `threads.batchModify` returns HTTP 204 with empty body, which our generic `request<T>` deserializer can't handle. The `or_else` above papers over that — a cleaner approach would be a `request_no_body(...)` variant on `GmailClient`. Add that if it bothers you; for v1 the workaround is fine.

- [ ] **Step 2: Add `request_no_body` to `GmailClient` (optional cleanup)**

In `src/gmail/client.rs`, add:

```rust
    /// Like `request` but for endpoints that return 204 No Content.
    pub async fn request_no_body(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<serde_json::Value>,
    ) -> Result<(), super::errors::GmailError> {
        let token = self.access_token().await.map_err(super::errors::GmailError::from_exchange)?;
        let url = format!("https://gmail.googleapis.com/gmail/v1/users/me/{path}");
        let mut req = self.http.request(method, &url).bearer_auth(&token);
        if !query.is_empty() {
            req = req.query(query);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.map_err(super::errors::GmailError::from_reqwest)?;
        let status = resp.status();
        if !status.is_success() {
            let body_text = resp
                .text()
                .await
                .unwrap_or_default();
            return Err(super::errors::GmailError::from_status(status, &body_text));
        }
        Ok(())
    }
```

Then in the tool, replace the `or_else` workaround with a call to `request_no_body`.

- [ ] **Step 3: Register, test, commit**

```bash
cargo test
git add -A && git commit -m "feat(tools): batch_modify_threads — N-thread label changes in one call

Wraps users.threads.batchModify (HTTP 204). Caps at 1000 thread IDs.
Validates that at least one of add/remove is non-empty."
```

---

## Task 18: Tools — `create_filter` and `delete_filter`

**Files:**
- Create: `src/mcp/tools/create_filter.rs`, `src/mcp/tools/delete_filter.rs`
- Modify: `src/mcp/tools/mod.rs`, `src/mcp/server.rs`

- [ ] **Step 1: Write `create_filter`**

Create `src/mcp/tools/create_filter.rs`:

```rust
use std::sync::Arc;

use rmcp::{model::CallToolResult, schemars::JsonSchema, tool, Error as McpError};
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;
use crate::gmail::types::{Filter, FilterAction, FilterCriteria};

#[derive(Clone)]
pub struct CreateFilterTool {
    pub client: Arc<GmailClient>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateFilterArgs {
    pub criteria: FilterCriteriaArgs,
    pub action: FilterActionArgs,
}

#[derive(Debug, Deserialize, JsonSchema, Default)]
pub struct FilterCriteriaArgs {
    pub from: Option<String>,
    pub to: Option<String>,
    pub subject: Option<String>,
    pub query: Option<String>,
    pub negated_query: Option<String>,
    pub has_attachment: Option<bool>,
    pub size: Option<u64>,
    pub size_comparison: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema, Default)]
pub struct FilterActionArgs {
    pub add_label_ids: Option<Vec<String>>,
    pub remove_label_ids: Option<Vec<String>>,
    pub forward: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CreateFilterResponse {
    pub filter: Filter,
}

#[tool(tool_box)]
impl CreateFilterTool {
    #[tool(description = "Create a Gmail filter. To 'edit' a filter, delete and recreate.")]
    async fn create_filter(
        &self,
        #[tool(aggr)] args: CreateFilterArgs,
    ) -> Result<CallToolResult, McpError> {
        let request = Filter {
            id: None,
            criteria: FilterCriteria {
                from: args.criteria.from,
                to: args.criteria.to,
                subject: args.criteria.subject,
                query: args.criteria.query,
                negated_query: args.criteria.negated_query,
                has_attachment: args.criteria.has_attachment,
                size: args.criteria.size,
                size_comparison: args.criteria.size_comparison,
            },
            action: FilterAction {
                add_label_ids: args.action.add_label_ids,
                remove_label_ids: args.action.remove_label_ids,
                forward: args.action.forward,
            },
        };
        let body = serde_json::to_value(&request).unwrap();
        let raw: Filter = self
            .client
            .request(reqwest::Method::POST, "settings/filters", &[], Some(body))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![rmcp::model::Content::json(
            CreateFilterResponse { filter: raw },
        )?]))
    }
}
```

- [ ] **Step 2: Write `delete_filter`**

Create `src/mcp/tools/delete_filter.rs`:

```rust
use std::sync::Arc;

use rmcp::{model::CallToolResult, schemars::JsonSchema, tool, Error as McpError};
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;

#[derive(Clone)]
pub struct DeleteFilterTool {
    pub client: Arc<GmailClient>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteFilterArgs {
    pub filter_id: String,
}

#[derive(Debug, Serialize)]
pub struct DeleteFilterResponse {
    pub deleted: bool,
}

#[tool(tool_box)]
impl DeleteFilterTool {
    #[tool(description = "Delete a Gmail filter by ID. Permanent (Gmail has no update endpoint).")]
    async fn delete_filter(
        &self,
        #[tool(aggr)] args: DeleteFilterArgs,
    ) -> Result<CallToolResult, McpError> {
        let path = format!("settings/filters/{}", args.filter_id);
        self.client
            .request_no_body(reqwest::Method::DELETE, &path, &[], None)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![rmcp::model::Content::json(
            DeleteFilterResponse { deleted: true },
        )?]))
    }
}
```

- [ ] **Step 3: Register both, update protocol test, commit**

In the protocol test, assert all 9 tool names appear:

```rust
    for tool_name in [
        "whoami", "list_labels", "search_threads", "get_thread",
        "list_filters", "create_label", "batch_modify_threads",
        "create_filter", "delete_filter",
    ] {
        assert!(line.contains(&format!("\"{tool_name}\"")), "missing {tool_name}: {line}");
    }
```

```bash
cargo test
git add -A && git commit -m "feat(tools): create_filter and delete_filter

Round out the 9-tool surface. Editing a filter is delete + create
since Gmail's API has no update endpoint."
```

---

## Task 19: `configure` subcommand

**Files:**
- Modify: `src/main.rs`, possibly add `src/cli.rs` helpers

- [ ] **Step 1: Implement `configure`**

Replace the `Command::Configure` arm in `src/main.rs`:

```rust
Command::Configure => {
    use mcp_gmail_curator::oauth::flow::{
        bind_loopback, build_authorize_url, exchange_code, generate_pkce, wait_for_callback,
    };
    use mcp_gmail_curator::oauth::tokens::{KeyringTokenStore, TokenStore};

    let pkce = generate_pkce();
    let state = uuid::Uuid::new_v4().to_string();

    let (listener, redirect_uri) = bind_loopback().await?;
    let url = build_authorize_url(&redirect_uri, &state, &pkce.code_challenge);
    eprintln!("Opening browser for Google consent…");
    eprintln!("If it doesn't open automatically, visit:\n  {url}");
    let _ = open::that(&url);

    let code = wait_for_callback(listener, &state).await?;
    let http = reqwest::Client::new();
    let tokens = exchange_code(&http, &code, &pkce.code_verifier, &redirect_uri).await?;

    // Look up email via getProfile.
    let profile_resp: mcp_gmail_curator::gmail::types::UserProfile = http
        .get("https://gmail.googleapis.com/gmail/v1/users/me/profile")
        .bearer_auth(&tokens.access_token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let email = profile_resp.email_address;

    // Persist.
    let store = KeyringTokenStore;
    store.put_refresh_token(&email, &tokens.refresh_token)?;
    let cfg = mcp_gmail_curator::cli::AccountConfig {
        email: email.clone(),
        granted_at: chrono::Utc::now().to_rfc3339(),
    };
    mcp_gmail_curator::cli::save_account(&cfg)?;

    println!("Authenticated as {email}");
    println!("Refresh token stored in OS keyring.");
    println!("Add to Claude Code:");
    println!("  ~/.claude.json  →  mcpServers.gmail-curator.command = \"mcp-gmail-curator\"");
    Ok(())
}
```

- [ ] **Step 2: Add new dependencies**

```toml
chrono = { version = "0.4", features = ["serde"] }
open = "5"
uuid = { version = "1", features = ["v4"] }
```

- [ ] **Step 3: Build**

```bash
cargo build
```

- [ ] **Step 4: Manual smoke test**

```bash
cargo run -- configure
```

Expected: browser opens to Google consent. After grant, terminal prints `Authenticated as <email>`. Refresh token in keyring (verify with `secret-tool lookup service mcp-gmail-curator user "<email>:refresh-token"` on Linux).

> **This step requires the OAuth client credentials (Task 2) to be filled in with real values.** If they're still placeholders, the redirect will fail and you'll get an error. Update `config.rs` with the real client ID/secret before running.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(cli): configure subcommand — full OAuth flow + keyring write

Generates PKCE, binds loopback, opens browser, exchanges code,
fetches email via getProfile, persists refresh token to keyring
and email + granted-at timestamp to ~/.config/mcp-gmail-curator/account.toml."
```

---

## Task 20: `reauth` subcommand

**Files:**
- Modify: `src/main.rs`

- [ ] **Step 1: Implement reauth**

`reauth` is `configure` minus the "first time" assumption — it overwrites whatever's in the keyring. Reuse the same code; the only differences are the message ("Re-authenticating…") and verification that the email matches the existing config (warn if not).

Replace the `Command::Reauth` arm:

```rust
Command::Reauth => {
    use mcp_gmail_curator::oauth::flow::{
        bind_loopback, build_authorize_url, exchange_code, generate_pkce, wait_for_callback,
    };
    use mcp_gmail_curator::oauth::tokens::{KeyringTokenStore, TokenStore};

    let existing = mcp_gmail_curator::cli::load_account().ok();

    let pkce = generate_pkce();
    let state = uuid::Uuid::new_v4().to_string();
    let (listener, redirect_uri) = bind_loopback().await?;
    let url = build_authorize_url(&redirect_uri, &state, &pkce.code_challenge);
    eprintln!("Re-authenticating. Opening browser…");
    eprintln!("If it doesn't open automatically, visit:\n  {url}");
    let _ = open::that(&url);

    let code = wait_for_callback(listener, &state).await?;
    let http = reqwest::Client::new();
    let tokens = exchange_code(&http, &code, &pkce.code_verifier, &redirect_uri).await?;

    let profile_resp: mcp_gmail_curator::gmail::types::UserProfile = http
        .get("https://gmail.googleapis.com/gmail/v1/users/me/profile")
        .bearer_auth(&tokens.access_token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let email = profile_resp.email_address;

    if let Some(prev) = existing.as_ref() {
        if prev.email != email {
            eprintln!(
                "warning: granting consent for {email} but previous config used {}; overwriting.",
                prev.email
            );
            // Clean up the old slot.
            let store = KeyringTokenStore;
            let _ = store.delete_refresh_token(&prev.email);
        }
    }

    let store = KeyringTokenStore;
    store.put_refresh_token(&email, &tokens.refresh_token)?;
    let cfg = mcp_gmail_curator::cli::AccountConfig {
        email: email.clone(),
        granted_at: chrono::Utc::now().to_rfc3339(),
    };
    mcp_gmail_curator::cli::save_account(&cfg)?;
    println!("Re-authenticated as {email}");
    Ok(())
}
```

- [ ] **Step 2: Build, smoke test, commit**

```bash
cargo build
cargo run -- reauth   # repeats consent flow
git add -A && git commit -m "feat(cli): reauth subcommand — refresh token rotation

Same flow as configure, but warns if the granted email differs from
the previous account.toml (and cleans up the old keyring slot)."
```

---

## Task 21: `status` subcommand

**Files:**
- Modify: `src/main.rs`

- [ ] **Step 1: Implement status**

Replace the `Command::Status` arm:

```rust
Command::Status => {
    use chrono::{DateTime, Utc};
    let cfg = match mcp_gmail_curator::cli::load_account() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Not configured: {e}");
            eprintln!("Run `mcp-gmail-curator configure` to authenticate.");
            std::process::exit(1);
        }
    };
    let granted_at: DateTime<Utc> = cfg.granted_at.parse()?;
    let testing_mode_expiry = granted_at + chrono::Duration::days(7);
    let now = Utc::now();
    let days_left = (testing_mode_expiry - now).num_days();

    println!("Account: {}", cfg.email);
    println!("Granted: {}", cfg.granted_at);
    println!("Testing-mode expiry estimate: {}", testing_mode_expiry.to_rfc3339());
    if days_left < 0 {
        println!("Status: refresh token likely revoked. Run `mcp-gmail-curator reauth`.");
    } else {
        println!("Status: ~{days_left} day(s) until reauth needed.");
    }

    // Best-effort: probe the token by calling getProfile.
    use mcp_gmail_curator::oauth::tokens::{KeyringTokenStore, TokenStore};
    let store = KeyringTokenStore;
    match store.get_refresh_token(&cfg.email) {
        Ok(rt) => {
            let http = reqwest::Client::new();
            match mcp_gmail_curator::oauth::flow::refresh_access_token(&http, &rt).await {
                Ok(_) => println!("Token check: OK (refresh succeeded)."),
                Err(mcp_gmail_curator::oauth::flow::ExchangeError::Revoked) => {
                    println!("Token check: REVOKED. Run `mcp-gmail-curator reauth`.");
                }
                Err(e) => println!("Token check: error: {e}"),
            }
        }
        Err(e) => println!("Token check: keyring error: {e}"),
    }
    Ok(())
}
```

- [ ] **Step 2: Build, smoke test, commit**

```bash
cargo run -- status
```

Expected: prints account details + token check result.

```bash
git add -A
git commit -m "feat(cli): status subcommand — diagnostics for account, expiry, token health"
```

---

## Task 22: README

**Files:**
- Create: `README.md`

- [ ] **Step 1: Write the README**

```markdown
# mcp-gmail-curator

A Model Context Protocol (MCP) server that gives Claude curation-level access to a single Gmail mailbox: search, label management, batch thread modification, and filter management. **No send/compose** — curation only.

Useful for things like: bouncing low-value mail out of your inbox, building filter rules from observed patterns, auditing labels, or doing bulk thread cleanup.

## Install

```
cargo install --git https://github.com/<you>/mcp-gmail-curator
```

## Configure

```
mcp-gmail-curator configure
```

This opens a browser for Google OAuth consent. After granting, your refresh token is stored in your OS keyring and your email + grant timestamp in `~/.config/mcp-gmail-curator/account.toml`.

## Add to Claude Code

Append to your Claude Code MCP config (`~/.claude.json` or whichever file is canonical):

```json
{
  "mcpServers": {
    "gmail-curator": {
      "command": "mcp-gmail-curator",
      "args": ["serve"]
    }
  }
}
```

## ⚠️ The 7-day Testing-mode caveat

This MCP's OAuth consent screen is in Google's "Testing" status, which means **refresh tokens for sensitive scopes are revoked 7 days after issue.** You will need to run `mcp-gmail-curator reauth` weekly. The MCP will return a `TOKEN_REVOKED` error to Claude when this happens; just rerun the command.

(Moving the OAuth app to Production status removes this limit but requires a multi-week verification process from Google. Future work.)

## Tools

- `whoami` — return authed email + scopes
- `list_labels` — all user + system labels with IDs
- `search_threads` — Gmail search query → thread list (paginated)
- `get_thread` — full thread content with decoded bodies
- `list_filters` — all configured filters
- `create_label` — new user label
- `batch_modify_threads` — add/remove labels on up to 1000 threads in one call
- `create_filter` — new filter from criteria + action
- `delete_filter` — remove a filter (Gmail has no update endpoint; edit = delete + create)

## Diagnostics

```
mcp-gmail-curator status
```

Prints account, granted date, estimated days until reauth, and a live token-health check.

## License

MIT OR Apache-2.0
```

- [ ] **Step 2: Commit**

```bash
git add README.md
git commit -m "docs: README with install, configure, Claude config snippet, tool list"
```

---

## Task 23: Integration tests against a real test mailbox

**Files:**
- Create: `tests/integration_gmail.rs`

These tests are gated with `#[ignore]` and only run when `GMAIL_TEST_REFRESH_TOKEN` is set. They're for catching upstream API drift, not for CI on every push.

- [ ] **Step 1: Write the integration test scaffolding**

Create `tests/integration_gmail.rs`:

```rust
//! Integration tests against a real Gmail test mailbox.
//!
//! Requires:
//!   GMAIL_TEST_REFRESH_TOKEN
//!
//! Run with:  cargo test -- --ignored

use std::sync::Arc;

use mcp_gmail_curator::gmail::client::GmailClient;
use mcp_gmail_curator::gmail::types::LabelList;
use mcp_gmail_curator::oauth::tokens::{MemoryTokenStore, TokenStore};

fn test_email_and_token() -> Option<(String, String)> {
    let token = std::env::var("GMAIL_TEST_REFRESH_TOKEN").ok()?;
    let email = std::env::var("GMAIL_TEST_EMAIL").unwrap_or_else(|_| "test@example.com".into());
    Some((email, token))
}

fn make_client() -> GmailClient {
    let (email, token) = test_email_and_token().expect("test env not set");
    let store = MemoryTokenStore::default();
    store.put_refresh_token(&email, &token).unwrap();
    GmailClient::new(email, Arc::new(store))
}

#[tokio::test]
#[ignore]
async fn lists_labels_against_real_mailbox() {
    let client = make_client();
    let labels: LabelList = client
        .request(reqwest::Method::GET, "labels", &[], None)
        .await
        .expect("list labels");
    assert!(labels.labels.unwrap_or_default().iter().any(|l| l.name == "INBOX"));
}

#[tokio::test]
#[ignore]
async fn create_and_delete_label_lifecycle() {
    use mcp_gmail_curator::gmail::types::{CreateLabelRequest, Label};

    let client = make_client();
    let name = format!("zz_test_label_{}", uuid::Uuid::new_v4());

    let req = CreateLabelRequest {
        name: name.clone(),
        label_list_visibility: None,
        message_list_visibility: None,
    };
    let created: Label = client
        .request(
            reqwest::Method::POST,
            "labels",
            &[],
            Some(serde_json::to_value(&req).unwrap()),
        )
        .await
        .expect("create label");
    assert_eq!(created.name, name);

    // Cleanup.
    client
        .request_no_body(
            reqwest::Method::DELETE,
            &format!("labels/{}", created.id),
            &[],
            None,
        )
        .await
        .expect("delete label");
}
```

- [ ] **Step 2: Verify they're skipped by default**

```bash
cargo test
```

Expected: protocol + unit tests run; integration tests show as "ignored, requires --ignored to run."

- [ ] **Step 3: Run them once with a real test mailbox**

Set up a dedicated Gmail test account, complete `configure`, copy its refresh token from the keyring, then:

```bash
GMAIL_TEST_EMAIL=<test-email> GMAIL_TEST_REFRESH_TOKEN=<rt> cargo test -- --ignored
```

Expected: 2 passed.

- [ ] **Step 4: Commit**

```bash
git add tests/integration_gmail.rs
git commit -m "test: integration tests against a real Gmail mailbox

Gated with #[ignore]; opt-in via GMAIL_TEST_REFRESH_TOKEN env var.
Covers list_labels and create+delete_label round trip."
```

---

## Done

After Task 23, the project has:

- A working MCP server with 9 tools covering the curation workflow
- Full OAuth lifecycle (`configure` / `reauth` / `status`)
- Unit tests for OAuth state machine + Gmail wire types + error mapping
- Protocol tests that spawn the binary and verify all 9 tools are registered
- Optional integration tests against a real mailbox
- README with install + Claude Code config + reauth caveat

**Verify the full picture:**

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

Expected: clean across the board.

**Deliberately deferred from v1 (matches spec §10 open questions):**

- **Retry-on-429/5xx with exponential backoff.** Spec §7 describes the policy (`Retry-After` parsing, 1s/2s/4s backoff, 3 attempts max). Not implemented in v1 — a 429 surfaces as `RATE_LIMITED` to Claude, who can decide to retry. For personal curation use, Gmail's 250-units/user/sec ceiling is far above expected load; revisit when real 429s appear.
- **Prebuilt binaries via `cargo-dist`.** v1 ships as `cargo install --git ...` only.
- **Encrypted-file token fallback** for headless Linux without Secret Service.

**First end-to-end smoke test against a real mailbox:**

1. Run `mcp-gmail-curator configure` against your account
2. Add the MCP to Claude Code (config snippet from README)
3. In a Claude session: ask "what's my email" → should hit `whoami` and return your address
4. Ask Claude to "list my labels" → `list_labels`
5. Ask Claude to "create a filter that bounces clarityapp.com to z_CLAUDE_BOUNCED and skips inbox" → exercises `create_filter`

If all four work, v1 is shipped.
