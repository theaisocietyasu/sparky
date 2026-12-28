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
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ANSWER = "Hayden Library is on the Tempe campus. Its hours are on the library site."
N_CTX = 8192


# it plays exactly one normal turn: first call -> "i want to search", then once it sees a tool
# result -> a short answer. so the engine goes through its full loop.
def reply(req):
    msgs = req.get("messages", [])
    if not req.get("tools"):
        return {"content": "OK"}
    if not any(m.get("role") == "tool" for m in msgs):
        last = next((m for m in reversed(msgs) if m.get("role") == "user"), {})
        text = last.get("content") if isinstance(last.get("content"), str) else "Hayden Library hours"
        call = {"id": "call_" + uuid.uuid4().hex[:8], "type": "function",
                "function": {"name": "search", "arguments": json.dumps({"query": text[:200]})}}
        return {"content": None, "tool_calls": [call]}
    return {"content": ANSWER}


class Handler(BaseHTTPRequestHandler):
    delay = 0.0
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def send(self, body):
        data = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path.startswith("/props"):
            return self.send({"default_generation_settings": {"n_ctx": N_CTX}})
        if self.path.startswith("/v1/models"):
            return self.send({"object": "list", "data": [{"id": "stub", "object": "model"}]})
        return self.send({"status": "ok"})

    def do_POST(self):
        req = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}")
        if self.delay:
            time.sleep(self.delay)
        msg = reply(req)
        usage = {"prompt_tokens": 1000, "completion_tokens": 20, "total_tokens": 1020}
        rid, created = "chatcmpl-" + uuid.uuid4().hex[:12], int(time.time())
        finish = "tool_calls" if msg.get("tool_calls") else "stop"
        if not req.get("stream"):
            return self.send({"id": rid, "object": "chat.completion", "created": created, "model": "stub",
                              "choices": [{"index": 0, "finish_reason": finish,
                                           "message": {"role": "assistant", **msg}}],
                              "usage": usage})
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Connection", "close")
        self.end_headers()
        delta = {"role": "assistant"}
        if msg.get("tool_calls"):
            delta["tool_calls"] = [{"index": 0, **msg["tool_calls"][0]}]
        else:
            delta["content"] = msg["content"]
        chunks = [{"index": 0, "delta": delta, "finish_reason": None},
                  {"index": 0, "delta": {}, "finish_reason": finish}]
        for i, ch in enumerate(chunks):
            frame = {"id": rid, "object": "chat.completion.chunk", "created": created, "model": "stub",
                     "choices": [ch]}
            if i == len(chunks) - 1:
                frame["usage"] = usage
            self.wfile.write(f"data: {json.dumps(frame)}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()
        self.close_connection = True


def main():
    port = int(sys.argv[1])
    Handler.delay = float(sys.argv[2]) / 1000 if len(sys.argv) > 2 else 0.0
    print(f"stub model on :{port}, delay {Handler.delay * 1000:.0f} ms", flush=True)
    ThreadingHTTPServer.daemon_threads = True
    ThreadingHTTPServer.request_queue_size = 1024
    ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()


if __name__ == "__main__":
    main()
