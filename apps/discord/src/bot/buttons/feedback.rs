//! Helpful and Not helpful on an answer: recorded as a product event with the request id.

use serenity::all::{ComponentInteraction, Context, CreateInteractionResponse};
use uuid::Uuid;

use crate::bot::Handler;
use crate::bot::caller::Caller;
use crate::bot::respond::private_message;

impl Handler {
    /// Records the rating of the user who asked, and tells only them it was noted.
    pub(in crate::bot) async fn on_feedback(
        &self,
        ctx: &Context,
        press: &ComponentInteraction,
        helpful: bool,
        request_id: Uuid,
        asker: u64,
    ) {
        let text = if press.user.id.get() == asker {
            self.record(
                Caller::from(press)
                    .event("discord_feedback")
                    .with("request_id", request_id.to_string())
                    .with("helpful", helpful),
            );
            tracing::info!(%request_id, helpful, "answer rated");
            "Thanks, noted."
        } else {
            "Only the person who asked can rate this answer."
        };
        let thanks = private_message(text);
        if let Err(error) = press
            .create_response(&ctx.http, CreateInteractionResponse::Message(thanks))
            .await
        {
            tracing::warn!(%error, "feedback response failed");
        }
    }
}
