//! What an agent is made of, and the methods that set it up.

use std::sync::{Arc, RwLock};

use crate::core::traits::conversation::ConversationStore;
use crate::core::traits::conversation::compaction::Compactor;
use crate::core::traits::memory::MemoryStore;
use crate::core::traits::model::ModelProvider;
use crate::core::traits::safety::confirmation::ConfirmationStore;
use crate::core::traits::safety::guardrail::Guardrail;
use crate::core::traits::safety::policy::Policy;
use crate::core::traits::tools::files::FileSource;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::traits::trace::TraceSink;
use crate::core::types::agent::AgentConfig;
use crate::core::types::conversation::Visibility;
use crate::core::types::tools::RiskClass;
use crate::runtime::harness::agent::ground::Grounding;
use crate::runtime::harness::agent::prompt::{PromptText, capability};
use crate::runtime::harness::tools::ToolSet;

// why is everything an Arc<dyn Trait> and not the real struct? so the loop never knows if its
// talking to llama-server and sqlite or to a fake in a test. and most are Option because sparky
// still has to work with that piece missing, like no memory or no sandbox.
/// The dependencies the loop drives. Every one is a trait with a test double.
#[derive(Clone)]
pub struct AgentDeps {
    /// The chat model.
    pub model: Arc<dyn ModelProvider>,
    /// Tools the model may call.
    pub tools: ToolSet,
    /// Gates every tool call.
    pub policy: Arc<dyn Policy>,
    /// Receives every event.
    pub trace: Arc<dyn TraceSink>,
    /// Conversation history, when configured.
    pub conversations: Option<Arc<dyn ConversationStore>>,
    /// Cross-conversation memory, when configured.
    pub memory: Option<Arc<dyn MemoryStore>>,
    /// Where actions wait for approval by the caller, when configured.
    pub confirmations: Option<Arc<dyn ConfirmationStore>>,
    /// Compacts history that no longer fits, when configured.
    pub compactor: Option<Arc<dyn Compactor>>,
    /// Checks every response, when configured.
    pub guardrail: Option<Arc<dyn Guardrail>>,
    /// Workspace a tool result too long to carry is written to, when configured.
    pub sandbox: Option<Arc<dyn Sandbox>>,
    /// Downloads the files a caller attached, when configured. Needs the sandbox too.
    pub files: Option<Arc<dyn FileSource>>,
}

/// The agent loop over its dependencies and configuration.
#[derive(Clone)]
pub struct Agent {
    pub(super) deps: Arc<AgentDeps>,
    pub(super) config: AgentConfig,
    system_prompt: Arc<str>,
    // an admin can rewrite the instructions while sparky is running. every clone of the agent
    // shares this one lock, so changing it once changes it everywhere, no restart.
    /// Instructions an operator set in place of system_prompt, shared by every clone.
    instructions: Arc<RwLock<Option<Arc<str>>>>,
    /// Wording written around the prompt sections.
    pub(super) prompt: Arc<PromptText>,
    /// Names of the MCP tools, so a capability line says how each one runs.
    mcp_names: Arc<[String]>,
    /// The check that sends an answer written without tools back to search.
    pub(super) grounding: Option<Arc<Grounding>>,
}

impl Agent {
    /// Builds an agent over its dependencies, with the default prompt wording.
    pub fn new(deps: AgentDeps, config: AgentConfig, system_prompt: impl Into<Arc<str>>) -> Self {
        Self {
            deps: Arc::new(deps),
            config,
            system_prompt: system_prompt.into(),
            instructions: Arc::default(),
            prompt: Arc::new(PromptText::default()),
            mcp_names: Arc::from([]),
            grounding: None,
        }
    }

    /// Names the MCP tools, which the capabilities section labels differently.
    pub fn with_mcp_names(mut self, names: impl Into<Arc<[String]>>) -> Self {
        self.mcp_names = names.into();
        self
    }

    /// Checks every answer written without tools, and sends one that needs a look back to search.
    pub fn with_grounding(mut self, grounding: Grounding) -> Self {
        self.grounding = Some(Arc::new(grounding));
        self
    }

    /// Replaces the wording written around the prompt sections.
    pub fn with_prompt_text(mut self, prompt: PromptText) -> Self {
        self.prompt = Arc::new(prompt);
        self
    }

    // nudges run the same agent while nobody is watching. so what if it decides to post something
    // at 3pm on its own? it cant, we hand it only the read tools, and nothing it says gets saved
    // as a chat.
    /// A copy for background runs: read-only tools, nothing kept, nothing waiting on approval.
    pub fn background(&self) -> Self {
        let mut deps = (*self.deps).clone();
        deps.tools = self.read_only_tools();
        deps.conversations = None;
        deps.confirmations = None;
        deps.files = None;
        Self {
            deps: Arc::new(deps),
            ..self.clone()
        }
    }

    /// The switched-on tools that only read.
    fn read_only_tools(&self) -> ToolSet {
        let mut read_only = ToolSet::new();
        for tool in self.deps.tools.all() {
            let definition = tool.definition();
            let only_reads = matches!(
                definition.risk,
                RiskClass::ReadPublic | RiskClass::ReadAuthenticated
            );
            if only_reads && self.deps.tools.is_on(&definition.name) {
                read_only = read_only.with(Arc::clone(tool));
            }
        }
        read_only
    }

    /// The configured system instructions.
    pub fn default_instructions(&self) -> Arc<str> {
        Arc::clone(&self.system_prompt)
    }

    /// The system instructions in force: the operator's when set, else the configured ones.
    pub fn instructions(&self) -> Arc<str> {
        self.instructions
            .read()
            .ok()
            .and_then(|set_by_operator| set_by_operator.clone())
            .unwrap_or_else(|| self.default_instructions())
    }

    /// Sets the instructions for every clone of this agent; None returns to the configured ones.
    pub fn set_instructions(&self, text: Option<String>) {
        if let Ok(mut set_by_operator) = self.instructions.write() {
            *set_by_operator = text.map(Arc::from);
        }
    }

    /// The tools, sharing which are switched off with this agent.
    pub fn tools(&self) -> ToolSet {
        self.deps.tools.clone()
    }

    /// Whether a tool of this name is there and can run right now.
    pub(super) fn has_tool(&self, name: &str) -> bool {
        self.deps
            .tools
            .get(name)
            .is_some_and(|tool| tool.available())
    }

    /// The capabilities section for a turn of visibility. A tool switched off is not in it.
    pub(super) fn capabilities(&self, visibility: Visibility) -> String {
        capability::render(&capability::from_definitions(
            &self.deps.tools.definitions_for(visibility),
            &self.mcp_names,
        ))
    }
}
