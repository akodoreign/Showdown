"""Local server for the game with caching off, so a browser refresh always gets the latest files.
  python tools/serve.py            (from the fightinggame folder; port 8765)"""
import http.server
import os

os.chdir(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


class NoCache(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


http.server.ThreadingHTTPServer(("127.0.0.1", 8765), NoCache).serve_forever()
