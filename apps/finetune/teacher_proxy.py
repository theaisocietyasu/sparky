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


class ProxyState:
    def __init__(
        self,
        upstream: str,
        api_key: str,
        log_path: str,
        timeout: float = 120.0,
        system_hint: str = "",
    ):
        self.upstream = upstream.rstrip("/")
        self.api_key = api_key
        self.log_path = log_path
        self.system_hint = system_hint.strip()
        self.lock = threading.Lock()
        self.seq = itertools.count(1)
        self.client = httpx.Client(
            timeout=httpx.Timeout(connect=15.0, read=timeout, write=30.0, pool=30.0),
            limits=httpx.Limits(max_connections=32, max_keepalive_connections=16),
        )

    def write_log(self, record: dict[str, Any]) -> None:
        line = json.dumps(record, ensure_ascii=False) + "\n"
        with self.lock:
            with open(self.log_path, "a", encoding="utf-8") as f:
                f.write(line)


# streaming sends the answer in crumbs: "Hay", "den", " Lib"... here we glue them back into one
# message, because thats what we train on.
def reassemble_sse(chunks: list[dict[str, Any]]) -> dict[str, Any]:
    content_parts: list[str] = []
    reasoning_parts: list[str] = []
    tc_map: dict[int, dict[str, Any]] = {}
    finish_reason: str | None = None
    usage: dict[str, Any] | None = None

    for ch in chunks:
        if ch.get("usage"):
            usage = ch["usage"]
        choices = ch.get("choices") or []
        if not choices:
            continue
        c0 = choices[0]
        if c0.get("finish_reason"):
            finish_reason = c0["finish_reason"]
        delta = c0.get("delta") or {}
        if delta.get("content"):
            content_parts.append(delta["content"])
        rc = delta.get("reasoning_content") or delta.get("reasoning")
        if rc:
            reasoning_parts.append(rc)
        for tc in delta.get("tool_calls") or []:
            idx = tc.get("index", 0)
            # tool calls come in crumbs too, and two of them can be mixed together. index says
            # which call a crumb belongs to, so keep one bucket per index and keep adding to it.
            entry = tc_map.setdefault(
                idx,
                {"id": "", "type": "function", "function": {"name": "", "arguments": ""}},
            )
            if tc.get("id"):
                entry["id"] = tc["id"]
            if tc.get("type"):
                entry["type"] = tc["type"]
            fn = tc.get("function") or {}
            if fn.get("name"):
                entry["function"]["name"] += fn["name"]
            if fn.get("arguments"):
                entry["function"]["arguments"] += fn["arguments"]

    tool_calls = [tc_map[i] for i in sorted(tc_map)]
    return {
        "content": "".join(content_parts),
        "reasoning_content": "".join(reasoning_parts),
        "tool_calls": tool_calls,
        "finish_reason": finish_reason,
        "usage": usage,
    }


