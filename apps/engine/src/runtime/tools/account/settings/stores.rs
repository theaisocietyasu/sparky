//! SettingsStores: where the settings of a student are, and every way to read or change them.

use std::fmt::Write as _;
use std::sync::Arc;

use crate::core::traits::nudge::NudgeStore;
use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::nudge::{NudgeKind, NudgePrefs, Person};
use crate::core::types::tools::ToolError;

/// What the settings tools read and write. Each part is None when that feature is off.
#[derive(Clone, Default)]
pub struct SettingsStores {
    /// Nudge quiet time and kinds.
    pub nudges: Option<Arc<dyn NudgeStore>>,
    /// Nudge settings of a student who has set none.
    pub nudge_defaults: Option<NudgePrefs>,
    /// Canvas calendar feed links.
    pub canvas: Option<Arc<dyn CanvasFeeds>>,
}

impl SettingsStores {
    /// The accounts a student can link, as named to the model.
    pub(super) fn account_names(&self) -> Vec<&'static str> {
        if self.canvas.is_some() {
            vec!["canvas"]
        } else {
            Vec::new()
        }
    }

    /// Every setting of the caller, one per line.
    pub(super) async fn render(&self, ctx: &RequestContext) -> Result<String, ToolError> {
        let mut text = String::new();
        if let Some(prefs) = self.nudge_prefs(&person(ctx)).await? {
            let _ = writeln!(text, "{}", render_nudges(&prefs));
        }
        if let Some(feeds) = &self.canvas {
            let link = feeds
                .load(&ctx.user_id)
                .await
                .map_err(|error| store_error(error, "read the Canvas link"))?;
            let state = if link.is_some() {
                "linked"
            } else {
                "not linked; the student pastes their Canvas Calendar Feed link in this chat and \
                 it is saved"
            };
            let _ = writeln!(text, "Canvas calendar: {state}.");
        }
        if text.is_empty() {
            return Ok("This student has no settings to show.".to_owned());
        }
        Ok(text.trim_end().to_owned())
    }

    /// Sets the local hours check-ins stay silent between. Equal hours mean no quiet time.
    pub(super) async fn set_quiet_hours(
        &self,
        ctx: &RequestContext,
        start: u8,
        end: u8,
    ) -> Result<String, ToolError> {
        self.change_nudges(ctx, |prefs| {
            prefs.quiet_start = start;
            prefs.quiet_end = end;
        })
        .await
    }

    /// Turns kinds of check-in on or off.
    pub(super) async fn switch_kinds(
        &self,
        ctx: &RequestContext,
        kinds: &[NudgeKind],
        on: bool,
    ) -> Result<String, ToolError> {
        self.change_nudges(ctx, |prefs| {
            prefs.off.retain(|kind| !kinds.contains(kind));
            if !on {
                prefs.off.extend(kinds);
            }
        })
        .await
    }

    /// Changes the nudge settings of the caller and says what they are now.
    async fn change_nudges(
        &self,
        ctx: &RequestContext,
        change: impl FnOnce(&mut NudgePrefs),
    ) -> Result<String, ToolError> {
        let Some(store) = &self.nudges else {
            return Err(ToolError::Failed("check-ins are not on for Sparky".into()));
        };
        let person = person(ctx);
        let mut prefs = self.nudge_prefs(&person).await?.unwrap_or(NudgePrefs {
            quiet_start: 0,
            quiet_end: 0,
            off: Vec::new(),
        });
        change(&mut prefs);
        store
            .set_prefs(&person, &prefs)
            .await
            .map_err(|error| store_error(error, "keep nudge settings"))?;
        Ok(format!("Saved. {}", self.render(ctx).await?))
    }

    /// The nudge settings of a person, or the defaults when they have set none.
    async fn nudge_prefs(&self, person: &Person) -> Result<Option<NudgePrefs>, ToolError> {
        let Some(store) = &self.nudges else {
            return Ok(None);
        };
        let prefs = store
            .prefs(person)
            .await
            .map_err(|error| store_error(error, "read nudge settings"))?;
        Ok(prefs.or_else(|| self.nudge_defaults.clone()))
    }
}

/// The error of an account that cannot be linked or unlinked.
pub(super) fn account_error(stores: &SettingsStores) -> ToolError {
    ToolError::InvalidArguments(format!(
        "account is one of: {}",
        stores.account_names().join(", ")
    ))
}

/// The error of a store that failed. The reason goes to the log, not to the model.
pub(super) fn store_error(error: impl std::fmt::Display, what: &str) -> ToolError {
    tracing::error!(%error, what, "a settings store failed");
    ToolError::Failed(format!(
        "could not {what} right now; say so and offer to try again"
    ))
}

/// The caller, as the nudge store knows them.
fn person(ctx: &RequestContext) -> Person {
    Person {
        tenant: ctx.tenant_id.clone(),
        user: ctx.user_id.clone(),
    }
}

/// The nudge settings on one line.
fn render_nudges(prefs: &NudgePrefs) -> String {
    let quiet = if prefs.quiet_start == prefs.quiet_end {
        "no quiet time".to_owned()
    } else {
        format!(
            "quiet from {}:00 to {}:00",
            prefs.quiet_start, prefs.quiet_end
        )
    };
    let off: Vec<&str> = prefs.off.iter().map(|kind| kind.as_str()).collect();
    let off = if off.is_empty() {
        "none".to_owned()
    } else {
        off.join(", ")
    };
    format!("Check-ins: {quiet}; switched off: {off}.")
}
