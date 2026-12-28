//! The two buttons under the forget everything prompt.

use serenity::all::{
    ComponentInteraction, Context, CreateInteractionResponse, EditInteractionResponse,
};

use crate::bot::Handler;
use crate::bot::caller::Caller;
use crate::bot::respond::private_message;
use crate::render::components::CustomId;
use crate::render::reply;

impl Handler {
    // everybody in the channel can see and press a button, thats why the id of the owner is baked
    // into it.
    /// Answers the forget everything prompt. Only the user who asked may press it.
    pub(in crate::bot) async fn on_forget_all(
        &self,
        ctx: &Context,
        press: &ComponentInteraction,
        id: CustomId,
    ) {
        if !id.may_press(press.user.id.get()) {
            refuse(ctx, press).await;
            return;
        }
        if let Err(error) = press.defer(&ctx.http).await {
            tracing::warn!(%error, "defer failed");
            return;
        }
        let text = match (id, press.guild_id) {
            (CustomId::ForgetAll { .. }, Some(guild_id)) => {
                let caller = Caller::from(press);
                match self.send_forget(&caller, guild_id, None).await {
                    Ok(done) => {
                        tracing::info!(user = %caller.user, removed = done.removed, "forgot everything");
                        reply::forgot(done.removed, None)
                    }
                    Err(error) => reply::memory_failure(&error),
                }
            }
            (CustomId::ForgetAll { .. }, None) => reply::SERVER_ONLY.to_owned(),
            _ => "Kept everything.".to_owned(),
        };
        close_prompt(ctx, press, text).await;
    }
}

async fn refuse(ctx: &Context, press: &ComponentInteraction) {
    let refusal = private_message("That button is not yours.");
    if let Err(error) = press
        .create_response(&ctx.http, CreateInteractionResponse::Message(refusal))
        .await
    {
        tracing::warn!(%error, "refusal response failed");
    }
}

/// Writes the outcome over the prompt and takes its buttons away.
async fn close_prompt(ctx: &Context, press: &ComponentInteraction, text: String) {
    let edit = EditInteractionResponse::new()
        .content(text)
        .components(Vec::new());
    if let Err(error) = press.edit_response(&ctx.http, edit).await {
        tracing::warn!(%error, "could not close the forget prompt");
    }
}
