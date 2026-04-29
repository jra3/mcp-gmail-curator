# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A single-binary Rust MCP server that gives an MCP client (e.g. Claude Code) curation-level access to **one** Gmail mailbox: search, label/filter management, batch thread modification. Deliberately **no send/compose** — read + organize only.

## Common commands

```
cargo build
cargo test --all-targets             # unit + protocol tests; no network
cargo test -- --ignored              # integration tests against a real Gmail mailbox
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings   # CI runs with -D warnings
cargo run -- serve                   # run MCP over stdio (needs prior `configure`)
cargo run -- configure | reauth | status
cargo test --test protocol initialize_handshake_succeeds   # single test
```

CI runs fmt + clippy (-D warnings) + `cargo test --all-targets` on every push. The `integration` job runs `cargo test -- --ignored` only on `workflow_dispatch`, using `GMAIL_TEST_REFRESH_TOKEN` / `GMAIL_TEST_EMAIL` repo secrets.

To run integration tests locally, set `GMAIL_TEST_REFRESH_TOKEN` (and optionally `GMAIL_TEST_EMAIL`) in the env. They hit a real mailbox, so they create + delete a `zz_test_label_<uuid>` and assume an `INBOX` label exists.

## Architecture

### Three layers

1. **`oauth/`** — PKCE flow, loopback redirect listener, token exchange/refresh. `flow.rs` is pure protocol; `tokens.rs` defines the `TokenStore` trait with two impls: `KeyringTokenStore` (production, OS keyring via `keyring` crate) and `MemoryTokenStore` (tests).
2. **`gmail/`** — `GmailClient` wraps `reqwest` with bearer-auth + lazy access-token refresh (cached behind `Mutex<Option<CachedAccessToken>>`). All API calls go through `client.request(...)` / `client.request_no_body(...)` against `users/me/<path>`. `errors.rs` maps HTTP status codes to a stable `GmailError` enum with public `ErrorCode` strings (`TOKEN_REVOKED`, `RATE_LIMITED`, `NOT_FOUND`, `INVALID_ARGUMENT`, `PERMISSION_DENIED`, `INTERNAL`).
3. **`mcp/`** — `server.rs` defines `GmailMcp` with all tool methods in one `impl` block; per-tool *logic* lives in `mcp/tools/<name>.rs` modules and the methods on `GmailMcp` are thin delegations.

### rmcp `#[tool(tool_box)]` constraint (important)

rmcp 0.1.x requires **all `#[tool]` methods to live in a single `impl` block on the type that implements `ServerHandler`**. The macro generates `{method}_tool_attr` / `{method}_tool_call` and a second `#[tool(tool_box)]` on `impl ServerHandler` collects them. You **cannot** split tool methods across multiple impl blocks or types — the macro won't compose them. That's why `src/mcp/tools/<name>.rs` defines free functions + arg structs, and `server.rs` holds the actual decorated methods.

When adding a new tool: (a) write `tools/<name>.rs` with `pub struct FooArgs` (derive `Deserialize, schemars::JsonSchema`) + `pub async fn call(...)`; (b) `mod` it from `tools/mod.rs`; (c) add a `#[tool(description = "...")]` method to the `impl GmailMcp` block in `server.rs` that delegates to it; (d) add the name to the assertion list in `tests/protocol.rs::lists_all_tools`.

### Auth + config layout

- `~/.config/mcp-gmail-curator/account.toml` stores `email` + `granted_at` (RFC3339). No secrets here.
- OS keyring stores the refresh token under `service="mcp-gmail-curator"`, `user="<email>:refresh-token"`.
- `MCP_GMAIL_CURATOR_TEST_EMAIL` env var overrides the email lookup (used by `tests/protocol.rs` to start the server without a real config file).
- `OAUTH_CLIENT_ID` / `OAUTH_CLIENT_SECRET` are baked into `src/config.rs`. The "secret" is a Desktop OAuth client and is not actually secret under PKCE — embedding it follows Google's documented pattern. Don't treat it as sensitive in code review.

### The 7-day testing-mode reauth (load-bearing context)

The Google OAuth project is in **Testing** status, so refresh tokens for sensitive scopes are revoked **7 days after issue**. `mcp-gmail-curator status` estimates time-left from `granted_at`. When the token gets revoked mid-session, the Gmail API returns 401, which `errors.rs` maps to `GmailError::TokenRevoked` → `McpError::invalid_request` with `code=TOKEN_REVOKED` so the MCP client surfaces a clear "run reauth" message. This is by design; do not silently retry.

### Error mapping flow

`reqwest` HTTP error → `GmailError::from_status` → `GmailError::code()` produces stable strings → `From<GmailError> for McpError` attaches `{ "code": "..." }` to the JSON-RPC error `data` field. Keep this chain intact when adding tools — clients depend on the stable code strings, not the human-readable messages.

## Conventions

- One file per tool under `src/mcp/tools/`. Argument structs live next to the tool's `call` function, never in shared modules.
- Validate args (`thread_ids` length, non-empty add/remove sets, etc.) in the tool's `call` before issuing the API request — return `McpError::invalid_params` early.
- Don't add a `delete_label` or send/compose tool. Curation-only is a deliberate scope choice (see README).
- Gmail has no "update filter" endpoint. To "edit" a filter, callers must `delete_filter` + `create_filter`. The tool descriptions say so; preserve that wording.
