//! The one message a turn lives in, edited in place from "working on it" to the answer.

use serenity::all::{Context, MessageId};

use super::destination::Destination;
use crate::render::components::{self, ButtonSpec};

/// The posted message and where it is. Knows nothing about what the text means.
pub(super) struct LiveCard<'a> {
    ctx: &'a Context,
    destination: &'a Destination,
    /// None when the first message could not be posted. The answer is then posted anew.
    id: Option<MessageId>,
}

impl<'a> LiveCard<'a> {
    /// Posts the first text of a turn.
    pub(super) async fn post(ctx: &'a Context, destination: &'a Destination, text: String) -> Self {
        let id = match destination.send(&ctx.http, text, Vec::new(), true).await {
            Ok(message) => Some(message.id),
            Err(error) => {
                tracing::warn!(%error, "could not post the turn message");
                None
            }
        };
        Self {
            ctx,
            destination,
            id,
        }
    }

    /// Whether there is a message to update.
    pub(super) fn is_posted(&self) -> bool {
        self.id.is_some()
    }

    /// Shows progress. A failed edit is only logged, because the next one repaints everything.
    pub(super) async fn update(&self, text: String) {
        let Some(id) = self.id else {
            return;
        };
        if let Err(error) = self.destination.edit(&self.ctx.http, id, text, None).await {
            tracing::warn!(%error, "progress edit failed");
        }
    }

    // an edit can fail (somebody deleted the message). the answer is still worth showing, so then
    // we send it as a new message.
    /// Shows the final messages: the first one on the card with its buttons, the rest after it.
    pub(super) async fn finish(self, messages: Vec<String>, rows: &[Vec<ButtonSpec>]) {
        let mut messages = messages.into_iter();
        let Some(first) = messages.next() else {
            return;
        };
        if let Err(edit_error) = self.replace(first.clone(), rows).await {
            self.post_again(first, rows, &edit_error).await;
        }
        for more in messages {
            if let Err(error) = self
                .destination
                .send(&self.ctx.http, more, Vec::new(), false)
                .await
            {
                tracing::warn!(%error, "continuation message failed");
            }
        }
    }

    async fn replace(&self, text: String, rows: &[Vec<ButtonSpec>]) -> serenity::Result<()> {
        let Some(id) = self.id else {
            return Err(serenity::Error::Other("no turn message"));
        };
        let buttons = components::to_action_rows(rows);
        self.destination
            .edit(&self.ctx.http, id, text, Some(buttons))
            .await?;
        Ok(())
    }

    /// Posts the text as a new message, then takes the stale card away.
    async fn post_again(
        &self,
        text: String,
        rows: &[Vec<ButtonSpec>],
        edit_error: &serenity::Error,
    ) {
        let http = &self.ctx.http;
        let buttons = components::to_action_rows(rows);
        if let Err(error) = self.destination.send(http, text, buttons, true).await {
            tracing::error!(
                %edit_error,
                send_error = %error,
                "the answer could not be shown"
            );
            return;
        }
        if let Some(stale) = self.id
            && let Err(error) = self.destination.delete(http, stale).await
        {
            tracing::warn!(%error, "could not delete the stale turn message");
        }
    }
}
