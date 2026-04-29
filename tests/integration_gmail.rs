//! Integration tests against a real Gmail test mailbox.
//!
//! Requires:
//!   GMAIL_TEST_REFRESH_TOKEN  - refresh token for a dedicated test mailbox
//!   GMAIL_TEST_EMAIL          - the email associated with that refresh token (default: test@example.com)
//!
//! Run with:  cargo test -- --ignored

use std::sync::Arc;

use mcp_gmail_curator::gmail::client::GmailClient;
use mcp_gmail_curator::gmail::types::LabelList;
use mcp_gmail_curator::oauth::tokens::{MemoryTokenStore, TokenStore};

fn test_email_and_token() -> Option<(String, String)> {
    let token = std::env::var("GMAIL_TEST_REFRESH_TOKEN").ok()?;
    let email = std::env::var("GMAIL_TEST_EMAIL").unwrap_or_else(|_| "test@example.com".into());
    Some((email, token))
}

fn make_client() -> GmailClient {
    let (email, token) = test_email_and_token().expect("test env not set");
    let store = MemoryTokenStore::default();
    store.put_refresh_token(&email, &token).unwrap();
    GmailClient::new(email, Arc::new(store))
}

#[tokio::test]
#[ignore]
async fn lists_labels_against_real_mailbox() {
    let client = make_client();
    let labels: LabelList = client
        .request(reqwest::Method::GET, "labels", &[], None)
        .await
        .expect("list labels");
    assert!(labels
        .labels
        .unwrap_or_default()
        .iter()
        .any(|l| l.name == "INBOX"));
}

#[tokio::test]
#[ignore]
async fn create_and_delete_label_lifecycle() {
    use mcp_gmail_curator::gmail::types::{CreateLabelRequest, Label};

    let client = make_client();
    let name = format!("zz_test_label_{}", uuid::Uuid::new_v4());

    let req = CreateLabelRequest {
        name: name.clone(),
        label_list_visibility: None,
        message_list_visibility: None,
    };
    let created: Label = client
        .request(
            reqwest::Method::POST,
            "labels",
            &[],
            Some(serde_json::to_value(&req).unwrap()),
        )
        .await
        .expect("create label");
    assert_eq!(created.name, name);

    // Cleanup.
    client
        .request_no_body(
            reqwest::Method::DELETE,
            &format!("labels/{}", created.id),
            &[],
            None,
        )
        .await
        .expect("delete label");
}
