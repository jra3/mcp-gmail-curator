use crate::gmail::client::GmailClient;
use crate::gmail::types::{Filter, FilterList};
use rmcp::Error as McpError;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ListFiltersResponse {
    pub filters: Vec<Filter>,
}

pub async fn call(client: &GmailClient) -> Result<ListFiltersResponse, McpError> {
    let raw: FilterList = client
        .request(reqwest::Method::GET, "settings/filters", &[], None)
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
    Ok(ListFiltersResponse {
        filters: raw.filter.unwrap_or_default(),
    })
}
