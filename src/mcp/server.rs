//! MCP server wiring.
//!
//! ## rmcp tool registration pattern
//!
//! rmcp 0.1.5 uses a proc-macro approach:
//!
//! 1. `#[tool(tool_box)]` on the regular `impl GmailMcp` block annotates each
//!    `#[tool(description = "...")]` method.  The macro generates
//!    `{method}_tool_attr()` (returns the `Tool` descriptor) and
//!    `{method}_tool_call` (the dispatch entry-point) as associated fns.
//!
//! 2. `#[tool(tool_box)]` on `impl ServerHandler for GmailMcp` auto-generates
//!    `list_tools` and `call_tool` by scanning the previously registered
//!    descriptors.
//!
//! **Implication for file layout:** all tool methods must reside in a single
//! impl block on the struct that implements `ServerHandler` — you cannot split
//! them across multiple impl blocks on different structs and have the macro
//! compose them.  We therefore keep tool *logic* in per-file modules under
//! `src/mcp/tools/` (helper types + free functions) and put thin delegating
//! methods here on `GmailMcp`.

use std::sync::Arc;

use rmcp::{
    ServerHandler, ServiceExt,
    model::{
        CallToolResult, Content, Implementation, ServerCapabilities, ServerInfo,
    },
    tool,
    transport::stdio,
    Error as McpError,
};

use crate::gmail::client::GmailClient;

#[derive(Clone)]
pub struct GmailMcp {
    pub client: Arc<GmailClient>,
}

// ---------------------------------------------------------------------------
// Tool methods — one per tool.  Each method delegates to a helper in the
// corresponding `tools::<name>` module.
// ---------------------------------------------------------------------------
#[tool(tool_box)]
impl GmailMcp {
    /// Return the authenticated email and granted scopes for this MCP server.
    #[tool(description = "Return the authenticated email and granted OAuth scopes for this MCP server instance. No Gmail API call is made — all data is available locally.")]
    async fn whoami(&self) -> Result<CallToolResult, McpError> {
        let resp = crate::mcp::tools::whoami::build_response(self.client.email());
        Ok(CallToolResult::success(vec![Content::json(resp)?]))
    }

    #[tool(description = "List all labels (system + user-defined) in the mailbox.")]
    async fn list_labels(&self) -> Result<CallToolResult, McpError> {
        let resp = crate::mcp::tools::list_labels::call(&self.client).await?;
        Ok(CallToolResult::success(vec![Content::json(resp)?]))
    }

    #[tool(description = "List threads matching a Gmail search query. Uses Gmail search syntax (e.g. 'in:inbox newer_than:1d').")]
    async fn search_threads(
        &self,
        #[tool(aggr)] args: crate::mcp::tools::search_threads::SearchThreadsArgs,
    ) -> Result<CallToolResult, McpError> {
        let resp = crate::mcp::tools::search_threads::call(&self.client, args).await?;
        Ok(CallToolResult::success(vec![Content::json(resp)?]))
    }

    #[tool(description = "Fetch the full content of a thread by ID. format='full' (default) includes message bodies; 'minimal' skips them.")]
    async fn get_thread(
        &self,
        #[tool(aggr)] args: crate::mcp::tools::get_thread::GetThreadArgs,
    ) -> Result<CallToolResult, McpError> {
        let resp = crate::mcp::tools::get_thread::call(&self.client, args).await?;
        Ok(CallToolResult::success(vec![Content::json(resp)?]))
    }

    #[tool(description = "List all Gmail filters configured for the mailbox.")]
    async fn list_filters(&self) -> Result<CallToolResult, McpError> {
        let resp = crate::mcp::tools::list_filters::call(&self.client).await?;
        Ok(CallToolResult::success(vec![Content::json(resp)?]))
    }
}

// ---------------------------------------------------------------------------
// ServerHandler impl — #[tool(tool_box)] wires list_tools + call_tool.
// ---------------------------------------------------------------------------
#[tool(tool_box)]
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
