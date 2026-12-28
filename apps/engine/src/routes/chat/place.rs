//! Which conversation a turn lands in, and whether it belongs to the caller.

// which conversation are we in? either the client says it, or we continue the last one in this
// channel, or its a new one. in all three cases we check that its really theirs.

use axum::http::StatusCode;
use uuid::Uuid;

use super::state::ChatState;
use crate::core::traits::conversation::ConversationStore;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::{Parent, home_id};
use crate::core::types::http::chat::ChatRequest;
use crate::core::types::store::StoreError;
use crate::routes::failure::{Failure, NO_SUCH_CONVERSATION};
use crate::routes::home::{branch, opens_topic};

/// Where the client wants its message to go.
pub(super) struct Place {
    /// Continue this conversation.
    conversation_id: Option<Uuid>,
    /// Without an id, continue the newest open one in the channel.
    continue_channel: bool,
    /// Channel the message came from.
    pub channel_id: String,
    /// The message a new conversation is a thread of.
    parent: Option<Parent>,
}

impl From<&ChatRequest> for Place {
    fn from(request: &ChatRequest) -> Self {
        Self {
            conversation_id: request.conversation_id,
            continue_channel: request.continue_channel,
            channel_id: request.channel_id.clone(),
            parent: request.parent,
        }
    }
}

/// The context moved into the conversation the turn continues, or into a new one.
pub(super) async fn open(
    state: &ChatState,
    mut ctx: RequestContext,
    place: &Place,
) -> Result<RequestContext, Failure> {
    if let Some(id) = place.conversation_id {
        ctx = ctx.with_conversation(id);
    }
    let Some(store) = &state.conversations else {
        return Ok(ctx);
    };
    if place.conversation_id.is_none() && place.continue_channel {
        match store.latest(&ctx, &place.channel_id).await {
            Ok(Some(id)) => ctx = ctx.with_conversation(id),
            Ok(None) => {}
            Err(error) => return Err(unavailable(&ctx, &error)),
        }
    }
    match store.ensure(&ctx, &place.channel_id).await {
        Ok(()) => {}
        Err(StoreError::NotOwned) => {
            tracing::warn!(user = %ctx.user_id, "conversation held by another caller");
            return Err(not_found(&ctx));
        }
        Err(error) => return Err(unavailable(&ctx, &error)),
    }
    if place.conversation_id.is_none() {
        link_to_parent(store.as_ref(), &ctx, place.parent.as_ref()).await;
    }
    Ok(ctx)
}

/// Makes a new conversation a thread of the message it came from. A failure leaves it on its own.
async fn link_to_parent(
    store: &dyn ConversationStore,
    ctx: &RequestContext,
    parent: Option<&Parent>,
) {
    let Some(parent) = parent else {
        return;
    };
    if let Err(error) = store.link(ctx, parent).await {
        tracing::warn!(%error, "could not make the conversation a thread");
    }
}

/// A new topic asked in home is answered in a thread off the message that asked it.
/// Any other turn, or a failure to open the thread, keeps the context it was given.
pub(super) async fn thread_for_new_topic(
    state: &ChatState,
    ctx: RequestContext,
    message: &str,
) -> RequestContext {
    let (Some(router), Some(store)) = (&state.home.router, &state.conversations) else {
        return ctx;
    };
    let is_home = ctx.conversation_id == home_id(&ctx.tenant_id, &ctx.user_id);
    if !is_home || !opens_topic(router, store.as_ref(), &ctx, message).await {
        return ctx;
    }
    match branch(store.as_ref(), &ctx, message).await {
        Ok(thread) => thread,
        Err(error) => {
            tracing::warn!(%error, "could not open a thread; answering in home");
            ctx
        }
    }
}

/// Refuses a caller who does not own the conversation, or when the store cannot say.
pub(super) async fn ensure_owner(state: &ChatState, ctx: &RequestContext) -> Result<(), Failure> {
    let Some(store) = &state.conversations else {
        return Ok(());
    };
    match store.owns(ctx).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(not_found(ctx)),
        Err(error) => {
            tracing::error!(%error, "conversation store failed");
            Err(Failure::unavailable(
                ctx.request_id,
                "a store is unavailable",
            ))
        }
    }
}

/// The answer about a conversation that is not theirs.
fn not_found(ctx: &RequestContext) -> Failure {
    Failure::new(StatusCode::NOT_FOUND, ctx.request_id, NO_SUCH_CONVERSATION)
}

/// The answer when the conversation store failed, logged.
fn unavailable(ctx: &RequestContext, error: &StoreError) -> Failure {
    tracing::error!(%error, "conversation store unavailable");
    Failure::unavailable(ctx.request_id, "conversation store unavailable")
}
