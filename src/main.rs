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
            let token_store: std::sync::Arc<dyn mcp_gmail_curator::oauth::tokens::TokenStore> =
                std::sync::Arc::new(mcp_gmail_curator::oauth::tokens::KeyringTokenStore);
            let email = mcp_gmail_curator::cli::load_email_from_config()?;
            let client = std::sync::Arc::new(mcp_gmail_curator::gmail::client::GmailClient::new(
                email, token_store,
            ));
            mcp_gmail_curator::mcp::server::run_serve(client).await
        }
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
            store.put_refresh_token(&email, &tokens.refresh_token)
                .map_err(|e| anyhow::anyhow!(e))?;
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
            store
                .put_refresh_token(&email, &tokens.refresh_token)
                .map_err(|e| anyhow::anyhow!(e))?;
            let cfg = mcp_gmail_curator::cli::AccountConfig {
                email: email.clone(),
                granted_at: chrono::Utc::now().to_rfc3339(),
            };
            mcp_gmail_curator::cli::save_account(&cfg)?;
            println!("Re-authenticated as {email}");
            Ok(())
        }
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

            // Best-effort: probe the token by calling refresh.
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
    }
}
