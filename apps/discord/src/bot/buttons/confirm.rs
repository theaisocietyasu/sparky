//! The approval buttons on a turn message.

// the yes and no buttons. the bot doesnt decide anything here, it passes on who pressed and the
// token, and the engine checks if that person is allowed to answer.

use serenity::all::{ComponentInteraction, Context, CreateInteractionResponseFollowup};
use tracing::Instrument;
use tracing::field::Empty;
use uuid::Uuid;

use crate::access::route;
use crate::bot::caller::Caller;
use crate::bot::respond::fill;
use crate::bot::{Handler, span_text};
use crate::core::types::ConfirmRequest;
use crate::render::card;
use crate::render::components::{self, Action};
use crate::render::reply;

impl Handler {
    /// Answers a pressed approval button; card updates only if the engine accepts the presser.
    pub(in crate::bot) async fn on_confirm(
        &self,
        ctx: &Context,
        press: &ComponentInteraction,
        action: Action,
        token: Uuid,
        conversation_id: Uuid,
    ) {
        if let Err(error) = press.defer(&ctx.http).await {
            tracing::warn!(%error, "defer failed");
            return;
        }
        let Some(guild_id) = press.guild_id else {
            tracing::warn!(user = %press.user.id, "approval pressed outside a guild");
            return;
        };
        let caller = Caller::from(press);
        let approve = action == Action::Approve;
        let (visibility, ephemeral) = route::press_visibility(press.message.flags);
        let request = ConfirmRequest {
            token,
            approve,
            user_id: caller.user.to_string(),
            tenant_id: guild_id.to_string(),
            conversation_id,
            visibility,
        };
        let span = tracing::info_span!(
            "discord.confirm",
            "discord.command" = "confirm",
            "user.id" = %caller.user,
            "session.id" = %conversation_id,
            "sparky.approved" = approve,
            "sparky.visibility" = ?visibility,
            "sparky.output" = Empty,
        );
        let answered = self.engine.confirm(&request).instrument(span.clone()).await;
        let response = match answered {
            Ok(response) => {
                span.record("sparky.output", span_text(&response.text).as_str());
                self.record(
                    caller
                        .event("discord_confirm")
                        .with("$session_id", conversation_id.to_string())
                        .with("conversation_id", conversation_id.to_string())
                        .with("approved", approve)
                        .with("status", response.status.as_str()),
                );
                response
            }
            Err(error) => {
                tracing::warn!(%error, user = %caller.user, "confirm refused or failed");
                self.record(caller.failure_event("confirm", &error));
                tell_presser(ctx, press, reply::confirm_failure(&error)).await;
                return;
            }
        };
        let messages = card::resumed(
            &press.message.content,
            approve,
            &response,
            self.max_message_chars,
        );
        let rows = components::to_action_rows(&components::rows_for(&response));
        fill(ctx, &press.token, messages, Some(rows), ephemeral).await;
    }
}

/// Sends the presser a line only they see.
async fn tell_presser(ctx: &Context, press: &ComponentInteraction, text: String) {
    let followup = CreateInteractionResponseFollowup::new()
        .content(text)
        .ephemeral(true);
    if let Err(error) = press.create_followup(&ctx.http, followup).await {
        tracing::warn!(%error, "presser followup failed");
    }
}
