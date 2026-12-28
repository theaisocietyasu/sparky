"""Puts a streamed chat completion back together."""

from __future__ import annotations

import json
from typing import Any


def parse_event(line: str) -> dict[str, Any] | None:
    """The chunk of one line of the stream. None for empty lines, [DONE] and broken JSON."""
    if not line.startswith("data: "):
        return None
    payload = line.removeprefix("data: ").strip()
    if not payload or payload == "[DONE]":
        return None
    try:
        return json.loads(payload)
    except json.JSONDecodeError:
        return None


# streaming sends the answer in crumbs: "Hay", "den", " Lib"... here we glue them back into one
# message, because thats what we train on.
def join_chunks(chunks: list[dict[str, Any]]) -> dict[str, Any]:
    content = ""
    reasoning = ""
    tool_calls: dict[int, dict[str, Any]] = {}
    finish_reason: str | None = None
    usage: dict[str, Any] | None = None
    for chunk in chunks:
        usage = chunk.get("usage") or usage
        choices = chunk.get("choices") or []
        if not choices:
            continue
        finish_reason = choices[0].get("finish_reason") or finish_reason
        delta = choices[0].get("delta") or {}
        content += delta.get("content") or ""
        reasoning += delta.get("reasoning_content") or delta.get("reasoning") or ""
        for piece in delta.get("tool_calls") or []:
            add_tool_call_piece(tool_calls, piece)
    return {
        "content": content,
        "reasoning_content": reasoning,
        "tool_calls": [tool_calls[index] for index in sorted(tool_calls)],
        "finish_reason": finish_reason,
        "usage": usage,
    }


# tool calls come in crumbs too, and two of them can be mixed together. index says which call a
# crumb belongs to, so keep one bucket per index and keep adding to it.
def add_tool_call_piece(tool_calls: dict[int, dict[str, Any]], piece: dict[str, Any]) -> None:
    empty = {"id": "", "type": "function", "function": {"name": "", "arguments": ""}}
    call = tool_calls.setdefault(piece.get("index", 0), empty)
    call["id"] = piece.get("id") or call["id"]
    call["type"] = piece.get("type") or call["type"]
    function = piece.get("function") or {}
    call["function"]["name"] += function.get("name") or ""
    call["function"]["arguments"] += function.get("arguments") or ""
