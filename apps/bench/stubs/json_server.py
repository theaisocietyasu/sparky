"""The small HTTP server under both stubs: JSON in, JSON out, one thread per request."""

import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class JsonHandler(BaseHTTPRequestHandler):
    """Reads and sends JSON. A stub inherits from it and writes only its routes."""

    def log_message(self, *args):
        pass

    def read_json(self):
        length = int(self.headers.get("Content-Length", 0))
        return json.loads(self.rfile.read(length) or b"{}")

    def send_json(self, body, status=200):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def serve(port, handler):
    """Answers on localhost until the process is stopped."""
    ThreadingHTTPServer.daemon_threads = True
    # how many connections may wait in line. the default is 5, and then a load test measures the
    # line and not the engine.
    ThreadingHTTPServer.request_queue_size = 1024
    ThreadingHTTPServer(("127.0.0.1", port), handler).serve_forever()
