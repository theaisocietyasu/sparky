"""Stub Platform: the four routes the engine calls, with search as BM25 over a fixed corpus.

Usage: python3 stub_platform.py PORT CORPUS_JSONL
"""

# a fake Platform, so the benchmark needs no server, no token and no internet. same routes as the
# real one, but the search runs over the frozen wikipedia pages.

import json
import math
import re
import sys
from collections import Counter
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

# Source keys the real Platform publishes that the repo eval cases name. Every one searches the same corpus.
SOURCES = ["web", "library_hours", "course_catalog", "courses", "dining", "clubs", "events"]
NOTHING = (
    "Nothing came back for that query. Search again with the subject named differently or with no source, or "
    "read the page when you know its url."
)
SPEC = {
    "name": "search",
    "description": (
        "Search for anything about the org's campus: stored pages first, then the live source you name, then the "
        "web. Nothing is looked up before you call it. Name a source for something current, such as hours today, "
        "open seats, shuttle times, events or scores. Send several searches with different wording in one step."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "query": {
                "type": "string", "minLength": 1, "maxLength": 1000,
                "description": "What to search for, in keywords. It is the whole request: name the subject in full, "
                "with no pronoun. Bad: hours. Good: Hayden Library hours Sunday.",
            },
            "source": {
                "enum": SOURCES,
                "description": "Narrows the search to one source. Leave it out unless the question is plainly "
                "about that one source.",
            },
        },
        "required": ["query"],
        "additionalProperties": False,
    },
}
TOP_K = 4
MIN_SCORE = 4.0
WORD = re.compile(r"[a-z0-9]+")
# words that are in every passage tell us nothing. "asu" is in all of them, so matching on it
# helps nobody.
STOP = set("the a an of and or in on at to for is are was were be by with as from that this it its what when where "
           "who which how does do did can i my me you your asu arizona state university".split())


def words(text):
    return [w for w in WORD.findall(text.lower()) if w not in STOP]


# bm25 is the classic keyword search, and the idea is simple. a passage scores higher when:
# 1. it has your words (tf), but the 10th time a word shows up counts way less than the 1st
# 2. those words are rare (idf). "mullett" narrows it down, "campus" doesnt
# 3. its short. one hit in 50 words means more than one hit in 5000
#
# k1 is how fast point 1 flattens out, b is how much point 3 matters. no embeddings, no gpu.
class Bm25:
    """Okapi BM25, k1 1.5, b 0.75, over passages of about 700 characters cut at paragraph breaks."""

    def __init__(self, pages):
        self.passages = []
        for p in pages:
            buf = ""
            for para in p["text"].split("\n"):
                para = para.strip()
                if not para or para.startswith("=="):
                    if para.startswith("=="):
                        buf += ("\n" if buf else "") + para.strip("= ") + ":"
                    continue
                buf += ("\n" if buf else "") + para
                if len(buf) >= 700:
                    self.passages.append((p, buf))
                    buf = ""
            if buf:
                self.passages.append((p, buf))
        self.tf = [Counter(words(p["title"] + " " + t)) for p, t in self.passages]
        self.len = [sum(c.values()) for c in self.tf]
        self.avg = sum(self.len) / len(self.len)
        df = Counter(w for c in self.tf for w in c)
        n = len(self.tf)
        self.idf = {w: math.log(1 + (n - d + 0.5) / (d + 0.5)) for w, d in df.items()}

    def search(self, query, k=TOP_K):
        q = words(query)
        scored = []
        for i, c in enumerate(self.tf):
            s = 0.0
            for w in q:
                f = c.get(w)
                if f:
                    s += self.idf[w] * f * 2.5 / (f + 1.5 * (0.25 + 0.75 * self.len[i] / self.avg))
            if s > 0:
                scored.append((s, i))
        scored.sort(reverse=True)
        return [(s, self.passages[i]) for s, i in scored[:k]]


class Handler(BaseHTTPRequestHandler):
    index: Bm25
    log_file = None

    def log_message(self, *args):
        pass

    def send(self, status, body):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path == "/health":
            return self.send(200, {"status": "healthy"})
        if self.path == "/api/tools":
            return self.send(200, {"tools": [SPEC]})
        if self.path == "/api/asu/queries":
            return self.send(200, {"queries": [{"key": s, "description": s, "params": []} for s in SOURCES]})
        return self.send(404, {"error": "not found"})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}")
        if self.path == "/api/knowledge/discovered":
            return self.send(200, {"ok": True})
        if self.path != "/api/tools/search":
            return self.send(404, {"error": "not found"})
        query, source = body.get("query"), body.get("source")
        if not isinstance(query, str) or not query.strip():
            return self.send(422, {"error": "query must be text of at most 1000 characters"})
        if source not in (None, "") and source not in SOURCES:
            return self.send(422, {"error": f"source {source!r} is not one of: {', '.join(SOURCES)}"})
        hits = [(s, p) for s, p in self.index.search(query) if s >= MIN_SCORE]
        if Handler.log_file:
            with open(Handler.log_file, "a") as f:
                f.write(json.dumps({"query": query, "source": source,
                                    "hits": [[round(s, 2), p[0]["title"]] for s, p in hits]}) + "\n")
        if not hits:
            return self.send(200, {"result": {"from": "none", "note": NOTHING}})
        results = [{"title": p["title"], "url": p["url"], "fetched_at": p["fetched_at"], "content": t}
                   for _, (p, t) in hits]
        return self.send(200, {"result": {"from": "stored", "results": results}})


def main():
    port, corpus = int(sys.argv[1]), sys.argv[2]
    Handler.log_file = sys.argv[3] if len(sys.argv) > 3 else None
    pages = [json.loads(line) for line in open(corpus) if line.strip()]
    Handler.index = Bm25(pages)
    print(f"stub platform on :{port}, {len(Handler.index.passages)} passages from {len(pages)} pages", flush=True)
    ThreadingHTTPServer.daemon_threads = True
    ThreadingHTTPServer.request_queue_size = 1024
    ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()


if __name__ == "__main__":
    main()
