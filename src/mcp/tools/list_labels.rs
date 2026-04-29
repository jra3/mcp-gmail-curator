use crate::gmail::client::GmailClient;
use crate::gmail::types::LabelList;
use rmcp::Error as McpError;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct LabelOut {
    pub id: String,
    pub name: String,
    pub r#type: Option<String>,
    pub messages_unread: Option<u64>,
    pub messages_total: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct ListLabelsResponse {
    pub labels: Vec<LabelOut>,
}

pub async fn call(client: &GmailClient) -> Result<ListLabelsResponse, McpError> {
    let raw: LabelList = client
        .request(reqwest::Method::GET, "labels", &[], None)
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
    Ok(ListLabelsResponse {
        labels: raw
            .labels
            .unwrap_or_default()
            .into_iter()
            .map(|l| LabelOut {
                id: l.id,
                name: l.name,
                r#type: l.type_,
                messages_unread: l.messages_unread,
                messages_total: l.messages_total,
            })
            .collect(),
    })
}
