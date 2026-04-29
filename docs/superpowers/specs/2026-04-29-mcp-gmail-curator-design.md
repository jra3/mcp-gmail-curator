# mcp-gmail-curator — Design

**Date:** 2026-04-29
**Status:** Draft, pending user review
**Author:** John Allen (with Claude)

## 1. Overview

`mcp-gmail-curator` is a Rust MCP (Model Context Protocol) server that lets Claude curate a single Gmail mailbox: search, read, label, modify threads, and manage filters. It is installed per-user as a local stdio MCP — Claude spawns the binary as a subprocess and communicates via JSON-RPC over stdin/stdout.

**Motivating use case:** today, the existing Claude.ai Gmail MCP has read-only OAuth scopes. It can search and read but cannot label threads, skip the inbox, or create persistent filter rules. This project supplies the missing write-side capabilities — specifically `gmail.modify` (label changes, batch thread modification) and `gmail.settings.basic` (filter create/delete).

**In scope:**

- Read: search threads, fetch full thread content, list labels, list filters
- Mutate: create labels, batch-modify thread labels (one API call for N threads)
- Filters: create and delete persistent Gmail filters (Gmail provides no update endpoint — edit = delete + create)
- OAuth: PKCE Desktop flow, refresh-token storage in OS keyring, `reauth` subcommand for the Testing-mode 7-day expiry

**Explicitly out of scope:**

