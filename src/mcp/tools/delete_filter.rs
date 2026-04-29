use rmcp::schemars;
use rmcp::Error as McpError;
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DeleteFilterArgs {
    pub filter_id: String,
}

#[derive(Debug, Serialize)]
pub struct DeleteFilterResponse {
    pub deleted: bool,
}

pub async fn call(
    client: &GmailClient,
    args: DeleteFilterArgs,
) -> Result<DeleteFilterResponse, McpError> {
    let path = format!("settings/filters/{}", args.filter_id);
    client
        .request_no_body(reqwest::Method::DELETE, &path, &[], None)
        .await?;
    Ok(DeleteFilterResponse { deleted: true })
}
