"""The three services, played on this Mac, for `run.sh dry` and the tests. It answers in the form asked for, with real quotes of the text it got."""
import json, re, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def answer(text, form):
    if "<parts>" in text:  # joins as told: everything, once
        parts = [json.loads(l) for l in text.split("<parts>\n")[1].splitlines() if l.startswith("{")]
        one = [i["at"] for p in parts for i in p["decisions"] + p["open"]][:1]
        return {"title": "Dry", "summary": [{"what": "Dry.", "at": one}], "decisions": [d for p in parts for d in p["decisions"]], "open": [d for p in parts for d in p["open"]]}
    said = [t for t in re.findall(r"^\[(\d+:\d\d)\] (Me|Them): (.+)$", text, re.M) if len(t[2].split()) > 6]
    some = [{"what": "dry", "quote": " ".join(w.split()[:6]), "at": at, "owner": "me" if who == "Me" else "unknown", "due": None, "due_said": None} for at, who, w in said[::9]]
    out = {"decisions": [{k: s[k] for k in ("what", "quote", "at")} for s in some[::3]], "open": some[1::3]}
    return {"title": "Dry", "summary": [{"what": "Dry.", "at": [s["at"] for s in some[:2]]}, {"what": "No turn.", "at": ["99:59"]}], **out} if "summary" in form["properties"] else out


class Service(BaseHTTPRequestHandler):
    hook = None  # a test puts a function here: (service, body, headers) to (status, headers, answer) or None
    seen = []

    def do_POST(self):
        b = json.loads(self.rfile.read(int(self.headers["content-length"])))
        service = {"/v1/messages": "anthropic", "/v1/chat/completions": "openai", "/api/v1/chat/completions": "openrouter"}[self.path]
        type(self).seen.append((service, b, dict(self.headers)))
        out = type(self).hook and type(self).hook(service, b, self.headers)
        status, headers, a = out or (200, {}, good(service, b))
        a = a if isinstance(a, bytes) else json.dumps(a).encode()
        self.send_response(status)
        [self.send_header(k, v) for k, v in {**headers, "content-length": str(len(a))}.items()]
        self.end_headers()
        self.wfile.write(a)

    def log_message(self, *a):
        pass


def good(service, b, **change):
    text = b["messages"][0]["content"]
    form = b["output_config"]["format"]["schema"] if service == "anthropic" else b["response_format"]["json_schema"]["schema"]
    out = json.dumps(answer(text, form), ensure_ascii=False)
    i, o = len(text) // 4, len(out) // 4 + 500
    if service == "anthropic":
        a = {"model": b["model"], "stop_reason": "end_turn", "content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": out}], "usage": {"input_tokens": i, "output_tokens": o, "output_tokens_details": {"thinking_tokens": 500}}}
    else:
        a = {"model": b["model"], **({"provider": "Groq"} if service == "openrouter" else {}), "choices": [{"finish_reason": "stop", "message": {"content": out}}], "usage": {"prompt_tokens": i, "completion_tokens": o, "completion_tokens_details": {"reasoning_tokens": 500}}}
    return {**a, **change}


def start():
    s = ThreadingHTTPServer(("127.0.0.1", 0), Service)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    return s.server_port
