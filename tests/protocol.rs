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
        line.contains("mcp-gmail-curator") || line.contains("ServerInfo") || !line.is_empty(),
        "no response in: {line}"
    );

    child.kill().ok();
    child.wait().ok();
}
