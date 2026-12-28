//! Fill: the arguments the engine writes into a platform call, so the model never has to.

use serde_json::{Map, Value};

use super::schema::take_property;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::Visibility;
use crate::core::types::tools::ToolError;

/// Argument a platform tool that is hard to undo needs before it runs.
const CONFIRM_ARG: &str = "confirm";

/// Argument that names the member whose account a private platform tool reads.
const MEMBER_ARG: &str = "discord_id";

// some arguments are not the models business. "discord_id" says who is asking, and if the model
// could fill that in, a student could talk it into being somebody else. so the model never sees
// them and the engine writes the real value.
/// What a platform tool adds to the arguments of the model, and where it refuses to run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fill {
    /// Sends confirm=true. Policy confirmed the call with the member before it reached the tool.
    pub confirm: bool,
    /// Sends the caller as discord_id.
    pub member: bool,
    /// Refuses outside a direct message.
    pub private: bool,
}

impl Fill {
    /// Takes the arguments the engine writes out of the schema, so the model never sees them.
    pub fn take_from(schema: &mut Map<String, Value>, private: bool) -> Self {
        Self {
            confirm: take_property(schema, CONFIRM_ARG),
            // A public tool keeps discord_id: there it names whom the question is about.
            member: private && take_property(schema, MEMBER_ARG),
            private,
        }
    }

    /// The arguments sent to the server: those of the model with confirm and discord_id set.
    pub fn arguments(
        self,
        ctx: &RequestContext,
        args: Value,
    ) -> Result<Option<Map<String, Value>>, ToolError> {
        if self.private && ctx.visibility != Visibility::Private {
            return Err(ToolError::Failed(
                "This reads the member's own account, so it is available only in a direct \
                 message with me, not in a server."
                    .into(),
            ));
        }
        let mut arguments = match args {
            Value::Object(map) => Some(map),
            Value::Null => None,
            other => {
                return Err(ToolError::InvalidArguments(format!(
                    "expected an object, got {other}"
                )));
            }
        };
        if self.confirm {
            arguments
                .get_or_insert_with(Map::new)
                .insert(CONFIRM_ARG.to_owned(), Value::Bool(true));
        }
        if self.member {
            // The caller replaces any member the model named.
            arguments
                .get_or_insert_with(Map::new)
                .insert(MEMBER_ARG.to_owned(), Value::String(ctx.user_id.clone()));
        }
        Ok(arguments)
    }
}
