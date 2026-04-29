use rmcp::schemars;
use rmcp::Error as McpError;
use serde::{Deserialize, Serialize};

use crate::gmail::client::GmailClient;
use crate::gmail::types::{Filter, FilterAction, FilterCriteria};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CreateFilterArgs {
    pub criteria: FilterCriteriaArgs,
    pub action: FilterActionArgs,
}

#[derive(Debug, Deserialize, schemars::JsonSchema, Default)]
pub struct FilterCriteriaArgs {
    pub from: Option<String>,
    pub to: Option<String>,
    pub subject: Option<String>,
    /// Gmail search syntax expression.
    pub query: Option<String>,
    pub negated_query: Option<String>,
    pub has_attachment: Option<bool>,
    pub size: Option<u64>,
    pub size_comparison: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema, Default)]
pub struct FilterActionArgs {
    pub add_label_ids: Option<Vec<String>>,
    pub remove_label_ids: Option<Vec<String>>,
    pub forward: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CreateFilterResponse {
    pub filter: Filter,
}

pub async fn call(
    client: &GmailClient,
    args: CreateFilterArgs,
) -> Result<CreateFilterResponse, McpError> {
    let request = Filter {
        id: None,
        criteria: FilterCriteria {
            from: args.criteria.from,
            to: args.criteria.to,
            subject: args.criteria.subject,
            query: args.criteria.query,
            negated_query: args.criteria.negated_query,
            has_attachment: args.criteria.has_attachment,
            size: args.criteria.size,
            size_comparison: args.criteria.size_comparison,
        },
        action: FilterAction {
            add_label_ids: args.action.add_label_ids,
            remove_label_ids: args.action.remove_label_ids,
            forward: args.action.forward,
        },
    };
    let body = serde_json::to_value(&request)
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
    let raw: Filter = client
        .request(reqwest::Method::POST, "settings/filters", &[], Some(body))
        .await?;
    Ok(CreateFilterResponse { filter: raw })
}
