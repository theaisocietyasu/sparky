"""Stub Platform: the four routes the engine calls, with search as BM25 over a fixed corpus.

Usage: python3 stub_platform.py PORT CORPUS_JSONL [QUERY_LOG_JSONL]
"""

# a fake Platform, so the benchmark needs no server, no token and no internet. same routes as the
# real one, but the search runs over the frozen wikipedia pages.

import json
import sys
from pathlib import Path

from bm25 import Bm25
from json_server import JsonHandler, serve

# Source keys the real Platform publishes that the repo eval cases name. Every one searches the same corpus.
SOURCES = ["web", "library_hours", "course_catalog", "courses", "dining", "clubs", "events"]
NOTHING_FOUND = (
    "Nothing came back for that query. Search again with the subject named differently or with no source, or "
    "read the page when you know its url."
)
SEARCH_TOOL = {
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
MAX_RESULTS = 4
#: A hit below this shares a word with the query but is not about it.
MIN_SCORE = 4.0


class PlatformHandler(JsonHandler):
    index: Bm25
    query_log = None

    def do_GET(self):
        if self.path == "/health":
            self.send_json({"status": "healthy"})
        elif self.path == "/api/tools":
            self.send_json({"tools": [SEARCH_TOOL]})
        elif self.path == "/api/asu/queries":
            self.send_json({"queries": [{"key": key, "description": key, "params": []} for key in SOURCES]})
        else:
            self.send_json({"error": "not found"}, status=404)

    def do_POST(self):
        body = self.read_json()
        if self.path == "/api/knowledge/discovered":
            self.send_json({"ok": True})
        elif self.path == "/api/tools/search":
            self.search(body.get("query"), body.get("source"))
        else:
            self.send_json({"error": "not found"}, status=404)

    def search(self, query, source):
        if not isinstance(query, str) or not query.strip():
            self.send_json({"error": "query must be text of at most 1000 characters"}, status=422)
            return
        if source and source not in SOURCES:
            self.send_json({"error": f"source {source!r} is not one of: {', '.join(SOURCES)}"}, status=422)
            return
        hits = [hit for hit in self.index.search(query, MAX_RESULTS) if hit[0] >= MIN_SCORE]
        if self.query_log:
            self.log_query(query, source, hits)
        if hits:
            results = [
                {"title": page["title"], "url": page["url"], "fetched_at": page["fetched_at"], "content": text}
                for _, page, text in hits
            ]
            self.send_json({"result": {"from": "stored", "results": results}})
        else:
            self.send_json({"result": {"from": "none", "note": NOTHING_FOUND}})

    def log_query(self, query, source, hits):
        found = [[round(score, 2), page["title"]] for score, page, _ in hits]
        with open(self.query_log, "a") as log:
            log.write(json.dumps({"query": query, "source": source, "hits": found}) + "\n")


def main():
    port, corpus = int(sys.argv[1]), Path(sys.argv[2])
    pages = [json.loads(line) for line in corpus.read_text().splitlines() if line.strip()]
    PlatformHandler.index = Bm25(pages)
    PlatformHandler.query_log = sys.argv[3] if len(sys.argv) > 3 else None
    passages = len(PlatformHandler.index.passages)
    print(f"stub platform on :{port}, {passages} passages from {len(pages)} pages", flush=True)
    serve(port, PlatformHandler)


if __name__ == "__main__":
    main()
