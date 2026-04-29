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
