//! disconnect: unlinks one of the caller's accounts.

use async_trait::async_trait;
use serde_json::{Value, json};

use super::stores::{SettingsStores, account_error, store_error};
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::{RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::args::find_text;

/// Name of the tool that unlinks an account.
const DISCONNECT: &str = "disconnect";

/// Unlinks one of the caller's accounts.
pub struct DisconnectTool {
    stores: SettingsStores,
}

impl DisconnectTool {
    /// Builds the tool over the stores.
    pub fn new(stores: SettingsStores) -> Self {
        Self { stores }
    }
}

#[async_trait]
impl Tool for DisconnectTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: DISCONNECT.to_owned(),
            description:
                "Unlink one of the student's accounts when they ask. Sparky stops reading \
                          it until they link it again. The student approves it with a button."
                    .to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {"account": {"type": "string", "enum": self.stores.account_names()}},
                "required": ["account"]
            }),
            risk: RiskClass::Destructive,
            private: true,
            sequential: true,
            timeout_secs: None,
        }
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let account = find_text(&args, "account")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let Some(feeds) = &self.stores.canvas else {
            return Err(account_error(&self.stores));
        };
        if account != "canvas" {
            return Err(account_error(&self.stores));
        }
        let removed = feeds
            .delete(&ctx.user_id)
            .await
            .map_err(|error| store_error(error, "unlink Canvas"))?;
        Ok(ToolOutput::text(if removed {
            format!("Unlinked {account}.")
        } else {
            format!("{account} was not linked.")
        }))
    }
}
