#!/usr/bin/env python3
"""Local OpenAI-compatible reverse proxy that logs exact Sparky engine <-> teacher traffic.

Reads the upstream API key strictly from the TEACHER_API_KEY environment variable
and never logs, prints, or writes any secret or Authorization header.
"""

# we need to record exactly what the big model (the teacher) sees and says, to train the small one
# on it. but why a proxy and not just logging in the engine? because this way we dont touch the
# engine at all. it thinks its talking to a normal model server, and we sit in the middle and
# write everything down.
#
# engine -> this proxy -> teacher
#              |
#              v
#        proxy_calls.jsonl

from __future__ import annotations

import argparse
import itertools
import json
import os
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any

import httpx

from chat_stream import join_chunks, parse_event

READ_TIMEOUT_SECS = 120.0
MAX_ERROR_CHARS = 500
#: The only fields of a request that are logged. A list of what we DO keep, so a new field, or
#: anything secret, never lands in the log by accident.
LOGGED_FIELDS = ("model", "messages", "tools", "temperature", "max_tokens", "chat_template_kwargs")


class Teacher:
    """The model server behind the proxy, and the key only the proxy knows."""

    def __init__(self, base_url: str, api_key: str):
        self.base_url = base_url.rstrip("/")
        self.headers = {"Authorization": f"Bearer {api_key}"}
        self.client = httpx.Client(
            timeout=httpx.Timeout(connect=15.0, read=READ_TIMEOUT_SECS, write=30.0, pool=30.0),
            limits=httpx.Limits(max_connections=32, max_keepalive_connections=16),
        )

    def get(self, path: str) -> httpx.Response:
        return self.client.get(self.url_of(path), headers=self.headers)

    def post(self, path: str, body: bytes) -> httpx.Response:
        return self.client.post(self.url_of(path), content=body, headers=self.json_headers)

    def stream(self, path: str, body: bytes) -> Any:
        """Like post, but the answer can be read line by line while it is written."""
        url = self.url_of(path)
        return self.client.stream("POST", url, content=body, headers=self.json_headers)

    def url_of(self, path: str) -> str:
        return self.base_url + path.removeprefix("/v1")

    @property
    def json_headers(self) -> dict[str, str]:
        return {"Content-Type": "application/json", **self.headers}


class CallLog:
    """The log file. One line per call, also when many calls end at the same time."""

    def __init__(self, path: str):
        self.path = path
        self.lock = threading.Lock()
        self.numbers = itertools.count(1)

    def start(self, request: dict[str, Any]) -> LoggedCall:
        return LoggedCall(self, next(self.numbers), request)

    def write(self, record: dict[str, Any]) -> None:
        line = json.dumps(record, ensure_ascii=False) + "\n"
        with self.lock, open(self.path, "a", encoding="utf-8") as log:
            log.write(line)


class LoggedCall:
    """One call from its start until its line is written."""

    def __init__(self, log: CallLog, number: int, request: dict[str, Any]):
        self.log = log
        self.number = number
        self.request = {field: request.get(field) for field in LOGGED_FIELDS}
        self.started = time.time()

    def answered(self, status: int, response: dict[str, Any]) -> None:
        self.write({"status": status, "request": self.request, "response": response})

    def failed(self, status: int, error: str) -> None:
        self.write({"status": status, "error": error[:MAX_ERROR_CHARS], "request": self.request})

    def write(self, outcome: dict[str, Any]) -> None:
        times = {"ts_start": self.started, "ts_end": time.time()}
        self.log.write({"seq": self.number, **times, **outcome})


