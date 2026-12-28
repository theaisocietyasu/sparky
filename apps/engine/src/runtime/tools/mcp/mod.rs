//! MCP servers as tools, each gated by Policy through a RiskClass.

// mcp = tools that live on another server. we ask it "what can you do", get a list of names and
// schemas, and wrap each one so the agent cant tell the difference to a built in tool.
//
// session    opens the connection and asks for the list
// server     any mcp server from the config, risk comes from the config or the tool name
// platform   our own platform server, risk comes from the server itself
// risk       how a tool gets its RiskClass
// schema     trims what the model has to read
// fill       the arguments we write ourselves, never the model
// tool       one wrapped remote tool, this is what the agent calls

pub mod fill;
mod limits;
pub mod platform;
pub mod risk;
pub mod schema;
mod server;
mod session;
pub mod tool;

pub use limits::McpLimits;
pub use platform::{PlatformServer, connect_platform};
pub use server::connect;
