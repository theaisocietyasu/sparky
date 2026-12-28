//! SandboxTool: offers a sandbox to the model.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};

use crate::core::config::{SandboxSettings, WASM_RUNTIME};
use crate::core::traits::tools::Tool;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::sandbox::{SandboxError, SandboxOutput, SandboxRequest};
use crate::core::types::tools::{RiskClass, SANDBOX, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::output::structured;

/// What the tool tells the model about itself.
#[derive(Debug, Clone)]
pub struct Wording {
    /// What the tool is for.
    pub description: String,
    /// What the command argument is.
    pub command: String,
    /// What the session argument is.
    pub session: String,
}

impl From<&SandboxSettings> for Wording {
    fn from(config: &SandboxSettings) -> Self {
        let description = if config.runtime == WASM_RUNTIME {
            &config.wasm_description
        } else {
            &config.description
        };
        Self {
            description: description.clone(),
            command: config.command_description.clone(),
            session: config.session_description.clone(),
        }
    }
}

/// Offers the sandbox to the model.
pub struct SandboxTool {
    sandbox: Arc<dyn Sandbox>,
    risk: RiskClass,
    wording: Wording,
}

impl SandboxTool {
    /// Builds the tool. The risk class it declares is what Policy gates it by.
    pub fn new(sandbox: Arc<dyn Sandbox>, risk: RiskClass, wording: Wording) -> Self {
        Self {
            sandbox,
            risk,
            wording,
        }
    }
}

#[async_trait]
impl Tool for SandboxTool {
    fn available(&self) -> bool {
        self.sandbox.enabled()
    }

    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: SANDBOX.to_owned(),
            description: self.wording.description.clone(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "command": { "type": "string", "description": self.wording.command },
                    "session": { "type": "string", "description": self.wording.session }
                },
                "required": ["command"]
            }),
            risk: self.risk,
            private: false,
            // the second command usually needs the file the first one wrote.
            // Sandbox calls within one step run one at a time.
            sequential: true,
            timeout_secs: None,
        }
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let request: SandboxRequest = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let output = self
            .sandbox
            .run(ctx, &request)
            .await
            .map_err(to_tool_error)?;
        Ok(ToolOutput {
            content: render_output(&output),
            data: structured(&output),
            sources: Vec::new(),
        })
    }
}

/// What the model reads: the exit code, then each stream that printed something.
fn render_output(output: &SandboxOutput) -> String {
    let mut text = format!("exit {}", output.exit_code);
    if !output.stdout.trim().is_empty() {
        text.push_str("\nstdout:\n");
        text.push_str(&output.stdout);
    }
    if !output.stderr.trim().is_empty() {
        text.push_str("\nstderr:\n");
        text.push_str(&output.stderr);
    }
    text
}

/// A refusal is the model's mistake to correct, the rest is ours.
fn to_tool_error(error: SandboxError) -> ToolError {
    match error {
        SandboxError::Refused(reason) => ToolError::InvalidArguments(reason),
        SandboxError::Timeout => ToolError::Timeout,
        SandboxError::Runtime(_) => ToolError::Failed(error.to_string()),
    }
}
