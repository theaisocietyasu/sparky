//! The /forget command: one memory by its number, or a prompt before erasing all of them.

use serenity::all::{CommandInteraction, Context, CreateInteractionResponse, GuildId};
use tracing::Instrument;

use super::{WHICH, find_option};
use crate::bot::Handler;
use crate::bot::caller::Caller;
use crate::bot::respond::{defer_private, fill_private, private_message, tell};
use crate::core::types::{EngineError, ForgetRequest, ForgetResponse};
use crate::render::components;
use crate::render::reply;

/// Asked before erasing everything.
const FORGET_ALL_PROMPT: &str = "Forget everything I remember about you? This cannot be undone.";

/// What the which option of /forget asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Which {
    /// Every memory.
    All,
    /// The memory with this number in /memories.
    One(usize),
    /// Neither a number nor all.
    Unclear,
}

/// Reads the which option: a number from 1, or all.
pub fn parse_which(text: &str) -> Which {
    let text = text.trim().trim_start_matches('#');
    if text.eq_ignore_ascii_case("all") {
        return Which::All;
    }
    match text.parse::<usize>() {
        Ok(number) if number > 0 => Which::One(number),
        _ => Which::Unclear,
    }
}

impl Handler {
    /// Forgets one memory by its number, or asks before forgetting every memory.
    pub(in crate::bot) async fn forget(&self, ctx: &Context, command: &CommandInteraction) {
        let Some(guild_id) = command.guild_id else {
            tell(ctx, command, reply::SERVER_ONLY).await;
            return;
        };
        let which = find_option(command, WHICH).unwrap_or_default();
        match parse_which(&which) {
            Which::All => ask_before_forgetting_all(ctx, command).await,
            Which::Unclear => {
                tell(ctx, command, "Give a number from /memories, or all.").await;
            }
            Which::One(number) => self.forget_one(ctx, command, guild_id, number).await,
        }
    }

    async fn forget_one(
        &self,
        ctx: &Context,
        command: &CommandInteraction,
        guild_id: GuildId,
        number: usize,
    ) {
        if !defer_private(ctx, command).await {
            return;
        }
        let caller = Caller::from(command);
        let text = match self.send_forget(&caller, guild_id, Some(number)).await {
            Ok(done) => {
                tracing::info!(user = %caller.user, removed = done.removed, "forgot one memory");
                reply::forgot(done.removed, Some(number))
            }
            Err(error) => reply::forget_failure(&error, number),
        };
        fill_private(ctx, command, vec![text]).await;
    }

    // the command and the button both end up here. without a number the engine erases everything.
    /// Asks the engine to forget one memory, or all of them, and records how it went.
    pub(in crate::bot) async fn send_forget(
        &self,
        caller: &Caller,
        guild_id: GuildId,
        number: Option<usize>,
    ) -> Result<ForgetResponse, EngineError> {
        let everything = number.is_none();
        let request = ForgetRequest {
            user_id: caller.user.to_string(),
            tenant_id: guild_id.to_string(),
            number,
        };
        let span = tracing::info_span!(
            "discord.forget",
            "discord.command" = "forget",
            "user.id" = %caller.user,
            "sparky.everything" = everything,
        );
        let outcome = self.engine.forget(&request).instrument(span).await;
        match &outcome {
            Ok(done) => self.record(
                caller
                    .event("discord_forget")
                    .with("removed", done.removed)
                    .with("everything", everything),
            ),
            Err(error) => {
                tracing::warn!(%error, user = %caller.user, "forget failed");
                self.record(caller.failure_event("forget", error));
            }
        }
        outcome
    }
}

/// Shows the prompt with its two buttons, to the caller only.
async fn ask_before_forgetting_all(ctx: &Context, command: &CommandInteraction) {
    let rows = components::forget_rows(command.user.id.get());
    let prompt = private_message(FORGET_ALL_PROMPT).components(components::to_action_rows(&rows));
    if let Err(error) = command
        .create_response(&ctx.http, CreateInteractionResponse::Message(prompt))
        .await
    {
        tracing::warn!(%error, "forget prompt failed");
    }
}
