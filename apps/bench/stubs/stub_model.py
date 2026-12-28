"""Stub OpenAI-compatible chat server for measuring the engine without a model.

The first call of a turn that offers tools gets one search tool call; every later call gets a short answer.
A call that offers no tools (the grounding check) gets OK. DELAY_MS holds each reply that long.

Usage: python3 stub_model.py PORT [DELAY_MS]
"""

# a fake model that always answers instantly with the same thing. sounds silly, but its how we
# measure everything that is NOT the model. a real one takes seconds and swamps the few ms our
# code takes.

import json
import sys
import time
import uuid

from json_server import JsonHandler, serve

ANSWER = "Hayden Library is on the Tempe campus. Its hours are on the library site."
DEFAULT_QUERY = "Hayden Library hours"
MAX_QUERY_CHARS = 200
CONTEXT_TOKENS = 8192
USAGE = {"prompt_tokens": 1000, "completion_tokens": 20, "total_tokens": 1020}


class ModelHandler(JsonHandler):
    protocol_version = "HTTP/1.1"
    delay_secs = 0.0

    def do_GET(self):
        if self.path.startswith("/props"):
            self.send_json({"default_generation_settings": {"n_ctx": CONTEXT_TOKENS}})
        elif self.path.startswith("/v1/models"):
            self.send_json({"object": "list", "data": [{"id": "stub", "object": "model"}]})
        else:
            self.send_json({"status": "ok"})

    def do_POST(self):
        request = self.read_json()
        if self.delay_secs:
            time.sleep(self.delay_secs)
        message = build_reply(request)
        finish_reason = "tool_calls" if message.get("tool_calls") else "stop"
        completion = {"id": "chatcmpl-" + uuid.uuid4().hex[:12], "created": int(time.time()), "model": "stub"}
        if request.get("stream"):
            self.stream_reply(completion, message, finish_reason)
        else:
            choice = {"index": 0, "finish_reason": finish_reason, "message": {"role": "assistant", **message}}
            self.send_json({**completion, "object": "chat.completion", "choices": [choice], "usage": USAGE})

    def stream_reply(self, completion, message, finish_reason):
        """The reply in two chunks: all of it, then how it finished and what it used."""
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Connection", "close")
        self.end_headers()
        delta = {"role": "assistant"}
        if message.get("tool_calls"):
            delta["tool_calls"] = [{"index": 0, **message["tool_calls"][0]}]
        else:
            delta["content"] = message["content"]
        chunk = {**completion, "object": "chat.completion.chunk"}
        self.send_event({**chunk, "choices": [{"index": 0, "delta": delta, "finish_reason": None}]})
        last_choice = {"index": 0, "delta": {}, "finish_reason": finish_reason}
        self.send_event({**chunk, "choices": [last_choice], "usage": USAGE})
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()
        self.close_connection = True

    def send_event(self, chunk):
        self.wfile.write(f"data: {json.dumps(chunk)}\n\n".encode())


def main():
    port = int(sys.argv[1])
    delay_ms = float(sys.argv[2]) if len(sys.argv) > 2 else 0.0
    ModelHandler.delay_secs = delay_ms / 1000
    print(f"stub model on :{port}, delay {delay_ms:.0f} ms", flush=True)
    serve(port, ModelHandler)


# it plays exactly one normal turn: first call -> "i want to search", then once it sees a tool
# result -> a short answer. so the engine goes through its full loop.
def build_reply(request):
    messages = request.get("messages", [])
    if not request.get("tools"):
        return {"content": "OK"}
    if any(message.get("role") == "tool" for message in messages):
        return {"content": ANSWER}
    arguments = json.dumps({"query": last_question(messages)[:MAX_QUERY_CHARS]})
    call = {
        "id": "call_" + uuid.uuid4().hex[:8],
        "type": "function",
        "function": {"name": "search", "arguments": arguments},
    }
    return {"content": None, "tool_calls": [call]}


def last_question(messages):
    for message in reversed(messages):
        if message.get("role") == "user":
            content = message.get("content")
            return content if isinstance(content, str) else DEFAULT_QUERY
    return DEFAULT_QUERY


if __name__ == "__main__":
    main()
