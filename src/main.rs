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
