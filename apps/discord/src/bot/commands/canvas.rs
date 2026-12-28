//! The /canvas command: a private form takes the Calendar Feed link; unlink removes it.

// why a form and not "just send me the link"? a slash command with the link in it could end up in
// the channel. a form is only between you and the bot.

use serenity::all::{
    ActionRowComponent, CommandInteraction, Context, CreateActionRow, CreateInputText,
    CreateInteractionResponse, CreateModal, InputTextStyle, ModalInteraction, ResolvedValue,
};
use tracing::Instrument;

use super::{CANVAS_FORM, CANVAS_UNLINK};
use crate::bot::Handler;
use crate::bot::caller::Caller;
use crate::bot::respond::{defer_private, fill, fill_private};
use crate::core::types::{EngineError, RemoveFeedRequest, SaveFeedRequest};

/// Longest link the form accepts, as the engine does.
const MAX_LINK_CHARS: u16 = 512;

/// Where the student finds the link.
const WHERE: &str =
    "In Canvas, open Calendar, then Calendar Feed at the bottom right, and copy the link.";

/// Said when the engine cannot keep links right now.
const UNAVAILABLE: &str = "Canvas linking is not available right now.";

/// Said once the link is kept.
const LINKED: &str = "Canvas is linked. Send me a direct message and ask what is due. I read your \
                      calendar only when you ask and keep none of it. Send /canvas unlink to \
                      remove it.";

impl Handler {
    /// Opens the link form, or removes the link, by subcommand.
    pub(in crate::bot) async fn canvas(&self, ctx: &Context, command: &CommandInteraction) {
        let unlink = command.data.options().into_iter().any(|option| {
            option.name == CANVAS_UNLINK && matches!(option.value, ResolvedValue::SubCommand(_))
        });
        if unlink {
            self.unlink_canvas(ctx, command).await;
        } else {
            open_form(ctx, command).await;
        }
    }

    /// Sends the link from the form to the engine and tells the caller the result.
    pub(in crate::bot) async fn on_canvas_form(&self, ctx: &Context, form: &ModalInteraction) {
        if let Err(error) = form.defer_ephemeral(&ctx.http).await {
            tracing::warn!(%error, "defer failed");
            return;
        }
        let caller = Caller::from(form);
        let request = SaveFeedRequest {
            user: caller.user.to_string(),
            link: read_link(form),
        };
        let span = tracing::info_span!(
            "discord.canvas_link",
            "discord.command" = "canvas",
            "user.id" = %caller.user,
        );
        let text = match self
            .engine
            .save_canvas_feed(&request)
            .instrument(span)
            .await
        {
            Ok(done) if done.saved => {
                tracing::info!(user = %caller.user, "canvas feed linked");
                self.record(caller.event("discord_canvas_link").with("linked", true));
                LINKED.to_owned()
            }
            Err(EngineError::Status { status: 422, body }) => {
                format!("That link was not accepted: {body}. {WHERE}")
            }
            Ok(_) => UNAVAILABLE.to_owned(),
            Err(error) => {
                tracing::warn!(%error, user = %caller.user, "canvas link failed");
                self.record(caller.failure_event("canvas_link", &error));
                UNAVAILABLE.to_owned()
            }
        };
        fill(ctx, &form.token, vec![text], None, true).await;
    }

    /// Removes the caller's feed link.
    async fn unlink_canvas(&self, ctx: &Context, command: &CommandInteraction) {
        if !defer_private(ctx, command).await {
            return;
        }
        let caller = Caller::from(command);
        let request = RemoveFeedRequest {
            user: caller.user.to_string(),
        };
        let span = tracing::info_span!(
            "discord.canvas_unlink",
            "discord.command" = "canvas",
            "user.id" = %caller.user,
        );
        let outcome = self
            .engine
            .remove_canvas_feed(&request)
            .instrument(span)
            .await;
        let text = match outcome {
            Ok(done) => {
                self.record(
                    caller
                        .event("discord_canvas_unlink")
                        .with("removed", done.removed),
                );
                if done.removed {
                    "Your Canvas calendar is unlinked."
                } else {
                    "You had no Canvas calendar linked."
                }
            }
            Err(error) => {
                tracing::warn!(%error, user = %caller.user, "canvas unlink failed");
                self.record(caller.failure_event("canvas_unlink", &error));
                "Could not unlink Canvas right now."
            }
        };
        fill_private(ctx, command, vec![text.to_owned()]).await;
    }
}

/// Opens the private form with one field for the link.
async fn open_form(ctx: &Context, command: &CommandInteraction) {
    let field = CreateInputText::new(InputTextStyle::Short, "Calendar Feed link", CANVAS_FORM)
        .placeholder("https://canvas.asu.edu/feeds/calendars/user_....ics")
        .max_length(MAX_LINK_CHARS)
        .required(true);
    let form = CreateModal::new(CANVAS_FORM, "Link your Canvas calendar")
        .components(vec![CreateActionRow::InputText(field)]);
    if let Err(error) = command
        .create_response(&ctx.http, CreateInteractionResponse::Modal(form))
        .await
    {
        tracing::warn!(%error, "canvas form failed to open");
    }
}

/// The link typed into the form, empty when the field came back without one.
fn read_link(form: &ModalInteraction) -> String {
    form.data
        .components
        .iter()
        .flat_map(|row| row.components.iter())
        .find_map(|component| match component {
            ActionRowComponent::InputText(input) if input.custom_id == CANVAS_FORM => {
                input.value.clone()
            }
            _ => None,
        })
        .unwrap_or_default()
}
