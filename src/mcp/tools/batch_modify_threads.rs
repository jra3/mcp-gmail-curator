use rmcp::schemars;
use rmcp::Error as McpError;
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;
use crate::gmail::types::BatchModifyRequest;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BatchModifyArgs {
    /// Thread IDs to modify. Up to 1000.
    pub thread_ids: Vec<String>,
    /// Label IDs to add to all listed threads.
    #[serde(default)]
    pub add_label_ids: Option<Vec<String>>,
    /// Label IDs to remove from all listed threads.
    #[serde(default)]
    pub remove_label_ids: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct BatchModifyResponse {
    pub modified: usize,
}

pub async fn call(
    client: &GmailClient,
    args: BatchModifyArgs,
) -> Result<BatchModifyResponse, McpError> {
    if args.thread_ids.is_empty() {
        return Err(McpError::invalid_params("thread_ids cannot be empty", None));
    }
    if args.thread_ids.len() > 1000 {
        return Err(McpError::invalid_params(
            "thread_ids cannot exceed 1000 (Gmail API limit)",
            None,
        ));
    }
    if args.add_label_ids.as_ref().is_none_or(|v| v.is_empty())
        && args.remove_label_ids.as_ref().is_none_or(|v| v.is_empty())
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
    let body =
        serde_json::to_value(&req).map_err(|e| McpError::internal_error(e.to_string(), None))?;
    client
        .request_no_body(
            reqwest::Method::POST,
            "threads/batchModify",
            &[],
            Some(body),
        )
        .await?;
    Ok(BatchModifyResponse { modified: count })
}
