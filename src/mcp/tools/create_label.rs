use rmcp::schemars;
use rmcp::Error as McpError;
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;
use crate::gmail::types::{CreateLabelRequest, Label};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CreateLabelArgs {
    /// Display name for the new label.
    pub name: String,
    /// Gmail UI visibility — defaults to "labelShow" if omitted.
    #[serde(default)]
    pub label_list_visibility: Option<String>,
    /// Gmail UI visibility — defaults to "show" if omitted.
    #[serde(default)]
    pub message_list_visibility: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CreateLabelResponse {
    pub id: String,
    pub name: String,
}

pub async fn call(
    client: &GmailClient,
    args: CreateLabelArgs,
) -> Result<CreateLabelResponse, McpError> {
    let req = CreateLabelRequest {
        name: args.name,
        label_list_visibility: args.label_list_visibility,
        message_list_visibility: args.message_list_visibility,
    };
    let body =
        serde_json::to_value(&req).map_err(|e| McpError::internal_error(e.to_string(), None))?;
    let raw: Label = client
        .request(reqwest::Method::POST, "labels", &[], Some(body))
        .await?;
    Ok(CreateLabelResponse {
        id: raw.id,
        name: raw.name,
    })
}
