"""Spec 1293, slice 0: serves the call stand-in on this machine only and writes what each page did,
with the same clock as Meet.swift (seconds since start, awake).  usage: serve.py PORT LOG"""
import http.server, json, pathlib, sys, time, urllib.parse

page = (pathlib.Path(__file__).parent / "call.html").read_bytes()
log = open(sys.argv[2], "a", buffering=1)


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        url = urllib.parse.urlsplit(self.path)
        if url.path == "/did":
            q = dict(urllib.parse.parse_qsl(url.query))
            log.write(json.dumps({"ev": "page", "t": round(time.clock_gettime(time.CLOCK_UPTIME_RAW), 3), **q}) + "\n")
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"" if url.path == "/did" else page)

    def log_message(self, *_):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Page).serve_forever()
