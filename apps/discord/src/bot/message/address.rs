//! Messages addressed to the bot: a mention in a channel, a reply in a thread, or a direct message.

// the bot sees every message in the server, and 99% of them are not for it. so this file is
// mostly a long list of reasons to do nothing.

use std::collections::HashMap;

use serenity::all::{ChannelId, Context, Message, Permissions, RoleId, UserId};
use tracing::field::Empty;

use super::destination::Destination;
use super::turn::Turn;
use crate::access::message;
use crate::access::roles::{authorized_roles, member_permissions};
use crate::access::route::{self, Arrival, Arrived, Place, Trigger};
use crate::bot::Handler;
use crate::bot::caller::Caller;
use crate::core::types::{Attachment, ChatRequest, FileAttachment};
use crate::render::reply;

/// The text of the bot message message replies to, or None when it replies to nothing of the bot's.
fn replied_to(message: &Message, me: UserId) -> Option<String> {
    let referenced = message.referenced_message.as_deref()?;
    message::quoted(Some(referenced.author.id), &referenced.content, me)
}

/// What a trigger is called on a span and in analytics.
fn trigger_name(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::Direct => "direct",
        Trigger::Opening => "mention",
        Trigger::Reply => "reply",
    }
}

/// The span one addressed message is answered under, with OpenInference fields for Phoenix.
fn message_span(trigger: Trigger, request: &ChatRequest, author: UserId) -> tracing::Span {
    tracing::info_span!(
        "discord.message",
        "discord.command" = trigger_name(trigger),
        "sparky.visibility" = ?request.visibility,
        "sparky.input" = %request.message,
        "sparky.output" = Empty,
        "openinference.span.kind" = "CHAIN",
        "input.value" = %request.message,
        "output.value" = Empty,
        "session.id" = Empty,
        "otel.status_code" = Empty,
        "otel.status_message" = Empty,
        "user.id" = %author,
    )
}

impl Handler {
    // goes from cheap to expensive: is it a bot, is it our server, does it mention us, cooldown,
    // and only then the calls to discord for the roles.
    /// Answers a message addressed to the bot. Everything else is ignored.
    pub(in crate::bot) async fn on_message(&self, ctx: &Context, message: &Message) {
        let Some(me) = self.accepts(message) else {
            return;
        };
        let here = Destination {
            channel: message.channel_id,
            reply_to: Some(message.id),
        };
        let Some((arrived, parent)) = self.find_place(ctx, message, &here).await else {
            return;
        };
        let quoted = replied_to(message, me);
        let Some(trigger) = self.find_trigger(message, me, arrived, quoted.is_some()) else {
            tracing::debug!(at = ?arrived, "ignored: not addressed to the bot");
            return;
        };
        if arrived != Arrived::Direct && !self.serves(message.channel_id, parent) {
            tracing::debug!(channel = %message.channel_id, "ignored: channel not served");
            return;
        }
        if !self.may_ask_now(message.author.id).await {
            here.say(&ctx.http, self.cooldown_text()).await;
            return;
        }

        let question = message::strip_mentions(&message.content, me, self.role.get().copied());
        let (images, files) = self.attached(message);
        if question.is_empty() && images.is_empty() && files.is_empty() {
            here.say(&ctx.http, "Ask me something.").await;
            return;
        }
        let place_name = route::place_name(arrived);
        self.record(
            Caller::from(message)
                .event("discord_message")
                .with("place", place_name)
                .with("trigger", trigger_name(trigger)),
        );
        let Some(roles) = self.roles_for(ctx, message, place_name, &here).await else {
            return;
        };

        let (destination, place) = match trigger {
            Trigger::Direct => (here, Place::Private(message.channel_id)),
            Trigger::Reply => (here, Place::Thread(message.channel_id)),
            Trigger::Opening => self.open_thread(ctx, message, &question, here).await,
        };
        let mut request = route::chat_request(
            place,
            message.author.id,
            self.guild_id,
            roles,
            question,
            quoted,
            images,
        );
        request.files = files;
        let turn = Turn {
            span: message_span(trigger, &request, message.author.id),
            request,
            place: place_name,
        };
        self.run_turn(ctx, &destination, turn).await;
    }

    /// The bot user when message is from a person in a place the bot serves, or None to ignore it.
    fn accepts(&self, message: &Message) -> Option<UserId> {
        if message.author.bot {
            return None;
        }
        tracing::debug!(
            guild = ?message.guild_id,
            channel = %message.channel_id,
            author = %message.author.id,
            mentions = ?message.mentions.iter().map(|user| user.id).collect::<Vec<_>>(),
            mention_roles = ?message.mention_roles,
            bot_role = ?self.role.get(),
            chars = message.content.chars().count(),
            "message seen"
        );
        let Some(&me) = self.me.get() else {
            tracing::debug!("ignored: gateway not ready");
            return None;
        };
        match message.guild_id {
            None if !self.direct_messages => {
                tracing::debug!("ignored: direct messages are off");
                None
            }
            Some(guild_id) if guild_id != self.guild_id => {
                tracing::debug!(guild = %guild_id, served = %self.guild_id, "ignored: another guild");
                None
            }
            _ => Some(me),
        }
    }

