"""Turns logged chat messages into the plain shape Qwen's chat template reads."""

from __future__ import annotations

import json
from typing import Any

Message = dict[str, Any]


def normalize_messages(messages: list[Message]) -> list[Message] | None:
    """The messages with text content and parsed tool calls, or None when a call cannot be read."""
    normalized: list[Message] = []
    for message in messages:
        content = content_to_text(message.get("content"))
        entry: Message = {"role": message.get("role"), "content": content}
        if entry["role"] == "assistant":
            if message.get("reasoning_content"):
                entry["reasoning_content"] = message["reasoning_content"]
            if message.get("tool_calls"):
                entry["tool_calls"] = normalize_tool_calls(message["tool_calls"])
                if entry["tool_calls"] is None:
                    return None
        elif entry["role"] == "tool":
            for key in ("tool_call_id", "name"):
                if message.get(key):
                    entry[key] = message[key]
        normalized.append(entry)
    return normalized


# the api gives arguments as a json string, but qwens chat template goes over them one by one, so
# it needs a real dict. a call we cant parse gives None, and then we dont train on that step.
def normalize_tool_calls(tool_calls: list[dict[str, Any]] | None) -> list[dict[str, Any]] | None:
    """The calls with a name and dict arguments, or None when one of them has neither."""
    normalized: list[dict[str, Any]] = []
    for call in tool_calls or []:
        function = call.get("function") or {}
        name = (function.get("name") or "").strip()
        arguments = parse_arguments(function.get("arguments", {}))
        if not name or arguments is None:
            return None
        normalized.append(
            {
                "id": call.get("id") or "",
                "type": "function",
                "function": {"name": name, "arguments": arguments},
            }
        )
    return normalized


def parse_arguments(raw: Any) -> dict[str, Any] | None:
    if isinstance(raw, str):
        try:
            raw = json.loads(raw)
        except json.JSONDecodeError:
            return None
    return raw if isinstance(raw, dict) else None


def content_to_text(content: Any) -> str:
    """Content is a string, or a list of parts where some have text."""
    if isinstance(content, str):
        return content
    if not isinstance(content, list):
        return ""
    parts = []
    for part in content:
        if isinstance(part, str):
            parts.append(part)
        elif isinstance(part, dict) and "text" in part:
            parts.append(str(part["text"]))
    return "\n".join(parts)
