//! Replies to an interaction: an immediate private line, a deferral, and its fill.

// discord wants an answer to a slash command within 3 seconds or it shows "the application did
// not respond". we are never that fast. so we say "one moment" right away (thats the defer) and
// fill in the real text later.

use serenity::all::{
    CommandInteraction, Context, CreateActionRow, CreateInteractionResponse,
    CreateInteractionResponseFollowup, CreateInteractionResponseMessage, EditInteractionResponse,
};
use serenity::builder::Builder;

/// A message only the caller sees.
pub(super) fn private_message(text: impl Into<String>) -> CreateInteractionResponseMessage {
    CreateInteractionResponseMessage::new()
        .content(text)
        .ephemeral(true)
}

/// Answers a command at once with a line only the caller sees.
pub(super) async fn tell(ctx: &Context, command: &CommandInteraction, text: impl Into<String>) {
    let message = private_message(text);
    if let Err(error) = command
        .create_response(&ctx.http, CreateInteractionResponse::Message(message))
        .await
    {
        tracing::warn!(%error, "ephemeral response failed");
    }
}

/// Defers a command so only the caller sees the reply. False when Discord refused.
pub(super) async fn defer_private(ctx: &Context, command: &CommandInteraction) -> bool {
    match command.defer_ephemeral(&ctx.http).await {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(%error, "defer failed");
            false
        }
    }
}

/// Fills a deferred private response: first message in place, rest as private followups.
pub(super) async fn fill_private(
    ctx: &Context,
    command: &CommandInteraction,
    messages: Vec<String>,
) {
    fill(ctx, &command.token, messages, None, true).await;
}

/// Fills the deferred response of the interaction with token: the first message edits it,
/// with components when given, and the rest follow up.
pub(super) async fn fill(
    ctx: &Context,
    token: &str,
    messages: Vec<String>,
    components: Option<Vec<CreateActionRow>>,
    ephemeral: bool,
) {
    let mut messages = messages.into_iter();
    let mut edit = EditInteractionResponse::new().content(messages.next().unwrap_or_default());
    if let Some(rows) = components {
        edit = edit.components(rows);
    }
    if let Err(error) = edit.execute(&ctx.http, token).await {
        tracing::warn!(%error, "response edit failed");
    }
    for more in messages {
        let followup = CreateInteractionResponseFollowup::new()
            .content(more)
            .ephemeral(ephemeral);
        if let Err(error) = followup.execute(&ctx.http, (None, token)).await {
            tracing::warn!(%error, "followup failed");
        }
    }
}
