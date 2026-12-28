//! Built-in tools and MCP-backed tools. Each declares a RiskClass.

// a tool is a name, a description and a function the model may call. where to look:
//
// knowledge   reads what anybody may read: search, papers, wikipedia, web pages
// account     the students own things: canvas, memories, reminders, chats, settings, upcoming
// sandbox     runs a command somewhere it cant hurt anybody
// mcp         tools that live on another server
// calculate   math and dates
//
// the rest is shared by them: args reads what the model sent, text cuts what we send back, window
// is the "next n days" part, http and files talk to the network.

pub mod account;
pub mod calculate;
pub mod files;
pub mod knowledge;
pub mod mcp;
pub mod sandbox;
pub mod window;

mod args;
mod built;
mod http;
mod output;
mod text;

pub use built::Built;
