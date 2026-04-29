use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use crate::gmail::client::GmailClient;
use crate::gmail::types::{MessageHeader, MessagePayload, ThreadFull};
use rmcp::Error as McpError;
use rmcp::schemars;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetThreadArgs {
    pub thread_id: String,
    #[serde(default)]
    pub format: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GetThreadResponse {
    pub id: String,
    pub messages: Vec<MessageOut>,
}

#[derive(Debug, Serialize)]
pub struct MessageOut {
    pub id: String,
    pub label_ids: Vec<String>,
    pub snippet: String,
    pub headers: Vec<HeaderOut>,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct HeaderOut {
    pub name: String,
    pub value: String,
}

pub async fn call(client: &GmailClient, args: GetThreadArgs) -> Result<GetThreadResponse, McpError> {
    let path = format!("threads/{}", args.thread_id);
    let format_param = args.format.as_deref().unwrap_or("full");
    let q: Vec<(&str, &str)> = vec![("format", format_param)];
    let raw: ThreadFull = client
        .request(reqwest::Method::GET, &path, &q, None)
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;

    let messages = raw
        .messages
        .into_iter()
        .map(|m| {
            let payload = m.payload;
            let (body_text, body_html) = extract_bodies(payload.as_ref());
            MessageOut {
                id: m.id,
                label_ids: m.label_ids.unwrap_or_default(),
                snippet: m.snippet.unwrap_or_default(),
                headers: payload
                    .as_ref()
                    .and_then(|p| p.headers.clone())
                    .unwrap_or_default()
                    .into_iter()
                    .map(|h: MessageHeader| HeaderOut {
                        name: h.name,
                        value: h.value,
                    })
                    .collect(),
                body_text,
                body_html,
            }
        })
        .collect();

    Ok(GetThreadResponse { id: raw.id, messages })
}

fn extract_bodies(payload: Option<&MessagePayload>) -> (Option<String>, Option<String>) {
    let mut text = None;
    let mut html = None;
    let Some(p) = payload else {
        return (text, html);
    };
    walk(p, &mut text, &mut html);
    (text, html)
}

fn walk(p: &MessagePayload, text: &mut Option<String>, html: &mut Option<String>) {
    let mime = p.mime_type.as_deref().unwrap_or("");
    if let Some(body) = &p.body {
        if let Some(data) = &body.data {
            if let Ok(decoded) = URL_SAFE_NO_PAD.decode(data) {
                let s = String::from_utf8_lossy(&decoded).to_string();
                if mime.starts_with("text/plain") && text.is_none() {
                    *text = Some(s);
                } else if mime.starts_with("text/html") && html.is_none() {
                    *html = Some(s);
                }
            }
        }
    }
    if let Some(parts) = &p.parts {
        for part in parts {
            walk(part, text, html);
        }
    }
}
