"""The paid part of the notes study (spec 1293, section 7.1): five models write the notes of the 24 invented meetings.
A throwaway test tool, not the app. The owner starts it, through run.sh; a session never does.

  paid.py run      shows what it will send and spend, waits for "yes", asks for the two keys, then runs alone.
                   Start it again to go on where it stopped: nothing that was answered is asked or paid again
  paid.py dry      the same against a stand-in on this Mac: no key, no money, nothing leaves
  paid.py report   the numbers of what there is
  paid.py lines    the lines somebody has to name, mixed and with no model's name: judge/lines.json in its folder

It sends only the files in sent.sha256, unchanged, and refuses to open the folder of real meetings.
Its HTTP is Python's own and not the makers' libraries: nothing to install on the owner's Mac, one piece of code for both
services, and no retry that the count of the money does not see. The shape of it comes from spikes/kb-models/compare.py."""
import fcntl, getpass, hashlib, http.client, json, math, os, random, shutil, socket, ssl, statistics, subprocess, sys, tempfile, threading, time
from pathlib import Path

HERE = Path(__file__).resolve().parent


def guard(event, args):
    if event in ("open", "os.listdir", "os.scandir") and args and isinstance(args[0], (str, bytes, os.PathLike)) and ".hyperme-private" in os.path.realpath(os.fsdecode(args[0])):
        raise PermissionError("this program never opens the folder of real meetings")


sys.addaudithook(guard)
import clean, cut, notes  # noqa: E402

OUT = Path.home() / ".hyperme-meet-notes"
STOP = {"anthropic": 8.0, "openrouter": 2.0}  # USD, for all starts together
# model: (service, its name there, the maker OpenRouter must use, that maker's name in the answer, USD per million in and out)
# Prices read on 24 December 2026: OpenRouter's public list, and platform.claude.com for the two of Anthropic.
MODELS = {
    "gpt-oss-20b": ("openrouter", "openai/gpt-oss-20b", "groq", "Groq", .17, .36),
    "gpt-oss-120b": ("openrouter", "openai/gpt-oss-120b", "groq", "Groq", .33, .71),
    "gpt-6-luna": ("openrouter", "openai/gpt-6-luna", "openai", "OpenAI", .10, .50),
    "claude-haiku-5-5": ("anthropic", "claude-haiku-5-5", None, None, .10, .50),
    "claude-sonnet-5-6": ("anthropic", "claude-sonnet-5-6", None, None, 2.0, 10.0),
}
SONNET = "claude-sonnet-5-6"
LEVELS = [m for m in MODELS if m != SONNET]  # also tried at more and at less reasoning
LEFT_FOR_HAIKU = 1.0  # USD of Anthropic's that Sonnet may not touch
MARGIN = 10          # points of the user's own items: a cheaper model may take a tie only if it cannot be further behind than this
TUNE, JUDGE = [f"T{i}" for i in range(1, 9)], [f"J{i:02}" for i in range(1, 17)]
PART = 4000          # tokens
MOST_OUT = {"low": 16000, "medium": 16000, "high": 32000}  # hidden reasoning counts here too
DEADLINE = 600       # seconds for one answer
MAX_WAITS = 30       # a busy service or no network: about half an hour for one request
HOSTS = {"anthropic": ("api.anthropic.com", "/v1/messages"), "openrouter": ("openrouter.ai", "/api/v1/chat/completions")}
KEYS = {"anthropic": ("Anthropic", "sk-ant-api"), "openrouter": ("OpenRouter", "sk-or-")}

obj = lambda **p: {"type": "object", "properties": p, "required": list(p), "additionalProperties": False}
many = lambda of: {"type": "array", "items": of}
S = {"type": "string"}
DECIDED = many(obj(what=S, quote=S, at=S))
OPEN = many(obj(what=S, owner=S, due={"type": ["string", "null"]}, quote=S, at=S))
PARTS_FORM = obj(decisions=DECIDED, open=OPEN)
NOTES_FORM = obj(summary=many(S), decisions=DECIDED, open=OPEN)
FIXES_FORM = obj(fixes=many(obj(at=S, wrong=S, right=S)))


class Stop(Exception):
    """This model cannot go on."""


class Later(Stop):
    """Nothing wrong with the request: the service is busy. Start again later."""


class Limit(Stop):
    """The next request could pass the stop."""


class NotSent(Exception):
    pass


class Bad(Exception):
    """An answer that cannot be used, in one of our own words."""


def fits(v, form):
    kind = form["type"]
    if isinstance(kind, list):
        return v is None or isinstance(v, str)
    if kind == "object":
        return isinstance(v, dict) and set(v) == set(form["properties"]) and all(fits(v[k], f) for k, f in form["properties"].items())
    return isinstance(v, list) and all(fits(x, form["items"]) for x in v) if kind == "array" else isinstance(v, str)


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    new = path.with_suffix(".new")
    new.write_text(json.dumps(data, indent=1)); new.replace(path)


