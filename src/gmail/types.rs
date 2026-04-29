//! JSON shapes for the Gmail REST API endpoints we use.
//!
//! These mirror Google's documented response shapes but only include the fields
//! we actually consume. Keep tight to avoid bit-rot from upstream changes.

use serde::{Deserialize, Serialize};

// --- Threads ---

#[derive(Debug, Deserialize)]
pub struct ThreadList {
    pub threads: Option<Vec<ThreadStub>>,
    #[serde(rename = "nextPageToken")]
    pub next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ThreadStub {
    pub id: String,
    pub snippet: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ThreadFull {
    pub id: String,
    pub messages: Vec<MessageFull>,
}

#[derive(Debug, Deserialize)]
pub struct MessageFull {
    pub id: String,
    #[serde(rename = "threadId")]
    pub thread_id: String,
    #[serde(rename = "labelIds")]
    pub label_ids: Option<Vec<String>>,
    pub payload: Option<MessagePayload>,
    pub snippet: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MessagePayload {
    pub headers: Option<Vec<MessageHeader>>,
    #[serde(rename = "mimeType")]
    pub mime_type: Option<String>,
    pub body: Option<MessageBody>,
    pub parts: Option<Vec<MessagePayload>>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MessageHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MessageBody {
    pub data: Option<String>, // base64url
    pub size: Option<u64>,
    #[serde(rename = "attachmentId")]
    pub attachment_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BatchModifyRequest {
    pub ids: Vec<String>,
    #[serde(rename = "addLabelIds", skip_serializing_if = "Option::is_none")]
    pub add_label_ids: Option<Vec<String>>,
    #[serde(rename = "removeLabelIds", skip_serializing_if = "Option::is_none")]
    pub remove_label_ids: Option<Vec<String>>,
}

// --- Labels ---

#[derive(Debug, Deserialize)]
pub struct LabelList {
    pub labels: Option<Vec<Label>>,
}

#[derive(Debug, Deserialize)]
pub struct Label {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub type_: Option<String>,
    #[serde(rename = "messagesUnread")]
    pub messages_unread: Option<u64>,
    #[serde(rename = "messagesTotal")]
    pub messages_total: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct CreateLabelRequest {
    pub name: String,
    #[serde(
        rename = "labelListVisibility",
        skip_serializing_if = "Option::is_none"
    )]
    pub label_list_visibility: Option<String>,
    #[serde(
        rename = "messageListVisibility",
        skip_serializing_if = "Option::is_none"
    )]
    pub message_list_visibility: Option<String>,
}

// --- Filters ---

#[derive(Debug, Deserialize)]
pub struct FilterList {
    pub filter: Option<Vec<Filter>>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Filter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub criteria: FilterCriteria,
    pub action: FilterAction,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct FilterCriteria {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(rename = "negatedQuery", skip_serializing_if = "Option::is_none")]
    pub negated_query: Option<String>,
    #[serde(rename = "hasAttachment", skip_serializing_if = "Option::is_none")]
    pub has_attachment: Option<bool>,
    #[serde(rename = "size", skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(rename = "sizeComparison", skip_serializing_if = "Option::is_none")]
    pub size_comparison: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct FilterAction {
    #[serde(rename = "addLabelIds", skip_serializing_if = "Option::is_none")]
    pub add_label_ids: Option<Vec<String>>,
    #[serde(rename = "removeLabelIds", skip_serializing_if = "Option::is_none")]
    pub remove_label_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forward: Option<String>,
}

// --- Profile (used for whoami / configure) ---

#[derive(Debug, Deserialize)]
pub struct UserProfile {
    #[serde(rename = "emailAddress")]
    pub email_address: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_round_trip() {
        let f = Filter {
            id: None,
            criteria: FilterCriteria {
                query: Some("from:foo@bar.com".into()),
                ..Default::default()
            },
            action: FilterAction {
                add_label_ids: Some(vec!["Label_X".into()]),
                remove_label_ids: Some(vec!["INBOX".into()]),
                ..Default::default()
            },
        };
        let json = serde_json::to_string(&f).unwrap();
        assert!(json.contains("\"addLabelIds\":[\"Label_X\"]"));
        assert!(!json.contains("\"id\":")); // omitted when None
        let back: Filter = serde_json::from_str(&json).unwrap();
        assert_eq!(
            back.action.add_label_ids.as_deref(),
            Some(&["Label_X".to_string()][..])
        );
    }

    #[test]
    fn label_parses_with_optional_fields() {
        let s = r#"{"id":"L1","name":"foo","type":"user"}"#;
        let l: Label = serde_json::from_str(s).unwrap();
        assert_eq!(l.name, "foo");
        assert!(l.messages_total.is_none());
    }
}
