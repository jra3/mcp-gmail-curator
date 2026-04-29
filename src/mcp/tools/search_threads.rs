use crate::gmail::client::GmailClient;
use crate::gmail::types::ThreadList;
use rmcp::Error as McpError;
use rmcp::schemars;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchThreadsArgs {
    pub query: String,
    #[serde(default)]
    pub page_size: Option<u32>,
    #[serde(default)]
    pub page_token: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ThreadOut {
    pub id: String,
    pub snippet: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SearchThreadsResponse {
    pub threads: Vec<ThreadOut>,
    pub next_page_token: Option<String>,
}

pub async fn call(
    client: &GmailClient,
    args: SearchThreadsArgs,
) -> Result<SearchThreadsResponse, McpError> {
    let page_size = args.page_size.unwrap_or(20).min(50).to_string();
    let mut q: Vec<(&str, &str)> = vec![("q", &args.query), ("maxResults", &page_size)];
    if let Some(pt) = args.page_token.as_deref() {
        q.push(("pageToken", pt));
    }
    let raw: ThreadList = client
        .request(reqwest::Method::GET, "threads", &q, None)
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
    Ok(SearchThreadsResponse {
        threads: raw
            .threads
            .unwrap_or_default()
            .into_iter()
            .map(|t| ThreadOut {
                id: t.id,
                snippet: t.snippet,
            })
            .collect(),
        next_page_token: raw.next_page_token,
    })
}
