//! settings: shows or changes the settings of the caller.

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

use super::stores::{SettingsStores, account_error};
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::nudge::NudgeKind;
use crate::core::types::tools::{RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::args::parse_args;

/// Name of the settings tool.
const SETTINGS: &str = "settings";

/// Word that stands for every kind of check-in.
const ALL_KINDS: &str = "all";

/// Last hour of a day.
const LAST_HOUR: u8 = 23;

/// The arguments of settings.
#[derive(Debug, Deserialize)]
struct SettingsArgs {
    /// What to do.
    action: String,
    /// Local hour quiet time starts.
    #[serde(default)]
    quiet_start: Option<u8>,
    /// Local hour quiet time ends.
    #[serde(default)]
    quiet_end: Option<u8>,
    /// Nudge kinds to switch off or on.
    #[serde(default)]
    kinds: Vec<String>,
    /// Account to connect.
    #[serde(default)]
    account: Option<String>,
}

/// Reads and changes the caller's settings.
pub struct SettingsTool {
    stores: SettingsStores,
}

impl SettingsTool {
    /// Builds the tool over the stores.
    pub fn new(stores: SettingsStores) -> Self {
        Self { stores }
    }

    /// The steps to link an account, for the model to hand on.
    fn connect(&self, account: Option<&str>) -> Result<String, ToolError> {
        let account = account.unwrap_or_default().trim().to_ascii_lowercase();
        if account != "canvas" || self.stores.canvas.is_none() {
            return Err(account_error(&self.stores));
        }
        Ok(
            "Canvas links by its calendar feed. Ask the student to open Canvas, go to \
             Calendar, choose Calendar Feed at the bottom right, copy the link, and paste \
             it here. It is saved the moment they send it, and you never see it."
                .to_owned(),
        )
    }
}

#[async_trait]
impl Tool for SettingsTool {
    fn definition(&self) -> ToolDefinition {
        let accounts = self.stores.account_names();
        let mut kinds = kind_names();
        kinds.push(ALL_KINDS);
        ToolDefinition {
            name: SETTINGS.to_owned(),
            description: format!(
                "Show or change the student's own Sparky settings, so they never have to open a \
                 settings page. Actions: show; quiet_hours with quiet_start and quiet_end, local \
                 hours 0 to 23, when check-ins stay silent; nudges_off or nudges_on with kinds; \
                 connect with account ({}), which gives the steps to hand them. \
                 Examples: no check-ins after 10pm is quiet_hours 22 to 8; stop the morning \
                 brief is nudges_off with kinds brief.",
                accounts.join(", ")
            ),
            parameters: json!({
                "type": "object",
                "properties": {
                    "action": {"type": "string", "enum": ["show", "quiet_hours", "nudges_off", "nudges_on", "connect"]},
                    "quiet_start": {"type": "integer", "minimum": 0, "maximum": LAST_HOUR},
                    "quiet_end": {"type": "integer", "minimum": 0, "maximum": LAST_HOUR},
                    "kinds": {"type": "array", "items": {"type": "string", "enum": kinds}},
                    "account": {"type": "string", "enum": accounts}
                },
                "required": ["action"]
            }),
            risk: RiskClass::PrepareWrite,
            private: true,
            sequential: true,
            timeout_secs: None,
        }
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: SettingsArgs = parse_args(args)?;
        let stores = &self.stores;
        let content = match args.action.as_str() {
            "show" => stores.render(ctx).await?,
            "quiet_hours" => {
                let (start, end) = quiet_hours(&args)?;
                stores.set_quiet_hours(ctx, start, end).await?
            }
            "nudges_off" => {
                stores
                    .switch_kinds(ctx, &nudge_kinds(&args)?, false)
                    .await?
            }
            "nudges_on" => stores.switch_kinds(ctx, &nudge_kinds(&args)?, true).await?,
            "connect" => self.connect(args.account.as_deref())?,
            other => {
                return Err(ToolError::InvalidArguments(format!(
                    "{other} is not an action; use show, quiet_hours, nudges_off, nudges_on or connect"
                )));
            }
        };
        Ok(ToolOutput::text(content))
    }
}

/// The two local hours quiet_hours needs.
fn quiet_hours(args: &SettingsArgs) -> Result<(u8, u8), ToolError> {
    let (Some(start), Some(end)) = (args.quiet_start, args.quiet_end) else {
        return Err(ToolError::InvalidArguments(
            "quiet_hours needs quiet_start and quiet_end, local hours 0 to 23; equal hours mean \
             no quiet time"
                .into(),
        ));
    };
    if start > LAST_HOUR || end > LAST_HOUR {
        return Err(ToolError::InvalidArguments("hours are 0 to 23".into()));
    }
    Ok((start, end))
}

/// The kinds the model named. all stands for every one.
fn nudge_kinds(args: &SettingsArgs) -> Result<Vec<NudgeKind>, ToolError> {
    let mut kinds = Vec::new();
    for word in &args.kinds {
        let name = word.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        if name == ALL_KINDS {
            kinds.extend(NudgeKind::ALL);
        } else if let Some(kind) = NudgeKind::parse(&name) {
            kinds.push(kind);
        } else {
            return Err(ToolError::InvalidArguments(format!(
                "{word} is not a check-in kind; use all or some of: {}",
                kind_names().join(", ")
            )));
        }
    }
    if kinds.is_empty() {
        return Err(ToolError::InvalidArguments(format!(
            "kinds is empty; use all or some of: {}",
            kind_names().join(", ")
        )));
    }
    Ok(kinds)
}

/// The kinds of check-in, as named to the model.
fn kind_names() -> Vec<&'static str> {
    NudgeKind::ALL.iter().map(|kind| kind.as_str()).collect()
}