    /// The kind of place message arrived in, and the channel the allowlist checks. None stops the turn.
    async fn find_place(
        &self,
        ctx: &Context,
        message: &Message,
        here: &Destination,
    ) -> Option<(Arrived, Option<ChannelId>)> {
        if message.guild_id.is_none() {
            return Some((Arrived::Direct, None));
        }
        let channel = match message.channel_id.to_channel(ctx).await {
            Ok(channel) => channel.guild(),
            Err(error) => {
                tracing::warn!(%error, channel = %message.channel_id, "channel lookup failed");
                here.say(&ctx.http, reply::UNAVAILABLE).await;
                return None;
            }
        };
        let Some(channel) = channel else {
            tracing::debug!(channel = %message.channel_id, "ignored: not a guild channel");
            return None;
        };
        let arrived = if route::is_thread(channel.kind) {
            Arrived::Thread
        } else {
            Arrived::Channel
        };
        let parent = route::thread_parent(Some(channel.kind), channel.parent_id);
        Some((arrived, parent))
    }

    /// Why the bot answers this message, or None when it is not for the bot.
    fn find_trigger(
        &self,
        message: &Message,
        me: UserId,
        arrived: Arrived,
        replies_to_bot: bool,
    ) -> Option<Trigger> {
        let mentions_bot = message::addresses_bot(
            message.mentions_user_id(me),
            &message.mention_roles,
            self.role.get().copied(),
        );
        route::trigger(Arrival {
            at: arrived,
            mentions_bot,
            replies_to_bot,
        })
    }

    /// Role names for the turn. None means the lookup failed and the caller was told so.
    async fn roles_for(
        &self,
        ctx: &Context,
        message: &Message,
        place_name: &'static str,
        here: &Destination,
    ) -> Option<Vec<String>> {
        if message.guild_id.is_none() {
            return Some(Vec::new());
        }
        match self.message_roles(ctx, message).await {
            Ok(roles) => Some(roles),
            Err(error) => {
                tracing::error!(%error, user = %message.author.id, "role lookup failed");
                self.record(
                    Caller::from(message)
                        .event("discord_error")
                        .with("stage", "roles")
                        .with("kind", "discord")
                        .with("place", place_name),
                );
                here.say(
                    &ctx.http,
                    "I could not verify your roles, so I did not run that.",
                )
                .await;
                None
            }
        }
    }

    /// Opens a thread from message for question. Falls back to here when the thread cannot be made.
    async fn open_thread(
        &self,
        ctx: &Context,
        message: &Message,
        question: &str,
        here: Destination,
    ) -> (Destination, Place) {
        match message
            .channel_id
            .create_thread_from_message(&ctx.http, message.id, self.build_thread(question))
            .await
        {
            Ok(thread) => (
                Destination {
                    channel: thread.id,
                    reply_to: None,
                },
                Place::Thread(thread.id),
            ),
            Err(error) => {
                tracing::warn!(
                    %error,
                    channel = %message.channel_id,
                    "could not open a thread; answering inline"
                );
                (here, Place::Inline(message.channel_id))
            }
        }
    }

    // why calculate the roles from the server and not trust what we have cached? somebody who
    // lost admin 10 minutes ago shouldnt still be able to post things as sparky.
    /// Role names the author holds plus the capability their guild roles or ownership grant.
    async fn message_roles(
        &self,
        ctx: &Context,
        message: &Message,
    ) -> Result<Vec<String>, serenity::Error> {
        let held: Vec<RoleId> = message
            .member
            .as_ref()
            .map_or_default(|member| member.roles.clone());
        let owner = self.owner(ctx).await?;
        let roles = self.guild_id.roles(&ctx.http).await?;
        let bits: HashMap<RoleId, Permissions> = roles
            .iter()
            .map(|(id, role)| (*id, role.permissions))
            .collect();
        let everyone = RoleId::new(self.guild_id.get());
        let permissions = member_permissions(everyone, &held, &bits, message.author.id == owner);
        let names = held
            .iter()
            .filter_map(|id| roles.get(id).map(|role| role.name.clone()));
        Ok(authorized_roles(
            names,
            Some(permissions),
            &self.write_capability,
        ))
    }

    /// The guild owner, from the cache when it holds the guild.
    async fn owner(&self, ctx: &Context) -> Result<UserId, serenity::Error> {
        let cached = ctx.cache.guild(self.guild_id).map(|guild| guild.owner_id);
        if let Some(owner) = cached {
            return Ok(owner);
        }
        Ok(self.guild_id.to_partial_guild(&ctx.http).await?.owner_id)
    }

    /// The images of message the model is sent, and the other files the engine opens.
    fn attached(&self, message: &Message) -> (Vec<Attachment>, Vec<FileAttachment>) {
        let images = message::images(
            message
                .attachments
                .iter()
                .map(|attachment| (attachment.url.as_str(), attachment.content_type.as_deref())),
            self.max_images,
        );
        let files = message::files(
            message.attachments.iter().map(|attachment| {
                (
                    attachment.url.as_str(),
                    attachment.filename.as_str(),
                    attachment.content_type.as_deref(),
                    u64::from(attachment.size),
                )
            }),
            self.max_files,
            self.max_file_bytes,
        );
        (images, files)
    }
}
