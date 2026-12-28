//! The /memories command: what Sparky remembers about you.

use serenity::all::{CommandInteraction, Context};
use tracing::Instrument;

use crate::bot::Handler;
use crate::bot::caller::Caller;
use crate::bot::respond::{defer_private, fill_private, tell};
use crate::core::types::MemoryRequest;
use crate::render::reply;

impl Handler {
    /// Lists what the engine remembers about the caller, numbered.
    pub(in crate::bot) async fn memories(&self, ctx: &Context, command: &CommandInteraction) {
        let Some(guild_id) = command.guild_id else {
            tell(ctx, command, reply::SERVER_ONLY).await;
            return;
        };
        if !defer_private(ctx, command).await {
            return;
        }
        let caller = Caller::from(command);
        let request = MemoryRequest {
            user_id: caller.user.to_string(),
            tenant_id: guild_id.to_string(),
        };
        let span = tracing::info_span!(
            "discord.memories",
            "discord.command" = "memories",
            "user.id" = %caller.user,
        );
        let messages = match self.engine.memories(&request).instrument(span).await {
            Ok(list) => {
                let count = list.memories.len();
                tracing::info!(user = %caller.user, memories = count, "memories listed");
                self.record(caller.event("discord_memory").with("memories", count));
                reply::render_memories(&list, self.max_message_chars)
            }
            Err(error) => {
                tracing::warn!(%error, user = %caller.user, "memory list failed");
                self.record(caller.failure_event("memory", &error));
                vec![reply::memory_failure(&error)]
            }
        };
        fill_private(ctx, command, messages).await;
    }
}