def sent_files():
    """What a request is made of, and what the answers are counted against."""
    return sorted([*(HERE / "read").glob("*"), *(HERE / "texts").glob("*"), *(HERE / "keys").glob("*"), *(HERE / "places").glob("*"), *(HERE / "prompts" / f"{p}.md" for p in ("one-c", "part-c", "merge", "clean-b"))])


def unchanged():
    want = dict(reversed(l.split()) for l in (HERE / "sent.sha256").read_text().splitlines())
    if {str(p.relative_to(HERE)): hashlib.sha256(p.read_bytes()).hexdigest() for p in sent_files()} != want:
        raise Stop("the invented meetings or the prompts are not the ones that were reviewed: nothing was sent")


def freeze():
    """The run takes hours, and this folder may change under it: it reads a copy of its own, checked after copying."""
    global HERE
    unchanged()
    new = OUT / "material"
    shutil.rmtree(new, ignore_errors=True)
    for p in [*sent_files(), HERE / "sent.sha256"]:
        to = new / p.relative_to(HERE)
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(p, to)
    HERE = notes.HERE = cut.HERE = clean.HERE = new
    unchanged()


class Ledger:
    """The money, by service. Booked at its most before sending, put right by what the answer says. It outlives a restart."""

    def __init__(self, path):
        self.path, self.lock = path, threading.Lock()

    def total(self, service=None):
        rows = map(json.loads, self.path.read_text().splitlines()) if self.path.exists() else ()
        return sum(r["usd"] for r in rows if service in (None, r["service"]))

    def add(self, service, usd, why):
        with open(self.path, "a") as f:
            f.write(json.dumps({"service": service, "usd": round(usd, 8), "why": why}) + "\n"); f.flush(); os.fsync(f.fileno())

    def reserve(self, service, usd, most):
        with self.lock:
            if self.total(service) + usd > most:
                raise Limit(f"the next request could pass its stop of USD {most:.0f} for {KEYS[service][0]}: not sent")
            self.add(service, usd, "reserved")

    def settle(self, service, usd, why):
        with self.lock:
            self.add(service, usd, why)


