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
            anyhow::bail!("reauth not yet implemented");
        }
        Command::Status => {
            anyhow::bail!("status not yet implemented");
        }
    }
}
