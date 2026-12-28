//! Who started something and where they were, which is what every product event carries.

use serenity::all::{
    ChannelId, CommandInteraction, ComponentInteraction, GuildId, Message, ModalInteraction, UserId,
};

use super::error_kind;
use crate::core::types::{AnalyticsEvent, EngineError};

// a message, a command, a button and a form are four different types in serenity, but we only
// want the same three things from each of them. so we take those out once, right at the start.
/// The person behind a message, a command, a button or a form.
#[derive(Debug, Clone, Copy)]
pub(super) struct Caller {
    /// Who it is.
    pub(super) user: UserId,
    /// The server it happened in. None for a direct message.
    pub(super) guild: Option<GuildId>,
    /// The channel or thread it happened in.
    pub(super) channel: ChannelId,
}

impl Caller {
    /// A product event by this caller, with no properties of its own yet.
    pub(super) fn event(&self, name: &'static str) -> AnalyticsEvent {
        AnalyticsEvent::new(name, &self.user)
            .with(
                "guild_id",
                self.guild.map_or_default(|guild| guild.to_string()),
            )
            .with("channel_id", self.channel.to_string())
    }

    /// The product event for a failed engine call. stage says which one.
    pub(super) fn failure_event(&self, stage: &str, error: &EngineError) -> AnalyticsEvent {
        self.event("discord_error")
            .with("stage", stage)
            .with("kind", error_kind(error))
    }
}

impl From<&Message> for Caller {
    fn from(message: &Message) -> Self {
        Self {
            user: message.author.id,
            guild: message.guild_id,
            channel: message.channel_id,
        }
    }
}

impl From<&CommandInteraction> for Caller {
    fn from(command: &CommandInteraction) -> Self {
        Self {
            user: command.user.id,
            guild: command.guild_id,
            channel: command.channel_id,
        }
    }
}

impl From<&ComponentInteraction> for Caller {
    fn from(press: &ComponentInteraction) -> Self {
        Self {
            user: press.user.id,
            guild: press.guild_id,
            channel: press.channel_id,
        }
    }
}

impl From<&ModalInteraction> for Caller {
    fn from(form: &ModalInteraction) -> Self {
        Self {
            user: form.user.id,
            guild: form.guild_id,
            channel: form.channel_id,
        }
    }
}