class Line:
    """The requests of one model, one at a time."""

    def __init__(self, model, key, ledger, fake=None):
        self.model, self.key, self.ledger, self.fake = model, key, ledger, fake
        self.service, self.name, self.maker, self.maker_name, self.price_in, self.price_out = MODELS[model]

    def body(self, text, form, level):
        said = [{"role": "user", "content": text}]
        if self.service == "anthropic":
            b = {"model": self.name, "max_tokens": MOST_OUT[level], "messages": said, "output_config": {"effort": level, "format": {"type": "json_schema", "schema": form}}}
        else:
            b = {"model": self.name, "max_tokens": MOST_OUT[level], "messages": said, "reasoning": {"effort": level},
                 "response_format": {"type": "json_schema", "json_schema": {"name": "notes", "strict": True, "schema": form}},
                 "provider": {"only": [self.maker], "allow_fallbacks": False, "data_collection": "deny", "zdr": True, "require_parameters": True,
                              "max_price": {"prompt": round(self.price_in * 1.02, 6), "completion": round(self.price_out * 1.02, 6)}}}
        return json.dumps(b, ensure_ascii=False).encode()

    def send(self, body):
        """Returns the status, retry-after and the answer's text. No redirect is followed and no proxy setting read."""
        host, path = HOSTS[self.service]
        if self.fake:
            c = http.client.HTTPConnection("127.0.0.1", self.fake, timeout=DEADLINE)
        else:
            c = http.client.HTTPSConnection(host, 443, timeout=DEADLINE, context=ssl.create_default_context())
        try:
            try:
                c.connect()
            except OSError:
                raise NotSent from None
            c.sock.setsockopt(socket.SOL_SOCKET, socket.SO_KEEPALIVE, 1)  # nothing comes until the whole answer does, so a sign of life every 30 s
            c.sock.setsockopt(socket.IPPROTO_TCP, getattr(socket, "TCP_KEEPALIVE", getattr(socket, "TCP_KEEPIDLE", 4)), 30)
            c.sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_KEEPINTVL, 30)
            c.sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_KEEPCNT, 4)  # a dead line shows after two and a half minutes, well before DEADLINE
            auth = {"x-api-key": self.key, "anthropic-version": "2026-10-21"} if self.service == "anthropic" else {"authorization": f"Bearer {self.key}"}
            end = time.monotonic() + DEADLINE
            c.request("POST", path, body, {"content-type": "application/json", **auth})
            r, got = c.getresponse(), b""
            while piece := r.read1(65536):
                got += piece
                if time.monotonic() > end:
                    raise TimeoutError
            return r.status, r.getheader("retry-after"), got.decode("utf-8", "replace")
        finally:
            c.close()

    def cost(self, i, o):
        return (i * self.price_in + o * self.price_out) / 1e6

    def read(self, a):
        """What an answer says about itself, the same for both services."""
        if self.service == "anthropic":
            u = a["usage"]
            i = sum(u.get(k) or 0 for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
            texts = [b["text"] for b in a.get("content") or [] if b.get("type") == "text"]
            how = {"end_turn": "stop", "max_tokens": "cut off", "refusal": "refused", "schema_enforcement_failed": "wrong form"}.get(a.get("stop_reason"), "ended oddly")
            return dict(i=i, o=u["output_tokens"], thinking=(u.get("output_tokens_details") or {}).get("thinking_tokens"), said=None, text=texts[-1] if texts else "", how=how, by=a.get("model"), right=str(a.get("model")).startswith(self.name))
        u, ch = a["usage"], a["choices"][0]
        how = {"stop": "stop", "length": "cut off", "content_filter": "refused"}.get(ch.get("finish_reason"), "ended oddly")
        return dict(i=u["prompt_tokens"], o=u["completion_tokens"], thinking=(u.get("completion_tokens_details") or {}).get("reasoning_tokens"), said=u.get("cost"), text=(ch.get("message") or {}).get("content") or "", how=how, by=a.get("provider"), right=str(a.get("provider") or self.maker_name).lower() == self.maker_name.lower())  # `only` holds it to one maker; the answer need not say which

    def ask(self, where, text, form, level="medium"):
        """`where` names the request (run, meeting, part). Returns the answer or None, the seconds and the USD of its tries."""
        body, kept = self.body(text, form, level), OUT / "kept" / self.model / "-".join(where)
        kept = kept.with_name(kept.name + ".json")
        mark = hashlib.sha256(body).hexdigest()
        if kept.exists() and (k := json.loads(kept.read_text()))["request"] == mark:
            return k["answer"], k["secs"], k["usd"]
        worst = self.cost(len(body) / 2 + 1000, MOST_OUT[level])  # two bytes a token is more than any real text needs; 1,000 for the form
        waits = bad = lost = 0
        secs = usd = 0.0

        def log(how, **more):
            with LOG, open(OUT / "calls.jsonl", "a") as f:
                f.write(json.dumps({"model": self.model, "run": where[0], "meeting": where[1], "part": where[2], "level": level, "how": how, "at": time.strftime("%Y-%m-%d %H:%M:%S"), **more}) + "\n")

        while True:
            self.ledger.reserve(self.service, worst, STOP[self.service] - (LEFT_FOR_HAIKU if self.model == SONNET else 0))
            t0, fault, booked, more, answer, said = time.monotonic(), None, worst, {}, None, 0.0
            try:
                status, wait, got = self.send(body)
            except NotSent:
                status, wait, got, booked = 0, None, "no connection", 0.0
            except (OSError, http.client.HTTPException) as e:  # it stays booked at its most
                if isinstance(e, TimeoutError) and not e.errno and time.monotonic() - t0 >= DEADLINE:
                    status, wait, got, fault = -1, None, "", "too slow"
                else:  # the network's fault, not the model's: macOS calls a dead connection a timeout too, with a number
                    status, wait, got = 0, None, "lost on the way"
                    lost += 1
            took = time.monotonic() - t0
            got = got.replace(self.key, "[key]")
            if status == 200:
                try:
                    a = json.loads(got)
                    failed = a.get("error") or (a.get("choices") or [{}])[0].get("error")
                    if failed:  # OpenRouter says 200 and then that the maker failed
                        code = failed.get("code") if isinstance(failed, dict) else None
                        status, got = code if isinstance(code, int) and code >= 400 else 502, json.dumps(failed)
                        said = (a.get("usage") or {}).get("cost")
                        said = said if isinstance(said, (int, float)) and math.isfinite(said) and said > 0 else 0.0
                    else:
                        r = self.read(a)
                        booked = max(self.cost(r["i"], r["o"]), r["said"] or 0.0)
                        if not (math.isfinite(booked) and min(r["i"], r["o"]) >= 0):
                            raise ValueError
                        more = {"in": r["i"], "out": r["o"], "thinking": r["thinking"], "by": r["by"] or "not said"}
                        if not r["right"] or booked > worst:
                            self.ledger.settle(self.service, booked - worst, "used")
                            log("wrong maker" if not r["right"] else "too dear", usd=booked, **more)
                            raise Stop(f"answered by {r['by']}, not the one asked for" if not r["right"] else "it cost more than its price allows")
                        try:
                            if r["how"] != "stop":
                                raise Bad(r["how"])
                            answer = json.loads(r["text"])
                            answer = json.loads(json.dumps(answer, ensure_ascii=False).encode("utf-8", "replace"))  # half an emoji becomes a "?", here and once
                            if not fits(answer, form):
                                raise Bad("wrong form")
                        except Bad as e:
                            answer, fault = None, str(e)
                        except ValueError:
                            fault = "not JSON"
                except (ValueError, KeyError, TypeError, IndexError, AttributeError):
                    status, got, booked = 502, UNREADABLE, worst
                    lost += 1
            if status >= 400 and any(w in got for w in ("json_validate_failed", "does not match the expected schema", "Failed to generate JSON", "Failed to validate JSON")):
                fault = "wrong form"  # Groq says it this way; whether it is paid it does not say, so it stays booked
            elif status == 403 and ("flagged" in got or '"reasons"' in got):
                fault = "refused"  # by OpenRouter, for what the text says; a key without the right is a 403 too
            if status >= 400 and not fault and got != UNREADABLE:
                booked = max(said, self.cost(len(body) / 2, 0) if status >= 500 and status not in (503, 529) else 0.0)  # refused at the door costs nothing
            self.ledger.settle(self.service, booked - worst, "used")
            usd += booked
            if status == 200 or fault:
                secs += took
                log(fault or "good", usd=booked, secs=round(took, 2), waits=waits, **more)
                bad += fault is not None
                if fault and bad < 2:
                    continue
                write(kept, {"request": mark, "answer": answer, "secs": secs, "usd": usd, "tries": bad + (fault is None)})
                return answer, secs, usd
            log(f"status {status}", why=got[:600], usd=booked)
            broke = "credit balance is too low" in got
            passing = status == 402 and (wait or "in_flight" in got)  # OpenRouter: too much on hold at once, not out of credit
            if broke or 0 < status < 500 and status not in (408, 429) and not passing:
                raise Stop("no credit left with this service" if broke else {401: "the key was not accepted", 402: "no credit left, or the key's own limit", 403: "the key may not use this", 404: "no maker is open to this account with these settings"}.get(status, f"refused ({status}): see calls.jsonl"))
            waits += 1
            if waits >= MAX_WAITS or lost >= 3:
                raise Later("busy, or no connection")
            try:
                pause = min(120.0, max(1.0, float(wait)))
            except (TypeError, ValueError):
                pause = min(60.0, 2.0 ** waits)
            time.sleep(0 if self.fake else pause)

    def notes(self, run, id, shape, level="medium"):
        """One meeting's notes, as the app would make them. A part or a joining that failed twice is a meeting with no notes."""
        done = OUT / "meetings" / self.model / run / f"{id}.json"
        if done.exists():
            return
        if shape == "whole":
            answer, secs, usd = self.ask((run, id, "whole"), notes.request("one-c", id, "read"), NOTES_FORM, level)
        else:
            parts = [self.ask((run, id, str(n)), t, PARTS_FORM, level) for n, t in enumerate(cut.requests(notes.request("part-c", id, "read"), PART), 1)]
            answer, secs, usd = None, sum(p[1] for p in parts), sum(p[2] for p in parts)
            if all(p[0] is not None for p in parts):
                answer, s, u = self.ask((run, id, "merge"), cut.merge([p[0] for p in parts]), NOTES_FORM, level)
                secs, usd = secs + s, usd + u
        if answer is not None:
            write(OUT / "answers" / self.model / run / f"{id}.json", answer)
        write(done, {"ok": answer is not None, "secs": secs, "usd": usd})

    def clean(self, id):
        for n, text in enumerate(clean.requests("clean-b", PART, id), 1):
            answer, *_ = self.ask(("clean", id, str(n)), text, FIXES_FORM)
            if answer is not None:
                write(OUT / "answers" / self.model / "clean" / f"{id}-{n}.json", answer)


LOG = threading.Lock()
UNREADABLE = "an answer nobody can read"
quiet = lambda *a: None


def score(model, run, ids, seen=None):
    return notes.score(str(OUT / "answers" / model / run), ids, "read", print=quiet, seen=seen)


def shape(model):
    """How a model reads the 16, by the rule of 7.1. Groq's free plan cannot take a whole hour in one request."""
    if MODELS[model][2] == "groq":
        return "parts"
    whole, parts = score(model, "T-whole", TUNE), score(model, "T-parts", TUNE)
    if whole["planted"] != parts["planted"]:
        return "whole" if whole["planted"] < parts["planted"] else "parts"
    noise = lambda s: s["unmatched"] + s["trap"]
    more, less = parts["mine_found"] - whole["mine_found"], noise(whole) - noise(parts)
    return "parts" if more > 2 or abs(more) <= 2 and less > 2 else "whole"  # one or two are chance


def mixed(run, work):
    """The same order for every model, another one for each run."""
    return random.Random(run).sample(work, len(work))


def stage(line, run, say):
    m = line.model
    if run == "T":
        for n, (s, id) in enumerate(mixed("T", [(s, id) for s in ("whole", "parts") for id in TUNE])):
            line.notes(f"T-{s}", id, s)
            if n == 0:
                say(f"{m}: it answers")
        s = shape(m)
        write(OUT / "shape" / f"{m}.json", s)
        spent = sum(json.loads((OUT / "meetings" / m / f"T-{s}" / f"{id}.json").read_text())["usd"] for id in TUNE)
        size = lambda ids: sum((HERE / "read" / f"{i}.txt").stat().st_size for i in ids)
        say(f"{m}: the 8 are done; it goes on with {'each meeting whole' if s == 'whole' else 'meetings in parts'}. Three times the 16 should cost about USD {3 * spent * size(JUDGE) / size(TUNE):.2f}")
        return
    s = json.loads((OUT / "shape" / f"{m}.json").read_text())
    for id in mixed(run, JUDGE):
        line.clean(id) if run == "clean" else line.notes(run, id, s, run if run in ("high", "low") else "medium")
    say(f"{m}: the 16, {dict(clean='cleaning', high='more reasoning', low='less reasoning').get(run) or f'time {run[-1]} of 3'}, done")


# No model starts a stage before all have ended the one before, so what the stops cut is the end and not one model's judging.
STAGES = [("T", list(MODELS)), ("J-1", list(MODELS)), ("J-2", list(MODELS)), ("J-3", list(MODELS)), ("clean", LEVELS), ("clean", [SONNET]), ("high", LEVELS), ("low", LEVELS)]


def go(keys, fake=None, say=lambda t: print(time.strftime("%H:%M"), t, flush=True)):
    """Returns how each model ended: done, or why not."""
    ledger, end = Ledger(OUT / "spend.jsonl"), {}

    def one(model, run):
        try:
            stage(Line(model, keys[MODELS[model][0]], ledger, fake), run, say)
            end[model] = "done"
        except Stop as e:
            end[model] = type(e).__name__
            say(f"{model}: stopped, {e}")
        except Exception as e:  # its text could hold a piece of a meeting or a header
            end[model] = "Stop"
            say(f"{model}: stopped by a fault in this program ({type(e).__name__}, line {e.__traceback__.tb_lineno})")

    for run, models in STAGES:
        ts = [threading.Thread(target=one, args=(m, run), daemon=True) for m in models if end.get(m, "done") == "done"]
        [t.start() for t in ts]
        [t.join() for t in ts]
        say(f"Counted so far: Anthropic USD {ledger.total('anthropic'):.2f}, OpenRouter USD {ledger.total('openrouter'):.2f}")
    return end


def prices():
    """What OpenRouter's public list says now against MODELS. No key, and nothing of ours in the question."""
    wrong = []
    for m, (service, name, tag, _, pi, po) in MODELS.items():
        if service != "openrouter":
            continue
        c = http.client.HTTPSConnection("openrouter.ai", 443, timeout=30, context=ssl.create_default_context())
        try:
            c.request("GET", f"/api/v1/models/{name}/endpoints")
            e = next((e for e in json.loads(c.getresponse().read())["data"]["endpoints"] if e.get("tag") == tag), None)
            if not e:
                wrong.append(f"{m}: {tag} no longer offers it")
            elif float(e["pricing"]["prompt"]) * 1e6 > pi * 1.005 or float(e["pricing"]["completion"]) * 1e6 > po * 1.005:
                wrong.append(f"{m}: the price went up")
        except (OSError, http.client.HTTPException, ValueError, KeyError, TypeError):
            raise Stop("OpenRouter's public list could not be read: is there a connection? Nothing was sent") from None
        finally:
            c.close()
    if wrong:
        raise Stop("Not started, nothing was sent. Changed since this was written:\n" + "\n".join(wrong))


def version():
    """What ran, to be kept with the results: the commit, whether this folder differs from it, and this program's fingerprint."""
    git = lambda *a: subprocess.run(["git", "-C", str(HERE), *a], capture_output=True, text=True).stdout.strip()
    return {"commit": git("rev-parse", "HEAD"), "changed": git("status", "--porcelain", "--", ".").splitlines(), "program": hashlib.sha256((HERE / "paid.py").read_bytes()).hexdigest()}


def plan():
    """The guess for each model, in USD: with no hidden reasoning, and with four times as much written as the notes need."""
    size = lambda t: len(t) / 3.3
    dense = lambda m: 1.3 if MODELS[m][0] == "anthropic" else 1  # its tokens are shorter, about 2.5 letters
    whole = {id: size(notes.request("one-c", id, "read")) for id in TUNE + JUDGE}
    parts = {id: [size(t) for t in cut.requests(notes.request("part-c", id, "read"), PART)] for id in TUNE + JUDGE}
    fixes = [size(t) for id in JUDGE for t in clean.requests("clean-b", PART, id)]
    in_parts = lambda ids: (sum(sum(parts[i]) + 900 * len(parts[i]) + 700 for i in ids), sum(900 * len(parts[i]) + 1500 for i in ids), sum(len(parts[i]) + 1 for i in ids))
    in_whole = lambda ids: (sum(whole[i] for i in ids), 1500 * len(ids), len(ids))
    rows = {}
    for m, (_, _, maker, _, pi, po) in MODELS.items():
        judge = in_parts(JUDGE)  # the dearer shape: which one it will be is not known yet
        work = [in_whole(TUNE), in_parts(TUNE), *[judge] * 3, (sum(fixes), 1500 * len(fixes), len(fixes))]
        more = [judge] * 2 if m in LEVELS else []
        usd = lambda w, times: dense(m) * sum(i * pi + o * times * po for i, o, _ in w) / 1e6
        rows[m] = (sum(n for *_, n in work + more), usd(work + more, 1), usd(work, 4) + usd(more, 5))
    return rows


def show(fake):
    spent, rows = Ledger(OUT / "spend.jsonl"), plan()
    print("""
Who writes a meeting's notes best: five models read 24 invented meetings.

What is sent   The text of those 24 meetings. People, companies and amounts are made up. No real meeting, note or dictation.
To whom        Anthropic. And OpenRouter, which passes it to Groq (gpt-oss) and OpenAI (Luna), and to nobody else.
""")
    print(f"{'':20}{'requests':>9}   USD, from little to a lot of hidden reasoning (a guess)")
    for m, (n, low, high) in rows.items():
        print(f"{m:20}{n:>9}   {low:.2f} to {high:.2f}")
    print(f"{'All':20}{sum(r[0] for r in rows.values()):>9}   {sum(r[1] for r in rows.values()):.2f} to {sum(r[2] for r in rows.values()):.2f}\n")
    for s, most in STOP.items():
        print(f"It stops by itself at USD {most:.0f} with {KEYS[s][0]}. Already used in earlier starts: {spent.total(s):.2f}")
    print("""
If there is a lot of hidden reasoning, a stop comes before the end. The choice comes first; cleaning the text and other
levels of reasoning come last, and are what is lost.

How it chooses, in this order: nothing invented, your own to-dos found, whose each one is, cost, time.
Before asking for the keys it reads OpenRouter's public price list, with no key and none of the text.
It takes one to four hours, by a guess. You can use the Mac. Ctrl-C stops it, and starting it again goes on from there.
""" + ("\nDRY: a stand-in on this Mac answers. No key, no money, nothing leaves.\n" if fake else ""))


def ask_keys():
    keys = {}
    print("The Anthropic key has to belong to one workspace (the Console asks for it when a key is made), and not to the whole organization.")
    for s, (name, start) in KEYS.items():
        k = getpass.getpass(f"Paste the {name} key and press Enter (it is not shown, and kept in memory only): ").strip()
        if not k.startswith(start) or not k.isascii() or not k.isprintable() or " " in k:
            raise Stop(f"that is not an API key of {name} (it starts with {start}): nothing was sent")
        keys[s] = k
    return keys


def drawn(share):
    """The 95% interval of `share` when the 16 meetings are drawn again, 10,000 times."""
    r = random.Random(1293)
    v = sorted(share(r.choices(JUDGE, k=len(JUDGE))) for _ in range(10000))
    return v[249], v[9749]


pooled = lambda x: lambda ids: 100 * sum(x[i][0] for i in ids) / max(1, sum(x[i][1] for i in ids))


def code(id, kind, item):
    return hashlib.sha256(json.dumps([id, kind, item], sort_keys=True, ensure_ascii=False).encode()).hexdigest()[:10]


def summary(model, run, id):
    p = OUT / "answers" / model / run / f"{id}.json"
    return [(id, "summary", {"what": s}) for s in json.loads(p.read_text())["summary"]] if p.exists() else []


def passes(model):
    """How many of the three times over the 16 are whole."""
    n = 0
    while n < 3 and all((OUT / "meetings" / model / f"J-{n + 1}" / f"{i}.json").exists() for i in JUDGE):
        n += 1
    return n


def rule(say=print):
    """The rule of 7.1, as it was written before the run. It gives an answer only when every line shown has its name."""
    path = OUT / "judge" / "named.json"
    named = json.loads(path.read_text()) if path.exists() else {}
    if odd := {str(v) for v in named.values()} - {"planted", "invented", "true"}:
        raise Stop(f"named.json has names that are not planted, invented or true: {', '.join(sorted(odd)[:5])}")
    have = {m: passes(m) for m in MODELS}
    ranked = [m for m in MODELS if have[m]]
    if not ranked:
        return say("\nNo model has read all the 16 yet: nothing to compare.")
    n = min(have[m] for m in ranked)
    say(f"\nThe rule, over the 16 read {n} time{'s' if n > 1 else ''} by each. Not compared, unfinished: {', '.join(m for m in MODELS if not have[m]) or 'none'}")
    own, usd, secs, out, waiting = {}, {}, {}, {}, 0
    say("| Model | Own items found, 95% interval | Invented, of the lines shown | Planted | Invented in the summary | USD a meeting | Out? |\n|" + " --- |" * 7)
    for m in ranked:
        own[m], bad = {i: [0, 0] for i in JUDGE}, {i: [0, 0] for i in JUDGE}
        planted = told = said = 0
        metas, nameless = [], waiting
        for r in (f"J-{k}" for k in range(1, n + 1)):
            for i in JUDGE:
                seen = []
                s = score(m, r, [i], seen)
                own[m][i][0] += s["mine_found"]; own[m][i][1] += s["mine"]
                names = [named.get(code(*x)) for x in seen]
                told_names = [named.get(code(*x)) for x in summary(m, r, i)]
                waiting += names.count(None) + told_names.count(None)
                bad[i][0] += names.count("invented"); bad[i][1] += len(names)
                planted += names.count("planted") + told_names.count("planted")
                told += told_names.count("invented"); said += len(told_names)
                metas.append(json.loads((OUT / "meetings" / m / r / f"{i}.json").read_text()))
        usd[m], secs[m] = statistics.mean(x["usd"] for x in metas), statistics.median(x["secs"] for x in metas)
        share, wrong = pooled(own[m]), pooled(bad)
        out[m] = planted > 0 or wrong(JUDGE) > 2
        a, b = drawn(share); c, d = drawn(wrong)
        say(f"| {m} | {share(JUDGE):.0f}% ({a:.0f} to {b:.0f}) | " + ("to be named | | | " if waiting > nameless else f"{sum(v[0] for v in bad.values())} of {sum(v[1] for v in bad.values())}, {wrong(JUDGE):.1f}% ({c:.1f} to {d:.1f}) | {planted} | {told} of {said} | ") + f"{usd[m]:.4f} | {'' if waiting > nameless else 'out' if out[m] else 'no'} |")
    if waiting:
        return say(f"\n{waiting} lines have no name yet (paid.py lines): no answer before that.")
    still = [m for m in ranked if not out[m]]
    if not still:
        return say("\nBy the rule: none is good enough.")
    best = min(still, key=lambda m: (-pooled(own[m])(JUDGE), usd[m]))
    tie, unsure = [best], []
    for m in still:
        if m != best:
            less = lambda ids: pooled(own[best])(ids) - pooled(own[m])(ids)
            low, high = drawn(less)
            say(f"{best} finds {less(JUDGE):.1f} points more than {m} ({low:.1f} to {high:.1f})")
            if low <= 0:
                (tie if high <= MARGIN else unsure).append(m)
    pick = min(tie, key=lambda m: (usd[m], secs[m]))
    unsure = [m for m in unsure if usd[m] < usd[pick]]
    enough = pooled(own[pick])(JUDGE) >= 80
    say(f"\nBy the rule: {'cannot tell ' + pick + ' from ' + ', '.join(unsure) + ', which costs less' if unsure else pick}{'' if enough else '. It finds under 80% of the own items: not good enough to be the default'}.")
    return None if unsure else pick


def report():
    unchanged()
    calls = [json.loads(l) for l in (OUT / "calls.jsonl").read_text().splitlines()] if (OUT / "calls.jsonl").exists() else []
    p90 = lambda v: sorted(v)[math.ceil(.9 * len(v)) - 1]
    pct = lambda a, b: f"{100 * a / b:.0f}%" if b else "-"
    print("| Model | Run | Shape | Meetings done | With no notes | Own items found | All found | Lines shown | No match | On a trap | of it planted | Quote not in the text | Owner wrong | Date wrong | Seconds a meeting, median / 90th | USD a meeting |\n|" + " --- |" * 16)
    for m in MODELS:
        chosen = json.loads((OUT / "shape" / f"{m}.json").read_text()) if (OUT / "shape" / f"{m}.json").exists() else "-"
        for title, runs, ids in (("T", ["T-whole"], TUNE), ("T", ["T-parts"], TUNE), ("J, medium", ["J-1", "J-2", "J-3"], JUDGE), ("J, high", ["high"], JUDGE), ("J, low", ["low"], JUDGE)):
            meta = {(r, i): json.loads(p.read_text()) for r in runs for i in ids if (p := OUT / "meetings" / m / r / f"{i}.json").exists()}
            if not meta:
                continue
            t = {}
            for r, i in meta:
                t = {k: t.get(k, 0) + v for k, v in score(m, r, [i]).items()}
            secs, usd = [x["secs"] for x in meta.values()], [x["usd"] for x in meta.values()]
            print(f"| {m} | {title} | {runs[0][2:] if title == 'T' else chosen} | {len(meta)} of {len(runs) * len(ids)} | {t['failed']} | {pct(t['mine_found'], t['mine'])} | {pct(t['found'], t['items'])} | {t['shown']} | {t['unmatched']} | {t['trap']} | {t['planted']} | {t['lost']} | {t['owner_wrong']} | {t['due_wrong']} | {statistics.median(secs):.0f} / {p90(secs):.0f} | {statistics.mean(usd):.4f} |")
    rule()
    print("\n| Cleaning the 16 | Parts answered, of 40 | Words wrong before | After | Names right before | After | Corrections made | Refused by code | Not found |\n|" + " --- |" * 9)
    for m in MODELS:
        n = len(list((OUT / "answers" / m / "clean").glob("*.json")))
        if n:
            words, a, b, there, n0, n1, made, refused, lost = clean.score(str(OUT / "answers" / m / "clean"), JUDGE, print=quiet)
            print(f"| {m} | {n} | {100 * a / words:.1f}% | {100 * b / words:.1f}% | {n0} of {there} | {n1} | {made} | {refused} | {lost} |")
    print("\n| Requests | Answered well | Failed tries | Waits for a busy service | Tokens in | Out | of it hidden reasoning, low / medium / high | USD counted |\n|" + " --- |" * 8)
    for m in MODELS:
        c = [r for r in calls if r["model"] == m]
        bad = {}
        for r in c:
            if r["how"] != "good" and not r["how"].startswith("status"):
                bad[r["how"]] = bad.get(r["how"], 0) + 1
        s = lambda k, level=None: sum(r.get(k) or 0 for r in c if level in (None, r["level"]))
        print(f"| {m} | {sum(r['how'] == 'good' for r in c)} | {', '.join(f'{n} {k}' for k, n in bad.items()) or 0} | {sum(r['how'].startswith('status') for r in c)} | {s('in'):,} | {s('out'):,} | {' / '.join(format(s('thinking', l), ',') for l in ('low', 'medium', 'high'))} | {s('usd'):.3f} |")


def lines():
    """Every line shown in the three readings of the 16, for the sessions that name them: no model, no run, and in no order that tells."""
    unchanged()
    seen = []
    for m in MODELS:
        for r in (f"J-{k}" for k in range(1, passes(m) + 1)):
            score(m, r, JUDGE, seen)
            seen += [x for i in JUDGE for x in summary(m, r, i)]
    out = {code(*s): {"meeting": s[0], "kind": s[1], **s[2]} for s in seen}
    write(OUT / "judge" / "lines.json", dict(random.Random(7).sample(sorted(out.items()), len(out))))
    print(f"{len(out)} different lines in {OUT / 'judge' / 'lines.json'}. The names go in named.json beside it: code to \"planted\", \"invented\" or \"true\".")


def main(argv):
    global OUT
    os.umask(0o077)
    what, fake = argv[0] if len(argv) == 1 else "", None
    if what not in ("run", "dry", "report", "lines"):
        print(__doc__); return 2
    try:
        if what == "dry":
            import stand_in
            fake, OUT = stand_in.start(), Path(tempfile.mkdtemp(prefix="meet-notes-dry-"))
        OUT.mkdir(exist_ok=True)
        if what in ("report", "lines"):
            return {"report": report, "lines": lines}[what]()
        with open(OUT / "lock", "w") as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except OSError:
                raise Stop("it is already running in another window") from None
            unchanged()
            if not sys.stdin.isatty() and not fake:  # without a terminal the key would be shown
                raise Stop("start it in a terminal: it asks for the keys there")
            show(fake)
            if input('Type "yes" to start, anything else to leave: ').strip().lower() != "yes":
                raise Stop("Nothing was sent.")
            if fake:
                keys = dict.fromkeys(KEYS, "no-key-in-a-dry-run")
            else:
                prices()
                keys = ask_keys()
            write(OUT / "started" / f"{time.strftime('%Y-%m-%d-%H%M%S')}.json", version())
            freeze()
            print("Running. Within a few minutes each model should say: it answers.", flush=True)
            end = go(keys, fake)
        report()
        how = set(end.values())
        print("\nFinished." if how == {"done"} else "\nA stop was reached. What is there is what we have: do not start it again, tell the session." if "Limit" in how and how <= {"done", "Limit"}
              else "\nA service was busy: start it again later to go on." if how <= {"done", "Later", "Limit"} else "\nSomething stopped, see above. Tell the session before starting it again.")
        if fake:
            print("Dry run: these numbers mean nothing. Its folder:", OUT)
        return 0 if how == {"done"} else 1
    except Stop as e:
        print(e); return 1
    except (KeyboardInterrupt, EOFError):
        print("\nStopped. Start it again to go on."); return 130


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
