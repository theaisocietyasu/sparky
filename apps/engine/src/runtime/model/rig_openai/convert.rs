//! Mapping between core types and Rig types: messages, tools, responses, errors, finish reasons.

// rig has its own message types and we have ours. this file is the border between them. nothing
// outside of runtime/model ever sees a rig type, so if we swap the library one day only this
// folder changes.

use ::rig_core::completion::{
    AssistantContent, CompletionError, FinishReason as RigFinish, ToolDefinition as RigTool,
};
use ::rig_core::http_client::Error as HttpError;
use ::rig_core::message::{
    DocumentSourceKind, Image as RigImage, ImageMediaType, Message as RigMessage, ReasoningContent,
    Text, ToolCall as RigToolCall, ToolResultContent, UserContent, non_empty,
};
use serde_json::{Map, Value};

use crate::core::config::{CHAT_TEMPLATE_KWARGS, ENABLE_THINKING};
use crate::core::types::conversation::message::{Message, Role, ToolCall};
use crate::core::types::model::{FinishReason, ModelError};
use crate::core::types::tools::ToolDefinition;

/// Characters kept of the body of an error answer.
const MAX_ERROR_BODY_CHARS: usize = 500;

/// The provider request fields for one call: params with the chat template switch set to thinking.
pub(crate) fn with_thinking(params: &Value, thinking: bool) -> Value {
    let mut params = params.clone();
    let Some(fields) = params.as_object_mut() else {
        return params;
    };
    let kwargs = fields
        .entry(CHAT_TEMPLATE_KWARGS)
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(kwargs) = kwargs.as_object_mut() {
        kwargs.insert(ENABLE_THINKING.to_owned(), Value::Bool(thinking));
    }
    params
}

/// Splits the flat message list into the Rig preamble plus chat history.
pub(crate) fn to_rig(
    messages: &[Message],
) -> Result<(Option<String>, Vec<RigMessage>), ModelError> {
    let mut preamble: Vec<String> = Vec::new();
    let mut history = Vec::with_capacity(messages.len());
    for message in messages {
        match message.role {
            Role::System => preamble.push(message.content.clone()),
            // A summary joins the preamble as operator context.
            Role::Summary => {
                preamble.push(format!("Summary of earlier turns: {}", message.content));
            }
            Role::User => history.push(user_message(message)),
            Role::Assistant => history.push(assistant_message(message)),
            Role::Tool => history.push(tool_message(message)?),
        }
    }
    let preamble = (!preamble.is_empty()).then(|| preamble.join("\n\n"));
    Ok((preamble, history))
}

/// A user turn, with an image block per attachment. Text only when it carries none.
fn user_message(message: &Message) -> RigMessage {
    if message.images.is_empty() {
        return RigMessage::user(&message.content);
    }
    let mut content = Vec::with_capacity(message.images.len() + 1);
    if !message.content.is_empty() {
        content.push(UserContent::Text(Text::new(&message.content)));
    }
    for image in &message.images {
        content.push(UserContent::Image(RigImage {
            data: DocumentSourceKind::url(&image.url),
            media_type: media_type(&image.media_type),
            detail: None,
            additional_params: None,
        }));
    }
    match non_empty(content) {
        Some(content) => RigMessage::User { content },
        None => RigMessage::user(&message.content),
    }
}

/// A turn of the model: what it wrote, then the tools it called.
fn assistant_message(message: &Message) -> RigMessage {
    let mut content = Vec::with_capacity(message.tool_calls.len() + 1);
    if !message.content.is_empty() {
        content.push(AssistantContent::text(&message.content));
    }
    for call in &message.tool_calls {
        content.push(AssistantContent::tool_call(
            &call.id,
            &call.name,
            call.arguments.clone(),
        ));
    }
    RigMessage::Assistant { id: None, content }
}

/// The result of one tool call, or an error when it does not say which call it answers.
fn tool_message(message: &Message) -> Result<RigMessage, ModelError> {
    let call_id = message.tool_call_id.as_deref();
    let tool_name = message.tool_name.as_deref();
    let (Some(call_id), Some(tool_name)) = (call_id, tool_name) else {
        return Err(ModelError::Malformed(
            "tool result without call id or tool name".into(),
        ));
    };
    let result = vec![ToolResultContent::text(&message.content)];
    Ok(RigMessage::User {
        content: vec![UserContent::tool_result_from_wire(
            call_id, tool_name, result,
        )],
    })
}

