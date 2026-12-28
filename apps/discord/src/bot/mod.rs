//! serenity client setup, the guards every question passes, and event dispatch.

mod buttons;
mod caller;
pub(crate) mod commands;
mod message;
pub(crate) mod notify;
mod respond;

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use secrecy::ExposeSecret;
use serenity::all::{
    AutoArchiveDuration, ChannelId, Client, Command, CommandInteraction, ComponentInteraction,
    Context, CreateThread, EventHandler, GatewayIntents, GuildId, Http, Interaction, Message,
    Ready, RoleId, UserId,
};
use serenity::async_trait;
use tokio::sync::Mutex;

use crate::access::message as addressing;
use crate::access::route;
use crate::analytics::Analytics;
use crate::core::config::Config;
use crate::core::types::{AnalyticsEvent, EngineError};
use crate::engine::client::EngineClient;
use crate::render::components::CustomId;

/// Characters of an answer kept on a span.
const SPAN_TEXT_CHARS: usize = 2_000;

/// Per-process bot state and the serenity event handler.
struct Handler {
    engine: EngineClient,
    /// Product events, exported as spans.
    analytics: Analytics,
    guild_id: GuildId,
    /// Channels the bot answers in. Empty answers everywhere it can see.
    channels: Vec<ChannelId>,
    /// Shortest gap between edits of the progress message.
    edit_every: Duration,
    /// Longest message posted before a reply is split.
    max_message_chars: usize,
    /// Shortest gap between the questions of one user. Zero removes the limit.
    cooldown: Duration,
    /// Role name the engine policy reads to allow write-side tools.
    write_capability: String,
    /// How long a thread the bot opens stays active without messages.
    thread_archive: AutoArchiveDuration,
    /// Whether a direct message is answered.
    direct_messages: bool,
    /// Images of one message sent to the model.
    max_images: usize,
    /// Other files of one message sent to the engine.
    max_files: usize,
    /// Largest file sent to the engine, in bytes.
    max_file_bytes: u64,
    /// The bot user, set once the gateway is ready.
    me: OnceLock<UserId>,
    /// The role Discord manages for the bot, set once the gateway is ready.
    role: OnceLock<RoleId>,
    /// Seconds between reminder polls. Zero sends none.
    notify_every: Duration,
    /// Set once the reminder loop has started, so a reconnect does not start another.
    notifying: OnceLock<()>,
    /// When each user last asked, for the cooldown.
    last_ask: Mutex<HashMap<UserId, Instant>>,
}

/// Connects to Discord and runs until shutdown.
pub async fn run(config: Config) -> anyhow::Result<()> {
    ensure_configured(&config)?;
    let handler = Handler::new(&config)?;
    // without this switch the bot sees that somebody wrote something, but the text is empty.
    // looks exactly like a bug, so check that first.
    // MESSAGE_CONTENT is privileged and must be enabled on the application at discord.com/developers.
    let intents = GatewayIntents::non_privileged() | GatewayIntents::MESSAGE_CONTENT;
    let mut client = Client::builder(config.discord.token.expose_secret(), intents)
        .event_handler(handler)
        .await?;
    let shards = client.shard_manager.clone();
    tokio::select! {
        started = client.start() => started.map_err(anyhow::Error::from),
        () = interrupted() => {
            tracing::info!("shutting down");
            shards.shutdown_all().await;
            Ok(())
        }
    }
}

/// Fails with what to set when the bot has no guild or no token.
fn ensure_configured(config: &Config) -> anyhow::Result<()> {
    if config.discord.guild_id == 0 {
        anyhow::bail!("SPARKY_DISCORD__GUILD_ID is unset; set it to the guild the bot serves");
    }
    if config.discord.token.expose_secret().trim().is_empty() {
        anyhow::bail!("SPARKY_DISCORD__TOKEN is unset; create a bot at discord.com/developers");
    }
    Ok(())
}

/// Resolves on ctrl-c. Never resolves when the signal cannot be watched.
async fn interrupted() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::warn!(%error, "cannot watch ctrl-c");
        std::future::pending::<()>().await;
    }
}

/// A short name for an engine failure: transport or status_NNN.
fn error_kind(error: &EngineError) -> String {
    match error {
        EngineError::Transport(_) => "transport".to_owned(),
        EngineError::Status { status, .. } => format!("status_{status}"),
    }
}

/// The Discord duration for a validated number of minutes.
fn archive_after(minutes: u16) -> AutoArchiveDuration {
    match minutes {
        60 => AutoArchiveDuration::OneHour,
        4_320 => AutoArchiveDuration::ThreeDays,
        10_080 => AutoArchiveDuration::OneWeek,
        _ => AutoArchiveDuration::OneDay,
    }
}

/// The start of a long text, which is all a span keeps of it.
fn span_text(text: &str) -> String {
    text.chars().take(SPAN_TEXT_CHARS).collect()
}

impl Handler {
    /// The handler for these settings, before the gateway has said who we are.
    fn new(config: &Config) -> anyhow::Result<Self> {
        let engine = EngineClient::new(
            &config.engine.base_url,
            config.engine.service_token.clone(),
            Duration::from_secs(config.engine.connect_timeout_secs),
            Duration::from_secs(config.engine.request_timeout_secs),
        )?;
        let bot = &config.bot;
        Ok(Self {
            engine,
            analytics: Analytics::start(&config.analytics),
            guild_id: GuildId::new(config.discord.guild_id),
            channels: bot.channels.iter().copied().map(ChannelId::new).collect(),
            edit_every: Duration::from_millis(bot.edit_every_ms),
            max_message_chars: bot.max_message_chars,
            cooldown: Duration::from_secs(bot.cooldown_secs),
            write_capability: bot.write_capability.clone(),
            thread_archive: archive_after(bot.thread_auto_archive_minutes),
            direct_messages: bot.direct_messages,
            max_images: bot.max_images,
            max_files: bot.max_files,
            max_file_bytes: bot.max_file_bytes,
            me: OnceLock::new(),
            role: OnceLock::new(),
            notify_every: Duration::from_secs(bot.notify_every_secs),
            notifying: OnceLock::new(),
            last_ask: Mutex::new(HashMap::new()),
        })
    }

