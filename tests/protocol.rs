//! Spawns the binary in `serve` mode, sends an MCP `initialize` JSON-RPC
//! request over stdio, and asserts a successful response with our server name.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

#[test]
fn initialize_handshake_succeeds() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-gmail-curator"))
        .arg("serve")
        .env("MCP_GMAIL_CURATOR_TEST_EMAIL", "test@example.com")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn binary");

    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);

    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","clientInfo":{"name":"test","version":"0"},"capabilities":{}}}"#;
    writeln!(stdin, "{init}").expect("write initialize");
    stdin.flush().ok();

    let mut line = String::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) > 0 {
            break;
        }
    }

    assert!(line.contains("\"result\""), "unexpected response: {line}");
    assert!(
        line.contains("\"name\":\"mcp-gmail-curator\""),
        "expected server name in response: {line}"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn lists_all_tools() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-gmail-curator"))
        .arg("serve")
        .env("MCP_GMAIL_CURATOR_TEST_EMAIL", "test@example.com")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn binary");

    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);

    // Step 1: send initialize
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","clientInfo":{"name":"test","version":"0"},"capabilities":{}}}"#;
    writeln!(stdin, "{init}").expect("write initialize");
    stdin.flush().ok();

    // Wait for initialize response
    let mut line = String::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) > 0 && line.contains("\"id\":1") {
            break;
        }
    }

    // Step 2: send initialized notification, then tools/list
    let initialized = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    writeln!(stdin, "{initialized}").expect("write initialized");
    let list = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;
    writeln!(stdin, "{list}").expect("write tools/list");
    stdin.flush().ok();

    // Wait for tools/list response (id:2)
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        if std::time::Instant::now() >= deadline {
            panic!("timed out waiting for tools/list response");
        }
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) > 0 && line.contains("\"id\":2") {
            break;
        }
    }

    for tool_name in [
        "whoami",
        "list_labels",
        "search_threads",
        "get_thread",
        "list_filters",
        "create_label",
        "batch_modify_threads",
        "create_filter",
        "delete_filter",
    ] {
        assert!(
            line.contains(&format!("\"{tool_name}\"")),
            "missing {tool_name}: {line}"
        );
    }

    child.kill().ok();
    child.wait().ok();
}
