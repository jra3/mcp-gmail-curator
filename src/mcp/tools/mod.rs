// Tool modules — one file per tool.  The tool methods themselves live on
// `GmailMcp` (see `src/mcp/server.rs`) because rmcp's `#[tool(tool_box)]`
// macro requires all tool methods to be in a single impl block on the type
// that implements `ServerHandler`.  Each module here provides the helper
// types and free functions that the server delegates to.

pub mod batch_modify_threads;
pub mod create_filter;
pub mod create_label;
pub mod delete_filter;
pub mod get_thread;
pub mod list_filters;
pub mod list_labels;
pub mod search_threads;
pub mod whoami;