/// The Rig media type for one of IMAGE_MEDIA_TYPES. None lets the provider sniff it.
fn media_type(kind: &str) -> Option<ImageMediaType> {
    match kind {
        "image/png" => Some(ImageMediaType::PNG),
        "image/jpeg" => Some(ImageMediaType::JPEG),
        "image/gif" => Some(ImageMediaType::GIF),
        "image/webp" => Some(ImageMediaType::WEBP),
        _ => None,
    }
}

/// Maps a core tool definition to the Rig tool shape.
pub(super) fn tool_to_rig(tool: &ToolDefinition) -> RigTool {
    RigTool {
        name: tool.name.clone(),
        description: tool.description.clone(),
        parameters: tool.parameters.clone(),
    }
}

/// What a model answered, in core types.
#[derive(Default)]
pub(crate) struct Reply {
    /// The text.
    pub text: String,
    /// What it reasoned on the way.
    pub reasoning: String,
    /// The tools it wants to call.
    pub tool_calls: Vec<ToolCall>,
}

/// Maps Rig response content into core types: text, reasoning, and calls. Media is dropped.
pub(crate) fn from_rig(content: Vec<AssistantContent>) -> Reply {
    let mut reply = Reply::default();
    for item in content {
        match item {
            AssistantContent::Text(block) => reply.text.push_str(&block.text),
            AssistantContent::ToolCall(call) => reply.tool_calls.push(tool_call(call)),
            AssistantContent::Reasoning(thought) => {
                add_reasoning(&mut reply.reasoning, thought.content);
            }
            AssistantContent::Image(_) => {}
        }
    }
    reply
}

/// One tool call, under the id the provider gave it when there is one.
fn tool_call(call: RigToolCall) -> ToolCall {
    let id = match &call.provider {
        Some(provider) => provider.call_id.clone(),
        None => call.id.to_string(),
    };
    ToolCall {
        id,
        name: call.function.name,
        arguments: call.function.arguments,
    }
}

/// Adds each readable block of a thought to the reasoning, one per line.
fn add_reasoning(reasoning: &mut String, blocks: Vec<ReasoningContent>) {
    for block in blocks {
        let (ReasoningContent::Text { text, .. } | ReasoningContent::Summary(text)) = block else {
            continue;
        };
        if !reasoning.is_empty() {
            reasoning.push('\n');
        }
        reasoning.push_str(&text);
    }
}

/// The ModelError a Rig completion error maps to.
pub(super) fn model_error(error: CompletionError) -> ModelError {
    match error {
        CompletionError::HttpError(error) => http_error(error),
        CompletionError::JsonError(error) => ModelError::Malformed(error.to_string()),
        CompletionError::ResponseError(text) | CompletionError::ProviderError(text) => {
            ModelError::Transport(text)
        }
        other => ModelError::Malformed(other.to_string()),
    }
}

/// The ModelError a failed HTTP call maps to: the status when there was one, else what broke.
fn http_error(error: HttpError) -> ModelError {
    match error {
        HttpError::InvalidStatusCode(status) => ModelError::Status {
            status: status.as_u16(),
            body: String::new(),
        },
        HttpError::InvalidStatusCodeWithMessage(status, body) => ModelError::Status {
            status: status.as_u16(),
            body: body.chars().take(MAX_ERROR_BODY_CHARS).collect(),
        },
        other => {
            let text = other.to_string();
            if text.contains("timed out") {
                ModelError::Timeout
            } else {
                ModelError::Transport(text)
            }
        }
    }
}

// some servers forget to say why they stopped, or say "stop" while handing us tool calls. so we
// trust what we actually got over what it claims.
/// Why a completion stopped: what the provider reported, or else what the response shows.
pub(crate) fn finish_reason(
    reported: Option<&RigFinish>,
    content: &str,
    tool_calls: &[ToolCall],
) -> FinishReason {
    match reported {
        _ if !tool_calls.is_empty() => FinishReason::ToolCalls,
        Some(RigFinish::Length) => FinishReason::Length,
        Some(RigFinish::ToolCalls) => FinishReason::ToolCalls,
        Some(RigFinish::ContentFilter | RigFinish::Other(_)) => FinishReason::Other,
        None if content.trim().is_empty() => FinishReason::Unknown,
        Some(RigFinish::Stop) | None => FinishReason::Stop,
    }
}
