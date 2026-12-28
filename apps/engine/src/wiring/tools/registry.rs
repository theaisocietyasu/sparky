//! The set being built: every tool goes in here, and one switched off in the config stays out.

use std::sync::Arc;

use crate::core::traits::tools::Tool;
use crate::core::traits::tools::upcoming::UpcomingSource;
use crate::runtime::harness::tools::ToolSet;
use crate::runtime::tools::Built;

/// The tools registered so far, and what the agent has to know about them.
pub(crate) struct Registry {
    /// Every tool the model may call.
    pub tools: ToolSet,
    /// Names of the tools that live on another server.
    pub remote_names: Vec<String>,
    /// Sources the upcoming tool and the nudges read.
    pub sources: Vec<Arc<dyn UpcomingSource>>,
    /// Names that are never registered.
    disabled: Vec<String>,
}

impl Registry {
    /// An empty registry that will refuse the disabled names.
    pub(super) fn new(disabled: &[String]) -> Self {
        Self {
            tools: ToolSet::new(),
            remote_names: Vec::new(),
            sources: Vec::new(),
            disabled: disabled.to_vec(),
        }
    }

    /// Adds one tool, unless it is disabled. Says whether it was added.
    pub(super) fn add(&mut self, tool: Arc<dyn Tool>) -> bool {
        let name = tool.definition().name;
        if self.is_disabled(&name) {
            return false;
        }
        self.tools.insert(tool);
        true
    }

    /// Adds the tools and upcoming sources of one integration, and logs how many tools went in.
    pub(super) fn add_built(&mut self, integration: &str, built: Built) {
        let mut count = 0;
        for tool in built.tools {
            if self.add(tool) {
                count += 1;
            }
        }
        for source in built.upcoming {
            if !self.is_disabled(source.tool()) {
                self.sources.push(source);
            }
        }
        tracing::info!(integration, count, "tools registered");
    }

    /// Adds the tools another server offers, and logs how many went in.
    pub(super) fn add_remote(&mut self, server: &str, url: &str, remote: Vec<Arc<dyn Tool>>) {
        let mut count = 0;
        for tool in remote {
            let name = tool.definition().name;
            if self.add(tool) {
                self.remote_names.push(name);
                count += 1;
            }
        }
        tracing::info!(server, url, count, "mcp tools registered");
    }

    /// Whether the config switched this name off.
    fn is_disabled(&self, name: &str) -> bool {
        self.disabled.iter().any(|disabled| disabled == name)
    }
}
