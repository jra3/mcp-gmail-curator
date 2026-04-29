use std::sync::Arc;

use rmcp::{
    ServerHandler, ServiceExt,
    model::{Implementation, ServerCapabilities, ServerInfo},
    transport::stdio,
};

use crate::gmail::client::GmailClient;

#[derive(Clone)]
pub struct GmailMcp {
    pub client: Arc<GmailClient>,
}

impl ServerHandler for GmailMcp {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            server_info: Implementation {
                name: "mcp-gmail-curator".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            instructions: Some(
                "Curate a Gmail mailbox: search, read, label, modify threads, manage filters."
                    .to_string(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..ServerInfo::default()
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
