# mcp-gmail-curator

A Model Context Protocol (MCP) server that gives Claude curation-level access to a single Gmail mailbox: search, label management, batch thread modification, and filter management. **No send/compose** — curation only.

Useful for things like: bouncing low-value mail out of your inbox, building filter rules from observed patterns, auditing labels, or doing bulk thread cleanup.

## Install

You need to register your own Google Cloud OAuth client (Desktop type) and bake its credentials into the binary at compile time.

1. **Create an OAuth client** in your own GCP project:
   - https://console.cloud.google.com → APIs & Services → Credentials → "Create Credentials" → "OAuth client ID" → Application type: **Desktop app**.
   - On the consent screen, add the Gmail scopes used by this MCP: `gmail.readonly`, `gmail.modify`, `gmail.settings.basic`.
   - Add your Google account as a Test user (until you publish — see the 7-day caveat below).

2. **Drop the credentials into `.secrets/`** (gitignored):
   ```
   git clone https://github.com/jra3/mcp-gmail-curator
   cd mcp-gmail-curator
   mkdir -p .secrets
   printf '%s' 'YOUR-CLIENT-ID.apps.googleusercontent.com' > .secrets/oauth_client_id
   printf '%s' 'GOCSPX-YOUR-SECRET' > .secrets/oauth_client_secret
   cargo install --path .
   ```
   Each file holds a single value, no quotes, no trailing newline. The binary embeds them via `include_str!` at compile time; the source repo ships no credentials.

## Configure

```
mcp-gmail-curator configure
```

This opens a browser for Google OAuth consent. After granting, your refresh token is stored in your OS keyring and your email + grant timestamp in `~/.config/mcp-gmail-curator/account.toml`.

**Test users list (one-time setup):** before you can complete OAuth, your Google account email must be added to the GCP project's OAuth consent screen "Test users" list. The project owner adds you (cap: 100 test users).

## Add to Claude Code

Append to your Claude Code MCP config (`~/.claude.json`):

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

| Tool | Purpose |
|------|---------|
| `whoami` | Return authed email + scopes (no Gmail API call) |
| `list_labels` | All user + system labels with IDs |
| `search_threads` | Gmail search query → thread list (paginated) |
| `get_thread` | Full thread content with decoded text/html bodies |
| `list_filters` | All configured filters |
| `create_label` | New user label |
| `batch_modify_threads` | Add/remove labels on up to 1000 threads in one call |
| `create_filter` | New filter from criteria + action |
| `delete_filter` | Remove a filter (Gmail has no update endpoint; edit = delete + create) |

## Diagnostics

```
mcp-gmail-curator status
```

Prints account, granted date, estimated days until reauth, and a live token-health check.

## License

MIT OR Apache-2.0
