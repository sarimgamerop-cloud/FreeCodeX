"""Tiny local dashboard server: / (page) and /status.json (live status file)."""

import http.server
import os
import threading
from pathlib import Path

from .status import DEFAULT_STATUS

PAGE = Path(__file__).resolve().parent / "web" / "dashboard.html"


def make_handler(status_path):
    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):  # noqa: N802
            if self.path.split("?")[0] == "/status.json":
                try:
                    body, kind = open(status_path, "rb").read(), "application/json"
                except OSError:
                    body, kind = b"{}", "application/json"
            else:
                body, kind = PAGE.read_bytes(), "text/html; charset=utf-8"
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    return Handler


def serve(port=8765, status_path=None, background=False):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), make_handler(status_path or DEFAULT_STATUS))
    print("dashboard: http://127.0.0.1:%d" % port, flush=True)
    if background:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        return server
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    return server