def make_handler(state: ProxyState):
    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, format: str, *args: Any) -> None:
            pass

        def _send_json(self, status: int, body: dict[str, Any]) -> None:
            data = json.dumps(body).encode("utf-8")
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self) -> None:
            if self.path == "/health":
                return self._send_json(200, {"status": "ok"})
            target = state.upstream + self.path.removeprefix("/v1")
            headers = {"Authorization": f"Bearer {state.api_key}"}
            r = state.client.get(target, headers=headers)
            self.send_response(r.status_code)
            self.send_header("Content-Type", r.headers.get("content-type", "application/json"))
            self.send_header("Content-Length", str(len(r.content)))
            self.end_headers()
            self.wfile.write(r.content)

        def do_POST(self) -> None:
            length = int(self.headers.get("Content-Length", 0))
            raw = self.rfile.read(length)
            req_body = json.loads(raw.decode("utf-8"))
            is_stream = bool(req_body.get("stream"))
            send_raw = raw
            # this is the neat trick (context distillation). we whisper extra tips to the teacher
            # so it answers better, but log the prompt WITHOUT the tips. so the small model learns
            # to give the good answer without ever needing the tips.
            # Optional teacher-only hint for context distillation; logged request stays unmodified.
            if state.system_hint and req_body.get("tools"):
                msgs = req_body.get("messages") or []
                if msgs and msgs[0].get("role") == "system":
                    mod = json.loads(raw.decode("utf-8"))
                    c0 = mod["messages"][0].get("content")
                    if isinstance(c0, str):
                        mod["messages"][0]["content"] = c0 + "\n\n" + state.system_hint
                        send_raw = json.dumps(mod).encode("utf-8")
                    elif isinstance(c0, list) and c0 and isinstance(c0[-1], dict) and "text" in c0[-1]:
                        c0[-1]["text"] = c0[-1]["text"] + "\n\n" + state.system_hint
                        send_raw = json.dumps(mod).encode("utf-8")
            target = state.upstream + self.path.removeprefix("/v1")
            headers = {
                "Content-Type": "application/json",
                "Authorization": f"Bearer {state.api_key}",
            }
            seq = next(state.seq)
            ts_start = time.time()

            if is_stream:
                chunks: list[dict[str, Any]] = []
                try:
                    with state.client.stream("POST", target, content=send_raw, headers=headers) as r:
                        status = r.status_code
                        ctype = r.headers.get("content-type", "text/event-stream")
                        if status != 200:
                            err_body = r.read()
                            self.send_response(status)
                            self.send_header("Content-Type", ctype)
                            self.send_header("Content-Length", str(len(err_body)))
                            self.end_headers()
                            self.wfile.write(err_body)
                            state.write_log(
                                {
                                    "seq": seq,
                                    "ts_start": ts_start,
                                    "ts_end": time.time(),
                                    "status": status,
                                    "error": err_body.decode("utf-8", "replace")[:500],
                                    "request": _sanitize_req(req_body),
                                }
                            )
                            return

                        self.send_response(200)
                        self.send_header("Content-Type", "text/event-stream")
                        self.send_header("Cache-Control", "no-cache")
                        self.send_header("Transfer-Encoding", "chunked")
                        self.end_headers()

                        # pass every line on right away and keep a copy. if we waited for the
                        # whole answer first, the engine would think the model hangs.
                        for line in r.iter_lines():
                            out = (line + "\n").encode("utf-8")
                            self.wfile.write(f"{len(out):x}\r\n".encode("ascii"))
                            self.wfile.write(out)
                            self.wfile.write(b"\r\n")
                            self.wfile.flush()
                            if line.startswith("data: "):
                                payload = line[6:].strip()
                                if payload and payload != "[DONE]":
                                    try:
                                        chunks.append(json.loads(payload))
                                    except json.JSONDecodeError:
                                        pass
                        self.wfile.write(b"0\r\n\r\n")
                        self.wfile.flush()
                except Exception as e:
                    state.write_log(
                        {
                            "seq": seq,
                            "ts_start": ts_start,
                            "ts_end": time.time(),
                            "status": 502,
                            "error": str(e)[:500],
                            "request": _sanitize_req(req_body),
                        }
                    )
                    return

                state.write_log(
                    {
                        "seq": seq,
                        "ts_start": ts_start,
                        "ts_end": time.time(),
                        "status": 200,
                        "request": _sanitize_req(req_body),
                        "response": reassemble_sse(chunks),
                    }
                )
            else:
                try:
                    r = state.client.post(target, content=send_raw, headers=headers)
                except Exception as e:
                    self._send_json(502, {"error": str(e)})
                    return
                self.send_response(r.status_code)
                self.send_header("Content-Type", r.headers.get("content-type", "application/json"))
                self.send_header("Content-Length", str(len(r.content)))
                self.end_headers()
                self.wfile.write(r.content)

                resp_obj: dict[str, Any] = {}
                if r.status_code == 200:
                    try:
                        d = r.json()
                        c0 = (d.get("choices") or [{}])[0]
                        msg = c0.get("message") or {}
                        resp_obj = {
                            "content": msg.get("content") or "",
                            "reasoning_content": msg.get("reasoning_content")
                            or msg.get("reasoning")
                            or "",
                            "tool_calls": msg.get("tool_calls") or [],
                            "finish_reason": c0.get("finish_reason"),
                            "usage": d.get("usage"),
                        }
                    except Exception:
                        pass
                state.write_log(
                    {
                        "seq": seq,
                        "ts_start": ts_start,
                        "ts_end": time.time(),
                        "status": r.status_code,
                        "request": _sanitize_req(req_body),
                        "response": resp_obj,
                    }
                )

    return Handler


# a list of what we DO keep. so a new field, or anything secret, never lands in the log by
# accident.
def _sanitize_req(req_body: dict[str, Any]) -> dict[str, Any]:
    return {
        "model": req_body.get("model"),
        "messages": req_body.get("messages"),
        "tools": req_body.get("tools"),
        "temperature": req_body.get("temperature"),
        "max_tokens": req_body.get("max_tokens"),
        "chat_template_kwargs": req_body.get("chat_template_kwargs"),
    }


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--port", type=int, required=True)
    p.add_argument("--upstream", required=True, help="OpenAI-compatible base URL of the teacher")
    p.add_argument("--log", required=True)
    p.add_argument("--system-hint-file", default="")
    args = p.parse_args()

    # pop and not get: take it and remove it from the environment, so nothing we start or print
    # later can see it.
    api_key = os.environ.pop("TEACHER_API_KEY", "")
    if not api_key:
        print("TEACHER_API_KEY env var is required", file=sys.stderr)
        sys.exit(1)

    hint = ""
    if args.system_hint_file and os.path.exists(args.system_hint_file):
        with open(args.system_hint_file, encoding="utf-8") as f:
            hint = f.read()

    state = ProxyState(args.upstream, api_key, args.log, system_hint=hint)
    ThreadingHTTPServer.daemon_threads = True
    ThreadingHTTPServer.request_queue_size = 256
    srv = ThreadingHTTPServer(("127.0.0.1", args.port), make_handler(state))
    print(f"teacher_proxy listening on 127.0.0.1:{args.port} -> {args.upstream}", flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    main()
