// Tool modules — one file per tool.  The tool methods themselves live on
// `GmailMcp` (see `src/mcp/server.rs`) because rmcp's `#[tool(tool_box)]`
// macro requires all tool methods to be in a single impl block on the type
// that implements `ServerHandler`.  Each module here provides the helper
// types and free functions that the server delegates to.

pub mod whoami;