class ProxyHandler(BaseHTTPRequestHandler):
    """What the engine talks to. Every path goes to the teacher, only POSTs are logged."""

    protocol_version = "HTTP/1.1"
    teacher: Teacher
    log: CallLog
    system_hint = ""

    def log_message(self, format: str, *args: Any) -> None:
        pass

    def do_GET(self) -> None:
        if self.path == "/health":
            self.send_json(200, {"status": "ok"})
            return
        response = self.teacher.get(self.path)
        self.pass_on(response)

    def do_POST(self) -> None:
        raw = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        request = json.loads(raw)
        call = self.log.start(request)
        body = add_hint(request, self.system_hint) or raw
        if request.get("stream"):
            try:
                self.stream_answer(body, call)
            except Exception as error:
                call.failed(502, str(error))
        else:
            self.send_answer(body, call)

    def send_answer(self, body: bytes, call: LoggedCall) -> None:
        try:
            response = self.teacher.post(self.path, body)
        except Exception as error:
            self.send_json(502, {"error": str(error)})
            return
        self.pass_on(response)
        call.answered(response.status_code, read_answer(response))

    def stream_answer(self, body: bytes, call: LoggedCall) -> None:
        with self.teacher.stream(self.path, body) as response:
            if response.status_code != 200:
                response.read()
                self.pass_on(response, default_type="text/event-stream")
                call.failed(response.status_code, response.content.decode("utf-8", "replace"))
                return
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-cache")
            self.send_header("Transfer-Encoding", "chunked")
            self.end_headers()
            # pass every line on right away and keep a copy. if we waited for the whole answer
            # first, the engine would think the model hangs.
            chunks = []
            for line in response.iter_lines():
                self.send_chunk((line + "\n").encode("utf-8"))
                chunk = parse_event(line)
                if chunk is not None:
                    chunks.append(chunk)
            # an empty chunk is how http says "that was all".
            self.send_chunk(b"")
        call.answered(200, join_chunks(chunks))

    def send_chunk(self, data: bytes) -> None:
        self.wfile.write(f"{len(data):x}\r\n".encode("ascii") + data + b"\r\n")
        self.wfile.flush()

    def send_json(self, status: int, body: dict[str, Any]) -> None:
        self.send_body(status, "application/json", json.dumps(body).encode("utf-8"))

    def pass_on(self, response: httpx.Response, default_type: str = "application/json") -> None:
        """The teacher's answer as it came."""
        content_type = response.headers.get("content-type", default_type)
        self.send_body(response.status_code, content_type, response.content)

    def send_body(self, status: int, content_type: str, data: bytes) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def main() -> None:
    args = parse_args()
    # pop and not get: take it and remove it from the environment, so nothing we start or print
    # later can see it.
    api_key = os.environ.pop("TEACHER_API_KEY", "")
    if not api_key:
        print("TEACHER_API_KEY env var is required", file=sys.stderr)
        sys.exit(1)

    ProxyHandler.teacher = Teacher(args.upstream, api_key)
    ProxyHandler.log = CallLog(args.log)
    ProxyHandler.system_hint = read_hint(args.system_hint_file)
    ThreadingHTTPServer.daemon_threads = True
    ThreadingHTTPServer.request_queue_size = 256
    server = ThreadingHTTPServer(("127.0.0.1", args.port), ProxyHandler)
    print(f"teacher_proxy listening on 127.0.0.1:{args.port} -> {args.upstream}", flush=True)
    server.serve_forever()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument(
        "--upstream", required=True, help="OpenAI-compatible base URL of the teacher"
    )
    parser.add_argument("--log", required=True)
    parser.add_argument("--system-hint-file", default="")
    return parser.parse_args()


def read_hint(path: str) -> str:
    if not path or not os.path.exists(path):
        return ""
    with open(path, encoding="utf-8") as hint:
        return hint.read().strip()


# this is the neat trick (context distillation). we whisper extra tips to the teacher so it
# answers better, but log the prompt WITHOUT the tips. so the small model learns to give the good
# answer without ever needing the tips.
def add_hint(request: dict[str, Any], hint: str) -> bytes | None:
    """The request with the hint at the end of its system prompt, or None when it gets none."""
    messages = request.get("messages") or []
    if not hint or not request.get("tools") or not messages:
        return None
    system = messages[0]
    if system.get("role") != "system":
        return None
    content = system.get("content")
    if isinstance(content, str):
        hinted: Any = f"{content}\n\n{hint}"
    elif isinstance(content, list) and content and isinstance(content[-1], dict):
        last = content[-1]
        if "text" not in last:
            return None
        hinted = [*content[:-1], {**last, "text": f"{last['text']}\n\n{hint}"}]
    else:
        return None
    # a copy, because the request itself goes into the log and has to stay as it was.
    hinted_messages = [{**system, "content": hinted}, *messages[1:]]
    return json.dumps({**request, "messages": hinted_messages}).encode("utf-8")


def read_answer(response: httpx.Response) -> dict[str, Any]:
    """The message of an answer that was not streamed. Empty when there is none to read."""
    if response.status_code != 200:
        return {}
    try:
        body = response.json()
        choice = (body.get("choices") or [{}])[0]
        message = choice.get("message") or {}
        return {
            "content": message.get("content") or "",
            "reasoning_content": message.get("reasoning_content") or message.get("reasoning") or "",
            "tool_calls": message.get("tool_calls") or [],
            "finish_reason": choice.get("finish_reason"),
            "usage": body.get("usage"),
        }
    except Exception:
        return {}


if __name__ == "__main__":
    main()
