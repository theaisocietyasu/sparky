//! Mapping between core types and Rig types: messages, tools, responses, errors, finish reasons.

// rig has its own message types and we have ours. this file is the border between them. nothing
// outside of runtime/model ever sees a rig type, so if we swap the library one day only this
// folder changes.

use ::rig_core::completion::{
    AssistantContent, CompletionError, FinishReason as RigFinish, ToolDefinition as RigTool,
};
use ::rig_core::message::{
    DocumentSourceKind, Image as RigImage, ImageMediaType, Message as RigMessage, ReasoningContent,
    UserContent,
};

use crate::core::config::{CHAT_TEMPLATE_KWARGS, ENABLE_THINKING};
use crate::core::types::conversation::message::{Message, Role, ToolCall};
use crate::core::types::model::{FinishReason, ModelError};
use crate::core::types::tools::ToolDefinition;

/// The provider request fields for one call: params with the chat template switch set to thinking.
pub(crate) fn with_thinking(params: &serde_json::Value, thinking: bool) -> serde_json::Value {
    let mut params = params.clone();
    if let serde_json::Value::Object(map) = &mut params {
        let kwargs = map
            .entry(CHAT_TEMPLATE_KWARGS)
            .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
        if let serde_json::Value::Object(kwargs) = kwargs {
            kwargs.insert(
                ENABLE_THINKING.to_owned(),
                serde_json::Value::Bool(thinking),
            );
        }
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
            Role::Assistant => {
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
                history.push(RigMessage::Assistant { id: None, content });
            }
            Role::Tool => {
                let (Some(call_id), Some(name)) = (
                    message.tool_call_id.as_deref(),
                    message.tool_name.as_deref(),
                ) else {
                    return Err(ModelError::Malformed(
                        "tool result without call id or tool name".into(),
                    ));
                };
                history.push(RigMessage::User {
                    content: vec![UserContent::tool_result_from_wire(
                        call_id,
                        name,
                        vec![::rig_core::message::ToolResultContent::text(
                            &message.content,
                        )],
                    )],
                });
            }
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
        content.push(UserContent::Text(::rig_core::message::Text::new(
            &message.content,
        )));
    }
    content.extend(message.images.iter().map(|image| {
        UserContent::Image(RigImage {
            data: DocumentSourceKind::url(&image.url),
            media_type: media_type(&image.media_type),
            detail: None,
            additional_params: None,
        })
    }));
    match ::rig_core::message::non_empty(content) {
        Some(content) => RigMessage::User { content },
        None => RigMessage::user(&message.content),
    }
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

/// Maps Rig response content into core types: text, reasoning, and calls. Media is dropped.
pub(crate) fn from_rig(choice: Vec<AssistantContent>) -> (String, String, Vec<ToolCall>) {
    let mut text = String::new();
    let mut reasoning = String::new();
    let mut calls = Vec::new();
    for item in choice {
        match item {
            AssistantContent::Text(block) => text.push_str(&block.text),
            AssistantContent::ToolCall(call) => {
                let id = call
                    .provider
                    .as_ref()
                    .map_or_else(|| call.id.to_string(), |provider| provider.call_id.clone());
                calls.push(ToolCall {
                    id,
                    name: call.function.name,
                    arguments: call.function.arguments,
                });
            }
            AssistantContent::Reasoning(thought) => {
                for block in thought.content {
                    if let ReasoningContent::Text { text, .. } | ReasoningContent::Summary(text) =
                        block
                    {
                        if !reasoning.is_empty() {
                            reasoning.push('\n');
                        }
                        reasoning.push_str(&text);
                    }
                }
            }
            AssistantContent::Image(_) => {}
        }
    }
    (text, reasoning, calls)
}

/// The ModelError a Rig completion error maps to.
pub(super) fn map_error(error: CompletionError) -> ModelError {
    use ::rig_core::http_client::Error as Http;
    match error {
        CompletionError::HttpError(http) => match http {
            Http::InvalidStatusCode(status) => ModelError::Status {
                status: status.as_u16(),
                body: String::new(),
            },
            Http::InvalidStatusCodeWithMessage(status, body) => ModelError::Status {
                status: status.as_u16(),
                body: body.chars().take(500).collect(),
            },
            other => {
                let text = other.to_string();
                if text.contains("timed out") {
                    ModelError::Timeout
                } else {
                    ModelError::Transport(text)
                }
            }
        },
        CompletionError::JsonError(json) => ModelError::Malformed(json.to_string()),
        CompletionError::ResponseError(text) | CompletionError::ProviderError(text) => {
            ModelError::Transport(text)
        }
        other => ModelError::Malformed(other.to_string()),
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