- Send / compose / draft / reply (curation only — no risk of accidental sends)
- Multi-account routing (each user installs their own copy with their own token)
- Message-level (vs thread-level) tools (thread-level covers curation needs)
- Trash-specific tools (covered by `batch_modify_threads` with the `TRASH` system label)
- Rate-limit pre-throttling (Gmail's 250 units/user/sec is far above what curation will hit; react to 429s instead)
- Mocked-Gmail-API tests (low signal vs hand-rolled integration tests against a real test mailbox)

## 2. Decisions Log

| # | Decision | Choice | Reasoning |
|---|----------|--------|-----------|
| 1 | Capability scope | Curation-focused (read + label + thread + filter; no send) | Smallest blast radius; himalaya covers send for the porcnick.com mailbox |
| 2 | Account model | Per-user install, single account per machine | Wife (and any additional users) install their own copy; no multi-account complexity in v1 |
| 3 | Language / runtime | Rust | Single static binary, no runtime dep; reuses the cargo + keyring + oauth2 toolchain already on the user's machine for himalaya |
| 4 | OAuth status | Stay in "Testing" mode; build `reauth` subcommand for 7-day refresh-token expiry | Verification (Production status) is a multi-week Google-review process with no payoff until the tool is working; weekly reauth is acceptable friction for v1 |
| 5 | OAuth client distribution | Shared client_id baked into the binary; users added to the GCP project's "Test users" list manually | 100-test-user cap is fine for personal/family use; avoids per-user GCP project setup |
| 6 | Token storage | OS keyring (`keyring` crate) | Mirrors himalaya's pattern; native cross-OS support (Secret Service / Keychain / Credential Manager) |
| 7 | Transport | stdio | The default for local MCPs Claude Code spawns as subprocesses; no HTTP server overhead |
| 8 | Binary shape | Single binary with subcommands (`serve` / `configure` / `reauth` / `status`) | Matches himalaya UX; cleanly separates one-time setup from daily server use; easy scripting |
| 9 | Tool surface | 9 tools: `search_threads`, `get_thread`, `list_labels`, `list_filters`, `create_label`, `batch_modify_threads`, `create_filter`, `delete_filter`, `whoami` | One MCP tool per Gmail endpoint we need; batch primitive collapses N×label+unlabel sequences into single calls |
| 10 | Gmail API access | Hand-rolled `reqwest` calls against the REST API | ~10 endpoints; auto-generated `google-gmail1` adds bulk and friction for a small surface |

## 3. Architecture

### Crate layout

```
mcp-gmail-curator/
├── Cargo.toml
├── README.md
└── src/
    ├── main.rs              # clap subcommand dispatch
    ├── config.rs            # baked-in client_id/secret + scope list + GCP project ID
    ├── mcp/
    │   ├── mod.rs
    │   ├── server.rs        # rmcp Server impl, tool registration
    │   └── tools/           # one file per tool
    │       ├── search_threads.rs
    │       ├── get_thread.rs
    │       ├── list_labels.rs
    │       ├── list_filters.rs
    │       ├── create_label.rs
    │       ├── batch_modify_threads.rs
    │       ├── create_filter.rs
    │       ├── delete_filter.rs
    │       └── whoami.rs
    ├── gmail/
    │   ├── mod.rs
    │   ├── client.rs        # auth-aware HTTP client with token refresh
    │   ├── errors.rs        # GmailError → MCP error code mapping
    │   └── types.rs         # Thread, Label, Filter request/response shapes
    └── oauth/
        ├── mod.rs
        ├── flow.rs          # PKCE Desktop flow on 127.0.0.1:<random port>
        └── tokens.rs        # keyring read/write
```

### Dependencies

| Crate | Purpose |
|-------|---------|
| `rmcp` | Official Rust MCP SDK |
| `tokio` | Async runtime |
| `reqwest` (json, rustls-tls) | HTTP client for Gmail REST |
| `oauth2` | PKCE Desktop OAuth flow (same crate himalaya uses) |
| `keyring` | Native OS keyring access (same crate himalaya uses) |
| `clap` (derive) | Subcommand parsing |
| `serde` + `serde_json` | Wire formats |
| `thiserror` | Error enums |
| `tracing` + `tracing-subscriber` | Structured stderr logging |

### Subcommand behavior

- `mcp-gmail-curator serve` — default; runs the MCP server over stdio. This is the mode Claude Code launches.
- `mcp-gmail-curator configure` — first-run OAuth flow. Writes refresh token to keyring and email to `~/.config/mcp-gmail-curator/account.toml`.
- `mcp-gmail-curator reauth` — same as `configure` but assumes a prior install; replaces the refresh token in place.
- `mcp-gmail-curator status` — reads keyring + config, prints `{email, scopes, token_expiry, days_until_testing_mode_expiry}`. No Gmail API call required for the static parts; optionally probes `users.getProfile` to verify the token is currently valid.

## 4. OAuth & Token Lifecycle

### Initial setup (per user, one time)

1. User runs `mcp-gmail-curator configure`.
2. CLI binds a loopback listener on `127.0.0.1:<random port>` (the redirect URI).
3. CLI generates PKCE code verifier + challenge, prints and opens a Google consent URL with `prompt=consent` and `access_type=offline`.
4. User clicks through Google's "unverified app" warning (Advanced → Continue to <app name>), reviews the requested scopes, grants.
5. Google redirects to the loopback with `?code=...&state=...`. CLI verifies state, exchanges code for `(access_token, refresh_token, expiry, scope)`.
6. CLI calls `gmail.users.getProfile` to learn the authenticated email address.
7. CLI writes refresh token to keyring at slot `mcp-gmail-curator:<email>:refresh-token` and writes email + grant timestamp to `~/.config/mcp-gmail-curator/account.toml`.

### Per-call auth in `serve` mode

1. On startup, MCP reads email from `account.toml` and refresh token from keyring.
2. First tool call triggers a refresh: `POST oauth2.googleapis.com/token` with `refresh_token` → `(access_token, expiry)`.
3. Access token cached in memory with expiry minus 60s safety margin. Subsequent calls reuse it; refresh on near-expiry.
4. No access token persisted across server restarts — Claude spawns a fresh `serve` each session, so we always start fresh from the refresh token.

### The Testing-mode 7-day wall

Google revokes refresh tokens for sensitive scopes 7 days after issue when the OAuth consent screen is in Testing status. Symptom: refresh call returns `400 invalid_grant`.

Handling:

- The Gmail client maps that specific error code to a typed `TokenRevoked` variant.
- In CLI subcommands (`status`, `serve`, etc.), surface a clean message pointing at `reauth`.
- In `serve` mode, the offending tool call returns an MCP error with payload:
  ```json
  {
    "code": "TOKEN_REVOKED",
    "message": "Refresh token expired (Testing-mode 7-day limit). Run `mcp-gmail-curator reauth` to re-authenticate."
  }
  ```
- The MCP server stays alive — next tool call after `reauth` will succeed because the token cache will reload from keyring.

### Scope set baked into the binary

```
https://www.googleapis.com/auth/gmail.readonly
https://www.googleapis.com/auth/gmail.modify
https://www.googleapis.com/auth/gmail.settings.basic
```

`gmail.modify` subsumes `gmail.readonly`, but both are listed for clarity on Google's consent screen.

### Keyring caveats

The `keyring` crate uses different backends per OS:

- Linux: Secret Service (gnome-keyring / KeePassXC) or kwallet
- macOS: Keychain
- Windows: Credential Manager

On a headless Linux box without a desktop session, Secret Service may not be available. For typical desktop installs (the user, his wife) this is a non-issue. An encrypted-file fallback is **deferred** to "if/when needed."

## 5. Tool Surface

All tools take JSON arguments and return JSON. All errors include a typed `code` field that Claude can branch on (rather than parsing free-text messages).

### `search_threads`

**Args:**
```json
{
  "query": "in:inbox newer_than:1d",
  "page_size": 50,
  "page_token": null
}
```

**Returns:**
```json
{
  "threads": [
    {"id": "19dd...", "snippet": "...", "subject": "...", "from": "...", "to": ["..."], "date": "2026-04-29T15:12:46Z"}
  ],
  "nextPageToken": "..."
}
```

Wraps `users.threads.list` + per-thread metadata fetch. `query` uses standard Gmail search syntax. `page_size` is capped at 50.

### `get_thread`

**Args:** `{thread_id: string, format?: "minimal" | "full"}` (default `full`)

**Returns:**
```json
{
  "id": "19dd...",
  "messages": [
    {"id": "...", "headers": {...}, "body_text": "...", "body_html": "...", "attachments": [...]}
  ]
}
```

`minimal` skips bodies for cheap reads.

### `list_labels`

**Args:** `{}`

**Returns:**
```json
{
  "labels": [
    {"id": "Label_5989...", "name": "z_CLAUDE_BOUNCED", "type": "user", "messages_unread": 0, "messages_total": 14}
  ]
}
```

### `list_filters`

**Args:** `{}`

**Returns:**
```json
{
  "filters": [
    {
      "id": "ANe1Bm...",
      "criteria": {"from": "donotreply@clarityapp.com", "query": null, "subject": null},
      "action": {"addLabelIds": ["Label_5989..."], "removeLabelIds": ["INBOX"], "forward": null}
    }
  ]
}
```

### `create_label`

**Args:**
```json
{
  "name": "z_CLAUDE_BOUNCED",
  "label_list_visibility": "labelShow",
  "message_list_visibility": "show"
}
```

**Returns:** `{id, name}`

Visibility fields default to Gmail's defaults if omitted.

### `batch_modify_threads`

**Args:**
```json
{
  "thread_ids": ["19dd...", "19dd...", "..."],
  "add_label_ids": ["Label_5989..."],
  "remove_label_ids": ["INBOX"]
}
```

**Returns:** `{modified: 14}`

Wraps `users.threads.batchModify`. Both `add_label_ids` and `remove_label_ids` are optional but at least one must be non-empty. **Cap at 1000 thread IDs per call** — Gmail's documented limit.

This is the primitive that collapses today's 28-call sequence into one call.

### `create_filter`

**Args:**
```json
{
  "criteria": {
    "from": "donotreply@clarityapp.com",
    "to": null,
    "subject": null,
    "query": "from:(donotreply@clarityapp.com OR msg@email1.msg.com)",
    "negated_query": null,
    "has_attachment": null,
    "size": null,
    "size_comparison": null
  },
  "action": {
    "add_label_ids": ["Label_5989..."],
    "remove_label_ids": ["INBOX"],
    "forward": null
  }
}
```

**Returns:** `{id, criteria, action}`

Wraps `users.settings.filters.create`. Gmail provides **no update endpoint** — to "edit" a filter, Claude calls `delete_filter` then `create_filter`.

### `delete_filter`

**Args:** `{filter_id: string}`

**Returns:** `{deleted: true}`

### `whoami`

**Args:** `{}`

**Returns:**
```json
{
  "email": "theactualjohnallen@gmail.com",
  "scopes": ["https://www.googleapis.com/auth/gmail.modify", "..."],
  "token_issued_at": "2026-04-29T12:00:00Z",
  "token_expires_in_days": 5
}
```

No Gmail API call required at runtime — reads from in-memory state populated at startup. Useful as a first call so Claude can confirm the mailbox and warn proactively when `token_expires_in_days < 2`.

### Error code taxonomy

| Code | When |
|------|------|
| `TOKEN_REVOKED` | Refresh returned `invalid_grant` (Testing-mode expiry, user-revoked) |
| `RATE_LIMITED` | 429 after retries exhausted |
| `NOT_FOUND` | 404 on a specific resource (thread/label/filter id) |
| `INVALID_ARGUMENT` | 400 (bad query, malformed criteria, unknown label id) |
| `PERMISSION_DENIED` | 403 (scope insufficient — shouldn't happen in practice) |
| `INTERNAL` | 5xx after retries, or unexpected client error |

## 6. Distribution & Install

### Source repo

GitHub, MIT or Apache-2.0 license.

### Primary install path

```
cargo install --git https://github.com/<user>/mcp-gmail-curator
mcp-gmail-curator configure
```

Requires rustup, but no per-user GCP setup — the OAuth client ID and secret are baked into the binary at compile time via `config.rs`.

### Adding to Claude Code

Append to `~/.claude.json` (or whichever config file is canonical at the time of v1):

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

### Test users list

Each user must be added to the OAuth consent screen's "Test users" list before they can complete the OAuth flow. README documents this — for v1 it's a manual "email me your Google account" step. Cap is 100, far above expected use.

### Prebuilt binaries (deferred)

`cargo-dist` produces signed Linux/macOS/Windows binaries on tag, attached to GitHub Releases. Not built for v1; revisit if `cargo install` friction becomes a real complaint.

## 7. Error Handling & Rate Limits

### Quota awareness

Gmail API quota is 1,000,000,000 units/day per project and 250 units/user/sec. Each tool call costs 1–10 units. **A personal curation tool will basically never trigger rate limiting.** No pre-throttling — react to 429s.

### Retry policy

| Status | Action |
|--------|--------|
| 429 | Parse `Retry-After` header if present, else exponential backoff (1s, 2s, 4s); 3 attempts max; then `RATE_LIMITED` |
| 5xx | Same as 429 but no `Retry-After` parsing; then `INTERNAL` |
| Network connect/dns failure | One retry; then `INTERNAL` |
| Network protocol error | No retry; `INTERNAL` |

### Logging

All errors logged to **stderr** with structured format (timestamp, tool name, error code, redacted request body). Claude does not see stderr. The user can `tail -f` the stderr stream from a wrapper script if they need to debug. No log file by default — Claude Code's MCP transport captures stderr and surfaces it in `/mcp` debug views.

## 8. Testing

### Unit tests (always run)

- OAuth state machine: PKCE verifier/challenge generation, redirect URL parsing, state nonce verification
- Keyring read/write (with `mock-keyring` test backend, gated behind `cfg(test)`)
- Filter criteria/action serde round-trips
- Error mapping (`invalid_grant` → `TokenRevoked`, etc.)

### Protocol tests (always run)

- Spawn the binary in `serve` mode with stdio piped from the test
- Send JSON-RPC `initialize`, then `tools/list`
- Assert all 9 tools are registered with correct names and schemas
- No Gmail API calls — verifies the MCP wire surface only

### Integration tests (`#[ignore]`, manual run)

- Real Gmail API calls against a dedicated test mailbox
- Gated on `GMAIL_TEST_REFRESH_TOKEN` env var
- Each test creates its own fixture (label, filter) and tears it down at the end
- Run via `cargo test -- --ignored` only when secrets are present

### CI

GitHub Actions runs `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` (unit + protocol) on every push. Integration tests run only on manual `workflow_dispatch` with secrets injected.

### Skipped: mocked Gmail API tests

Mocks here would just verify our serialization matches our deserialization — low signal. The integration tests against the real wire format catch real issues.

## 9. README outline

1. **What it does** — one paragraph
2. **Install** — `cargo install ...` then `mcp-gmail-curator configure`
3. **Add to Claude** — copy-paste JSON config block
4. **The 7-day Testing-mode caveat** — bold warning, link to `reauth`
5. **Tool reference** — auto-generated from `rmcp`'s tool descriptions
6. **Troubleshooting** — `mcp-gmail-curator status` for diagnostics; common errors and what to do

## 10. Open questions / future work

- **Verification:** if Testing-mode reauth becomes too annoying, submit the OAuth app for Google verification (Production status, refresh tokens never expire). Multi-week process; defer until pain is real.
- **Prebuilt binaries:** if non-Rust users (potentially the wife) find `cargo install` painful, set up `cargo-dist` for GitHub Releases.
- **Encrypted-file token fallback:** for headless Linux installs without Secret Service. Defer until needed.
- **Multi-account support:** if the per-user model proves too restrictive (e.g., the user wants Claude to bounce mail across both his Workspace and personal mailboxes from one Claude session), design account routing in v2. Not v1.
- **Send / compose tools:** explicitly out of scope for v1. If a future workflow needs send, it's a deliberate v2 expansion with its own threat model.
- **Filter update primitive:** Gmail's API has no native filter update. If "update" patterns become common, add a `replace_filter(filter_id, new_criteria, new_action)` convenience that wraps delete + create. Not v1.
