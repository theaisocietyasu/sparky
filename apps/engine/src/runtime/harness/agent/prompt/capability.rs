//! The capabilities section of the prompt: a list of what the model may do, each labelled by kind.

// the model already gets the tool schemas from the api, so why list the tools again in words?
// because this list also says how each one runs and which ones a human has to approve, and the
// schema has no place for that.

use std::fmt::Write as _;

use crate::core::types::tools::SANDBOX;
use crate::core::types::tools::{RiskClass, ToolDefinition};

/// How a capability is carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A built-in tool.
    Tool,
    /// A tool on a remote MCP server.
    Mcp,
    /// A command in an isolated environment.
    Sandbox,
}

impl Kind {
    /// Name this kind is listed under.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tool => "tool",
            Self::Mcp => "mcp",
            Self::Sandbox => "sandbox",
        }
    }
}

/// One thing the model may do.
#[derive(Debug, Clone)]
pub struct Capability {
    /// Name the model calls.
    pub name: String,
    /// How it is carried out.
    pub kind: Kind,
    /// What it does.
    pub description: String,
    /// What it can do to the world.
    pub risk: RiskClass,
}

/// The kind of the tool named name, given the names of the MCP tools.
pub fn kind_of(name: &str, mcp_names: &[String]) -> Kind {
    if name == SANDBOX {
        return Kind::Sandbox;
    }
    if mcp_names.iter().any(|mcp_name| mcp_name == name) {
        return Kind::Mcp;
    }
    Kind::Tool
}

/// Builds the list from the tool definitions the model is offered.
pub fn from_definitions(definitions: &[ToolDefinition], mcp_names: &[String]) -> Vec<Capability> {
    definitions
        .iter()
        .map(|definition| Capability {
            name: definition.name.clone(),
            kind: kind_of(&definition.name, mcp_names),
            description: definition.description.clone(),
            risk: definition.risk,
        })
        .collect()
}

/// Renders the list, or an empty string when nothing is offered. Assembly writes the heading.
pub fn render(capabilities: &[Capability]) -> String {
    if capabilities.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for capability in capabilities {
        let confirmed = if capability.risk >= RiskClass::ExternalWrite {
            " [needs the user to approve it first]"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "- {} ({}){}: {}",
            capability.name,
            capability.kind.as_str(),
            confirmed,
            capability.description.trim()
        );
    }
    out
}
