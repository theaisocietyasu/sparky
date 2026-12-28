//! The /reset command: a fresh start in this channel.

use serenity::all::{CommandInteraction, Context};
use tracing::Instrument;

use crate::bot::Handler;
use crate::bot::caller::Caller;
use crate::bot::respond::{defer_private, fill_private, tell};
use crate::core::types::ResetRequest;
use crate::render::reply;

impl Handler {
    /// Ends the conversation of the caller in this channel or thread.
    pub(in crate::bot) async fn reset(&self, ctx: &Context, command: &CommandInteraction) {
        let Some(guild_id) = command.guild_id else {
            tell(ctx, command, reply::SERVER_ONLY).await;
            return;
        };
        if !defer_private(ctx, command).await {
            return;
        }
        let caller = Caller::from(command);
        let request = ResetRequest {
            user: caller.user.to_string(),
            tenant: guild_id.to_string(),
            channel: caller.channel.to_string(),
        };
        let span = tracing::info_span!(
            "discord.reset",
            "discord.command" = "reset",
            "user.id" = %caller.user,
        );
        let text = match self.engine.reset(&request).instrument(span).await {
            Ok(done) => {
                tracing::info!(user = %caller.user, ended = done.ended, "conversation reset");
                self.record(caller.event("discord_reset").with("ended", done.ended));
                "Fresh start. Ask away.".to_owned()
            }
            Err(error) => {
                tracing::error!(%error, user = %caller.user, "reset failed");
                self.record(caller.failure_event("reset", &error));
                reply::failure(&error)
            }
        };
        fill_private(ctx, command, vec![text]).await;
    }
}