    /// Whether the bot answers in this channel, or in the channel a thread hangs off.
    fn serves(&self, channel: ChannelId, parent: Option<ChannelId>) -> bool {
        route::serves(&self.channels, channel, parent)
    }

    // the engine has its own rate limit too. this one is just so that hitting enter five times
    // doesnt start five answers.
    /// Counts one question from user and says whether it may run.
    async fn may_ask_now(&self, user: UserId) -> bool {
        if self.cooldown.is_zero() {
            return true;
        }
        let mut last = self.last_ask.lock().await;
        if last
            .get(&user)
            .is_some_and(|at| at.elapsed() < self.cooldown)
        {
            return false;
        }
        // Entries past the cooldown decide nothing, so the map holds only recent askers.
        let cooldown = self.cooldown;
        last.retain(|_, at| at.elapsed() < cooldown);
        last.insert(user, Instant::now());
        true
    }

    /// What to tell a user who asked again inside the cooldown.
    fn cooldown_text(&self) -> String {
        format!(
            "Give me {} seconds between questions.",
            self.cooldown.as_secs()
        )
    }

    /// Queues a product event without waiting.
    fn record(&self, event: AnalyticsEvent) {
        self.analytics.record(event);
    }

    /// The builder for a thread opened from a question.
    fn build_thread(&self, question: &str) -> CreateThread<'static> {
        CreateThread::new(addressing::thread_name(question))
            .auto_archive_duration(self.thread_archive)
    }

    /// Registers every command on the guild and removes the global ones.
    async fn register_commands(&self, http: &Http) {
        match self.guild_id.set_commands(http, commands::all()).await {
            Ok(registered) => tracing::info!(count = registered.len(), "commands registered"),
            Err(error) => tracing::error!(%error, "command registration failed"),
        }
        match Command::set_global_commands(http, Vec::new()).await {
            Ok(_) => tracing::debug!("global commands cleared"),
            Err(error) => tracing::warn!(%error, "clearing global commands failed"),
        }
    }

    /// Looks up the role Discord manages for the bot, so a mention of it counts too.
    async fn remember_role(&self, http: &Http, me: UserId) {
        let roles = match self.guild_id.roles(http).await {
            Ok(roles) => roles,
            Err(error) => {
                tracing::warn!(%error, "bot role lookup failed");
                return;
            }
        };
        let tagged: Vec<_> = roles
            .values()
            .map(|role| (role.id, role.tags.bot_id))
            .collect();
        if let Some(role) = addressing::bot_role(tagged, me)
            && self.role.set(role).is_err()
        {
            tracing::debug!("bot role already known");
        }
    }

    async fn on_button(&self, ctx: &Context, press: &ComponentInteraction) {
        let Some(id) = CustomId::parse(&press.data.custom_id) else {
            tracing::debug!(custom_id = %press.data.custom_id, "component is not ours");
            return;
        };
        match id {
            CustomId::Confirm {
                action,
                token,
                conversation,
            } => {
                self.on_confirm(ctx, press, action, token, conversation)
                    .await;
            }
            CustomId::ForgetAll { .. } | CustomId::KeepAll { .. } => {
                self.on_forget_all(ctx, press, id).await;
            }
            CustomId::Feedback {
                helpful,
                request,
                user,
            } => self.on_feedback(ctx, press, helpful, request, user).await,
        }
    }

    async fn on_command(&self, ctx: &Context, command: &CommandInteraction) {
        match command.data.name.as_str() {
            commands::RESET => self.reset(ctx, command).await,
            commands::MEMORIES => self.memories(ctx, command).await,
            commands::FORGET => self.forget(ctx, command).await,
            commands::CANVAS => self.canvas(ctx, command).await,
            other => tracing::warn!(command = other, "unknown command"),
        }
    }
}

#[async_trait]
impl EventHandler for Handler {
    // discord calls ready again after every reconnect, not only on the first start. thats why
    // everything in here has to be fine with running twice, and why the notifier hides behind a
    // OnceLock. otherwise after three reconnects you get every reminder three times.
    async fn ready(&self, ctx: Context, ready: Ready) {
        if self.me.set(ready.user.id).is_err() {
            tracing::debug!("gateway ready again after a reconnect");
        }
        tracing::info!(user = %ready.user.name, guild = %self.guild_id, "connected");
        if !self.notify_every.is_zero() && self.notifying.set(()).is_ok() {
            tokio::spawn(notify::run(
                self.engine.clone(),
                ctx.http.clone(),
                self.notify_every,
            ));
        }
        self.register_commands(&ctx.http).await;
        self.remember_role(&ctx.http, ready.user.id).await;
    }

    async fn message(&self, ctx: Context, message: Message) {
        self.on_message(&ctx, &message).await;
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        match interaction {
            Interaction::Component(press) => self.on_button(&ctx, &press).await,
            Interaction::Command(command) => self.on_command(&ctx, &command).await,
            Interaction::Modal(form) if form.data.custom_id == commands::CANVAS_FORM => {
                self.on_canvas_form(&ctx, &form).await;
            }
            _ => {}
        }
    }
}
