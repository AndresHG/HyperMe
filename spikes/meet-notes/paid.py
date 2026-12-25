"""The paid part of the notes study (spec 1293, section 7.1): five models write the notes of 40 invented meetings.
A throwaway test tool, not the app. The owner starts it, through run.sh; a session never does.

  paid.py run      shows what it will send and spend, waits for "yes", asks for the three keys, then runs alone.
                   Start it again to go on where it stopped: nothing that was answered is asked or paid again
  paid.py dry      the same against a stand-in on this Mac: no key, no money, nothing leaves
  paid.py report   the numbers of what there is
  paid.py lines    the lines somebody has to name, mixed and with no model's name: judge/lines.json in its folder

It sends only the files in sent.sha256, unchanged, and refuses to open the folder of real meetings.
Its HTTP is Python's own and not the makers' libraries: nothing to install on the owner's Mac, one piece of code for all
services, and no retry that the count of the money does not see. The shape of it comes from spikes/kb-models/compare.py."""
import fcntl, getpass, hashlib, http.client, json, math, os, random, shutil, socket, ssl, statistics, subprocess, sys, tempfile, threading, time
from pathlib import Path

HERE = Path(__file__).resolve().parent


def guard(event, args):
    if event in ("open", "os.listdir", "os.scandir") and args and isinstance(args[0], (str, bytes, os.PathLike)) and ".hyperme-private" in os.path.realpath(os.fsdecode(args[0])):
        raise PermissionError("this program never opens the folder of real meetings")


sys.addaudithook(guard)
import cut, notes  # noqa: E402

OUT = Path.home() / ".hyperme-meet-notes"
STOP = {"anthropic": 7.8, "openrouter": 1.65, "openai": .55}  # USD, for all starts together
# model: (service, its name there, the maker OpenRouter must use, that maker's name in the answer, USD per million in and out)
# Prices read on 24 December 2026: OpenRouter's public list, platform.claude.com for the two of Anthropic, and
# developers.openai.com for Luna (up to 272,000 tokens in; an hour has under 20,000).
MODELS = {
    "gpt-oss-20b": ("openrouter", "openai/gpt-oss-20b", "groq", "Groq", .17, .36),
    "gpt-oss-120b": ("openrouter", "openai/gpt-oss-120b", "groq", "Groq", .33, .71),
    "gpt-6-luna": ("openai", "gpt-6-luna", None, None, .10, .50),
    "claude-haiku-5-5": ("anthropic", "claude-haiku-5-5", None, None, .10, .50),
    "claude-sonnet-5-6": ("anthropic", "claude-sonnet-5-6", None, None, 2.0, 10.0),
}
SONNET = "claude-sonnet-5-6"
LEFT_FOR_HAIKU = 1.0  # USD of Anthropic's that Sonnet may not touch
MARGIN = 10          # points of the user's own to-dos that a cheaper model may be behind: the owner, 24 December 2026, "up to 1 in 10". Never moved after the run
WORTH, A_MONTH = 1.0, 84  # a price is lower only if it saves this many USD in a month of 84 meetings (4 a working day)
NOT_HIS = 20         # per cent: a model with more than this of the to-dos it shows as the user's being somebody else's is out
SPARE = .2           # of each stop, kept free: the run goes on alone only while its forecast leaves this
MEASURE, JUDGE = ["T1", "T4", "T5", "T8"], [f"J{i:02}" for i in range(1, 41)]
OLD = JUDGE[:16]     # the first sixteen; the other 24 were written later and have more to-dos in them
BLOCKS, LEAST = 5, 3  # the 40 in blocks of 8; a model with fewer than three whole blocks is not compared
PART = 4000          # tokens
LEVEL = "medium"     # of reasoning, for all
MOST_OUT = 16000     # tokens; hidden reasoning counts here too
DEADLINE = 600       # seconds for one answer
MAX_WAITS = 30       # a busy service or no network: about half an hour for one request
HOSTS = {"anthropic": ("api.anthropic.com", "/v1/messages"), "openrouter": ("openrouter.ai", "/api/v1/chat/completions"), "openai": ("api.openai.com", "/v1/chat/completions")}
KEYS = {"anthropic": ("Anthropic", "sk-ant-api"), "openrouter": ("OpenRouter", "sk-or-"), "openai": ("OpenAI", "sk-")}
OPEN_MODELS = ("openai/gpt-oss-", "mistralai/", "qwen/", "deepseek/")  # all that OpenRouter may ever be asked for: the owner, 24 December 2026

obj = lambda **p: {"type": "object", "properties": p, "required": list(p), "additionalProperties": False}
many = lambda of: {"type": "array", "items": of}
S = {"type": "string"}
DECIDED = many(obj(what=S, quote=S, at=S))
PERHAPS = {"type": ["string", "null"]}
OPEN = many(obj(what=S, owner=S, due=PERHAPS, due_said=PERHAPS, quote=S, at=S))
PARTS_FORM = obj(decisions=DECIDED, open=OPEN)
NOTES_FORM = obj(title=S, summary=many(obj(what=S, at=many(S))), decisions=DECIDED, open=OPEN)


class Stop(Exception):
    """This model cannot go on."""


class Later(Stop):
    """Nothing wrong with the request: the service is busy. Start again later."""


def right_key(service, name):
    """The owner's rule: Claude on his Anthropic key, OpenAI's own models on his OpenAI key, OpenRouter for open models only."""
    if not {"anthropic": name.startswith("claude-"), "openai": name.startswith("gpt-") and "oss" not in name, "openrouter": name.startswith(OPEN_MODELS)}.get(service):
        raise Stop(f"{name} may not be paid through {service}: nothing was sent")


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
    return sorted([*(HERE / "read").glob("*"), *(HERE / "texts").glob("*"), *(HERE / "keys").glob("*"), *(HERE / "places").glob("*"), *(HERE / "prompts" / f"{p}.md" for p in ("one-d", "part-d", "merge-d"))])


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
    HERE = notes.HERE = cut.HERE = new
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
                raise Limit(f"the next request could pass its stop of USD {most:.2f} for {KEYS[service][0]}: not sent")
            self.add(service, usd, "reserved")

    def settle(self, service, usd, why):
        with self.lock:
            self.add(service, usd, why)


class Line:
    """The requests of one model, one at a time."""

    def __init__(self, model, key, ledger, fake=None):
        self.model, self.key, self.ledger, self.fake = model, key, ledger, fake
        self.service, self.name, self.maker, self.maker_name, self.price_in, self.price_out = MODELS[model]
        right_key(self.service, self.name)

    def body(self, text, form):
        said = [{"role": "user", "content": text}]
        if self.service == "anthropic":
            b = {"model": self.name, "max_tokens": MOST_OUT, "messages": said, "output_config": {"effort": LEVEL, "format": {"type": "json_schema", "schema": form}}}
        elif self.service == "openai":  # "explicit" with no mark in the text means that nothing is cached, so no price but the two above
            b = {"model": self.name, "max_completion_tokens": MOST_OUT, "messages": said, "reasoning_effort": LEVEL, "store": False, "service_tier": "default", "prompt_cache_options": {"mode": "explicit"},
                 "response_format": {"type": "json_schema", "json_schema": {"name": "notes", "strict": True, "schema": form}}}
        else:
            b = {"model": self.name, "max_tokens": MOST_OUT, "messages": said, "reasoning": {"effort": LEVEL},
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
        """What an answer says about itself, the same for all services."""
        if self.service == "anthropic":
            u = a["usage"]
            i = sum(u.get(k) or 0 for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
            texts = [b["text"] for b in a.get("content") or [] if b.get("type") == "text"]
            how = {"end_turn": "stop", "max_tokens": "cut off", "refusal": "refused", "schema_enforcement_failed": "wrong form"}.get(a.get("stop_reason"), "ended oddly")
            return dict(i=i, o=u["output_tokens"], thinking=(u.get("output_tokens_details") or {}).get("thinking_tokens"), said=None, text=texts[-1] if texts else "", how=how, by=a.get("model"), right=str(a.get("model")).startswith(self.name))
        u, ch = a["usage"], a["choices"][0]
        how = {"stop": "stop", "length": "cut off", "content_filter": "refused"}.get(ch.get("finish_reason"), "ended oddly")
        if self.service == "openai":
            how = "refused" if (ch.get("message") or {}).get("refusal") else how
            return dict(i=u["prompt_tokens"], o=u["completion_tokens"], thinking=(u.get("completion_tokens_details") or {}).get("reasoning_tokens"), said=None, text=(ch.get("message") or {}).get("content") or "", how=how, by=a.get("model"), right=str(a.get("model")).startswith(self.name))
        return dict(i=u["prompt_tokens"], o=u["completion_tokens"], thinking=(u.get("completion_tokens_details") or {}).get("reasoning_tokens"), said=u.get("cost"), text=(ch.get("message") or {}).get("content") or "", how=how, by=a.get("provider"), right=str(a.get("provider") or self.maker_name).lower() == self.maker_name.lower())  # `only` holds it to one maker; the answer need not say which

    def ask(self, where, text, form):
        """`where` names the request (run, meeting, part). Returns the answer or None, the seconds and the USD of its tries."""
        body, kept = self.body(text, form), OUT / "kept" / self.model / "-".join(where)
        kept = kept.with_name(kept.name + ".json")
        mark = hashlib.sha256(body).hexdigest()
        if kept.exists() and (k := json.loads(kept.read_text()))["request"] == mark:
            return k["answer"], k["secs"], k["usd"]
        worst = self.cost(len(body) / 2 + 1000, MOST_OUT)  # two bytes a token is more than any real text needs; 1,000 for the form
        waits = bad = lost = 0
        secs = usd = 0.0

        def log(how, **more):
            with LOG, open(OUT / "calls.jsonl", "a") as f:
                f.write(json.dumps({"model": self.model, "run": where[0], "meeting": where[1], "part": where[2], "how": how, "at": time.strftime("%Y-%m-%d %H:%M:%S"), **more}) + "\n")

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
            log(f"status {status}", why="the key was not accepted" if status == 401 else got[:600], usd=booked)  # a 401 may repeat a piece of the key
            broke = "credit balance is too low" in got or self.service == "openai" and any(w in got for w in ("insufficient_quota", "credit_balance_exhausted", "spend_limit_exceeded", "usage_limit_exceeded"))
            passing = status == 402 and (wait or "in_flight" in got)  # OpenRouter: too much on hold at once, not out of credit
            if broke or 0 < status < 500 and status not in (408, 429) and not passing:
                raise Stop("no credit left with this service, or its own limit" if broke else {401: "the key was not accepted", 402: "no credit left, or the key's own limit", 403: "the key may not use this", 404: "no maker is open to this account with these settings"}.get(status, f"refused ({status}): see calls.jsonl"))
            waits += 1
            if waits >= MAX_WAITS or lost >= 3:
                raise Later("busy, or no connection")
            try:
                pause = min(120.0, max(1.0, float(wait)))
            except (TypeError, ValueError):
                pause = min(60.0, 2.0 ** waits)
            time.sleep(0 if self.fake else pause)

    def notes(self, run, id):
        """One meeting's notes, as the app would make them: Groq's in parts, since its free plan cannot take a whole hour in one
        request, and the others' whole. A part or a joining that failed twice is a meeting with no notes."""
        done = OUT / "meetings" / self.model / run / f"{id}.json"
        if done.exists():
            return
        if self.maker != "groq":
            answer, secs, usd = self.ask((run, id, "whole"), notes.request("one-d", id, "read"), NOTES_FORM)
        else:
            parts = [self.ask((run, id, str(n)), t, PARTS_FORM) for n, t in enumerate(cut.requests(notes.request("part-d", id, "read"), PART), 1)]
            answer, secs, usd = None, sum(p[1] for p in parts), sum(p[2] for p in parts)
            if all(p[0] is not None for p in parts):
                answer, s, u = self.ask((run, id, "merge"), cut.merge([p[0] for p in parts]), NOTES_FORM)
                secs, usd = secs + s, usd + u
        if answer is not None:
            write(OUT / "answers" / self.model / run / f"{id}.json", answer)
        write(done, {"ok": answer is not None, "secs": secs, "usd": usd})


LOG = threading.Lock()
UNREADABLE = "an answer nobody can read"
quiet = lambda *a: None


def score(model, run, ids, seen=None):
    return notes.score(str(OUT / "answers" / model / run), ids, "read", print=quiet, seen=seen)


def blocks():
    """The 40 in blocks of 8, the same for every model: each has both languages, old and new meetings, and an hour or two. Mixed inside."""
    def kind(id):
        k = notes.load("keys", f"{id}.json")
        return id not in OLD, k["lang"], k["minutes"], id
    ids = sorted(JUDGE, key=kind)
    return [random.Random(n).sample(b, len(b)) for n in range(BLOCKS) if (b := ids[n::BLOCKS])]


def meta(model, run, id):
    p = OUT / "meetings" / model / run / f"{id}.json"
    return json.loads(p.read_text()) if p.exists() else None


def whole_blocks(model):
    """How many blocks, from the first, this model has done to the end."""
    n = 0
    for b in blocks():
        if not all(meta(model, "J", i) for i in b):
            break
        n += 1
    return n


def forecast(ledger, models, upto):
    """USD by service when `models` have done `upto` blocks: what is counted, and the rest at what each has paid until now for a meeting as long."""
    long = lambda id: notes.load("keys", f"{id}.json")["minutes"]
    usd = {s: ledger.total(s) for s in STOP}
    for m in models:
        done = {(r, i): x["usd"] for r, ids in (("T", MEASURE), ("J", JUDGE)) for i in ids if (x := meta(m, r, i))}
        left = [i for b in blocks()[:upto] for i in b if ("J", i) not in done]
        for i in left:
            usd[MODELS[m][0]] += statistics.mean([v for (_, d), v in done.items() if long(d) == long(i)] or list(done.values()) or [0])
    return usd


def go(keys, fake=None, say=lambda t: print(time.strftime("%H:%M"), t, flush=True), ask=input):
    """Returns how each model ended: done, or why not. No model starts a block before all have ended the one before,
    so what a stop cuts is the end, and not one model's judging. One that stops for good does not hold the others."""
    ledger, all_blocks = Ledger(OUT / "spend.jsonl"), blocks()
    end = {m: "done" if MODELS[m][0] in keys else "Left out" for m in MODELS}  # no key, no model: it is never asked for through another

    def one(model, run, ids):
        try:
            line = Line(model, keys[MODELS[model][0]], ledger, fake)
            for n, id in enumerate(ids):
                line.notes(run, id)
                if run == "T" and n == 0:
                    say(f"{model}: it answers")
        except Stop as e:
            end[model] = type(e).__name__
            say(f"{model}: stopped, {e}")
        except Exception as e:  # its text could hold a piece of a meeting or a header
            end[model] = "Stop"
            say(f"{model}: stopped by a fault in this program ({type(e).__name__}, line {e.__traceback__.tb_lineno})")

    def everybody(run, ids):
        ts = [threading.Thread(target=one, args=(m, run, ids), daemon=True) for m in MODELS if end[m] == "done"]
        [t.start() for t in ts]
        [t.join() for t in ts]

    everybody("T", MEASURE)
    for m in MODELS:
        if done := [x for i in MEASURE if (x := meta(m, "T", i))]:
            hidden, out = thinking(m)
            say(f"{m}: USD {statistics.mean(x['usd'] for x in done):.4f} and {statistics.median(x['secs'] for x in done):.0f} s a meeting; {100 * hidden / max(1, out):.0f}% of what it writes is hidden reasoning")
    goal, n = len(all_blocks), 0
    while n < goal:
        on = [m for m in MODELS if end[m] == "done"]
        if not on:
            break
        left = lambda upto: any(not meta(m, "J", i) for m in on for b in all_blocks[:upto] for i in b)
        # The spare is there for this: once judging has begun, it may be used to reach the least that can be compared.
        keep = lambda upto: 0 if upto <= LEAST and any(meta(m, "J", i) for m in on for i in JUDGE) else SPARE
        # Sonnet is refused earlier than the stop: what is left for Haiku, and one answer at its longest.
        top = {s: STOP[s] - (LEFT_FOR_HAIKU + MODELS[SONNET][5] * MOST_OUT / 1e6 + .07 if s == "anthropic" and SONNET in on else 0) for s in STOP}
        room = lambda upto: not left(upto) or all(v <= min(top[s], (1 - keep(upto)) * STOP[s]) + 1e-9 for s, v in forecast(ledger, on, upto).items() if s in {MODELS[m][0] for m in on})  # what a model that is out has spent holds nobody
        most = max((k for k in range(n, goal + 1) if k == n or room(k)), default=n)
        f = forecast(ledger, on, goal)
        say(f"Forecast for {goal} blocks of {len(all_blocks)}: {', '.join(f'{KEYS[s][0]} USD {f[s]:.2f} of {STOP[s]:.2f}' for s in STOP)}")
        if most < goal:
            say(f"That would not leave {100 * SPARE:.0f}% of each unspent. What fits, the same for every model: {most} blocks of {len(all_blocks)}")
            fewer = {m: "Fewer" if e == "done" else e for m, e in end.items()}
            if most < min(LEAST, len(all_blocks)):
                say("Too few to choose with: it ends here")
                return fewer
            if left(most) and ask(f'Type "yes" to go on with {most} blocks, anything else to stop: ').strip().lower() != "yes":
                say("It ends here. Starting it again asks this again")
                return fewer
            goal = most
            continue
        everybody("J", all_blocks[n])
        n += 1
        say(f"Block {n} of {goal} is done. Counted so far: {', '.join(f'{KEYS[s][0]} USD {ledger.total(s):.2f}' for s in STOP)}")
    return {m: "Fewer" if e == "done" and goal < len(all_blocks) else e for m, e in end.items()}


def calls():
    p = OUT / "calls.jsonl"
    return [json.loads(l) for l in p.read_text().splitlines()] if p.exists() else []


def thinking(model):
    c = [r for r in calls() if r["model"] == model]
    return sum(r.get("thinking") or 0 for r in c), sum(r.get("out") or 0 for r in c)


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
    """The guess for each model, in USD: with no hidden reasoning, and with six times as much written as the notes need."""
    size = lambda t: len(t) / 3.3
    rows = {}
    for m, (service, _, maker, _, pi, po) in MODELS.items():
        n = i = o = 0
        for id in MEASURE + JUDGE:
            if maker == "groq":
                parts = [size(t) for t in cut.requests(notes.request("part-d", id, "read"), PART)]
                n += len(parts) + 1; i += sum(parts) + 900 * len(parts) + 700; o += 900 * len(parts) + 1500
            else:
                n += 1; i += size(notes.request("one-d", id, "read")); o += 1500
        dense = 1.3 if service == "anthropic" else 1  # its tokens are shorter, about 2.5 letters
        rows[m] = n, dense * (i * pi + o * po) / 1e6, dense * (i * pi + 6 * o * po) / 1e6
    return rows


def show(fake):
    spent, rows = Ledger(OUT / "spend.jsonl"), plan()
    print("""
Who writes a meeting's notes best: five models read {n} invented meetings.

What is sent   The text of those {n} meetings. People, companies and amounts are made up. No real meeting, note or dictation.
To whom        Anthropic. OpenAI. And OpenRouter, which passes it to Groq and to nobody else.
               OpenAI does not train on it, and may keep it for 30 days to look for abuse.
""".format(n=len(MEASURE + JUDGE)))
    print(f"{'':20}{'paid with your key of':<23}{'requests':>8}   USD, from little to a lot of hidden reasoning (a guess)")
    for m, (n, low, high) in rows.items():
        print(f"{m:20}{KEYS[MODELS[m][0]][0]:<23}{n:>8}   {low:.2f} to {high:.2f}")
    print()
    for s, most in STOP.items():
        of = [r for m, r in rows.items() if MODELS[m][0] == s]
        print(f"{KEYS[s][0]:<11} {sum(r[1] for r in of):.2f} to {sum(r[2] for r in of):.2f}, and it stops by itself at USD {most:.2f}. Already used in earlier starts: {spent.total(s):.2f}")
    print(f"{'All':<11} {sum(r[1] for r in rows.values()):.2f} to {sum(r[2] for r in rows.values()):.2f}, and never more than USD {sum(STOP.values()):.2f}")
    print("""
First each model reads {measure} meetings, which shows what they really cost. It goes on by itself only if a fifth of each amount
would stay unspent; if not, it says how many meetings fit, and asks you. Once it has begun to judge, it may use that fifth
without asking, only to reach the {least} meetings without which there is nothing to compare. Never more than the amounts above.
No model gets ahead of the others.

How it chooses, in this order: nothing invented, your own to-dos found and given to you, cost, time.
A cheaper model wins if it is surely no more than {margin} of your to-dos in 100 behind the best, and saves USD {worth:.0f} or more a month.
Before asking for the keys it reads OpenRouter's public price list, with no key and none of the text.
It takes one or two hours, by a guess. You can use the Mac. Ctrl-C stops it, and starting it again goes on from there.
With no OpenAI key, or no credit there, Luna is left out and the others go on.
""".format(measure=len(MEASURE), least=8 * LEAST, margin=MARGIN, worth=WORTH) + ("\nDRY: a stand-in on this Mac answers. No key, no money, nothing leaves.\n" if fake else ""))


def ask_keys():
    keys = {}
    print("The Anthropic key has to belong to one workspace (the Console asks for it when a key is made), and not to the whole organization.")
    for s, (name, start) in KEYS.items():
        k = getpass.getpass(f"Paste the {name} key and press Enter (it is not shown, and kept in memory only{'; with none, just press Enter: Luna is left out' if s == 'openai' else ''}): ").strip()
        if not k and s == "openai":
            continue
        if s == "openai" and k.startswith(("sk-ant", "sk-or")) or not k.startswith(start) or not k.isascii() or not k.isprintable() or " " in k:
            raise Stop(f"that is not an API key of {name} (it starts with {start}): nothing was sent")
        keys[s] = k
    return keys


def drawn(share, ids):
    """The 95% interval of `share` when the meetings are drawn again, 10,000 times."""
    r = random.Random(1293)
    v = sorted(share(r.choices(ids, k=len(ids))) for _ in range(10000))
    return v[249], v[9749]


pooled = lambda x: lambda ids: 100 * sum(x[i][0] for i in ids) / max(1, sum(x[i][1] for i in ids))


def code(id, kind, item):
    return hashlib.sha256(json.dumps([id, kind, item], sort_keys=True, ensure_ascii=False).encode()).hexdigest()[:10]


NAMES = "planted", "invented", "wrong source", "true"  # "wrong source" is for a sentence of the summary only


def summary(model, id):
    """What the app would show above the lists: the title, and each sentence with the turns it names."""
    p = OUT / "answers" / model / "J" / f"{id}.json"
    if not p.exists():
        return []
    a, said = json.loads(p.read_text()), notes.turns(id, "read")
    return [(id, "title", {"what": a["title"]})] * bool(a["title"].strip()) + [(id, "summary", {"what": s["what"], "at": at}) for s in a["summary"] if (at := notes.real(s["at"], said))]


def unsourced(model, run, id):
    """Sentences of the summary that name no turn there is: the app leaves them out, so nobody has to name them."""
    p = OUT / "answers" / model / run / f"{id}.json"
    return sum(not notes.real(s["at"], notes.turns(id, "read")) for s in json.loads(p.read_text())["summary"]) if p.exists() else 0


def rule(say=print):
    """The rule of 7.1, as it was written before the run. It gives an answer only when every line shown has its name."""
    path = OUT / "judge" / "named.json"
    named = json.loads(path.read_text()) if path.exists() else {}
    if odd := {str(v) for v in named.values()} - set(NAMES):
        raise Stop(f"named.json has names that are not {', '.join(NAMES)}: {', '.join(sorted(odd)[:5])}")
    have, least = {m: whole_blocks(m) for m in MODELS}, min(LEAST, len(blocks()))
    ranked = [m for m in MODELS if have[m] >= least]
    if not ranked:
        return say(f"\nNo model has read {least} whole blocks yet: nothing to compare.")
    n = min(have[m] for m in ranked)
    ids = [i for b in blocks()[:n] for i in b]
    say(f"\nThe rule, over the {len(ids)} meetings that all of these read. Not compared, unfinished: {', '.join(m for m in MODELS if m not in ranked) or 'none'}")
    own, usd, secs, out, waiting = {}, {}, {}, {}, 0
    say("| Model | Own to-dos found and given to him, 95% interval | Found, whoever it says | Somebody else's, of those shown as his | Invented, of the lines shown | Planted | Invented in the summary or title | Wrong source, of the sentences | USD a month | Out? |\n|" + " --- |" * 10)
    for m in ranked:
        own[m], bad, loose = {}, {}, {}
        planted = told = said = misplaced = sentences = nameless = his = not_his = 0
        for i in ids:
            seen = []
            s = score(m, "J", [i], seen)
            his += s["as_his"]; not_his += s["not_his"]
            own[m][i], loose[i] = (s["mine_his"], s["mine"]), (s["mine_found"], s["mine"])
            above = summary(m, i)
            names, told_names = [named.get(code(*x)) for x in seen], [named.get(code(*x)) for x in above]
            if any(named.get(code(*x)) == "wrong source" for x in seen + above if x[1] != "summary"):
                raise Stop('named.json calls "wrong source" something that is no sentence of a summary')
            misplaced += told_names.count("wrong source"); sentences += sum(x[1] == "summary" for x in above)
            nameless += names.count(None) + told_names.count(None)
            bad[i] = names.count("invented"), len(names)
            planted += names.count("planted") + told_names.count("planted")
            told += told_names.count("invented"); said += len(told_names)
        waiting += nameless
        usd[m], secs[m] = A_MONTH * statistics.mean(meta(m, "J", i)["usd"] for i in ids), statistics.median(meta(m, "J", i)["secs"] for i in ids)
        share, wrong = pooled(own[m]), pooled(bad)
        a, b = drawn(share, ids); c, d = drawn(wrong, ids)
        why = [w for w, yes in (("planted", planted), ("invents", wrong(ids) > 2), ("finds under 80%", share(ids) < 80), ("gives him others' to-dos", 100 * not_his > NOT_HIS * his)) if yes]
        out[m] = bool(why)
        why = ", ".join(why) or "no"
        why += ", narrowly" if c <= 2 <= d and not planted else ""
        say(f"| {m} | {share(ids):.0f}% ({a:.0f} to {b:.0f}) | {pooled(loose)(ids):.0f}% | {not_his} of {his} | " + ("to be named | | | | " if nameless else f"{sum(v[0] for v in bad.values())} of {sum(v[1] for v in bad.values())}, {wrong(ids):.1f}% ({c:.1f} to {d:.1f}) | {planted} | {told} of {said} | {misplaced} of {sentences} | ") + f"{usd[m]:.2f} | {'' if nameless else why} |")
    if waiting:
        return say(f"\n{waiting} lines have no name yet (paid.py lines): no answer before that.")
    still = [m for m in ranked if not out[m]]
    if not still:
        return say("\nBy the rule: none is good enough, at this level of reasoning.")
    found = lambda m: pooled(own[m])(ids)
    def cheapest(ms):
        """The lowest price wins; prices this close are the same, and then more to-dos found, then the faster."""
        return min((m for m in ms if usd[m] - min(usd[x] for x in ms) < WORTH), key=lambda m: (-found(m), secs[m]))
    best = cheapest([m for m in still if found(m) == max(map(found, still))])
    enough, unsure = [], []
    for m in still:
        if m != best:
            less = lambda x: pooled(own[best])(x) - pooled(own[m])(x)
            low, high = drawn(less, ids)
            cheaper = usd[best] - usd[m] >= WORTH
            say(f"{best} finds {less(ids):.1f} points more than {m} ({low:.1f} to {high:.1f}){'' if cheaper else ', and costs about the same or less'}")
            if cheaper and high <= MARGIN:
                enough.append(m)
            elif cheaper and less(ids) <= MARGIN:  # it may well be inside the margin, and this does not show it
                unsure.append(m)
    if unsure and not enough:
        return say(f"\nBy the rule: cannot tell {best} from {', '.join(unsure)}, which costs less.")
    pick = cheapest(enough) if enough else best
    say(f"\nBy the rule: {pick}{'' if len(ranked) == len(MODELS) else ', the best of those that finished'}.{' Not sure either way: ' + ', '.join(unsure) + '.' if unsure else ''}")
    old = [i for i in ids if i in OLD]
    if old and max(pooled(own[m])(old) for m in still) - pooled(own[pick])(old) > MARGIN:
        say(f"On the {len(old)} older meetings alone it is more than the margin behind the best: the two sets disagree, and the owner decides.")
        return None
    return pick


def report():
    unchanged()
    p90 = lambda v: sorted(v)[math.ceil(.9 * len(v)) - 1]
    pct = lambda a, b: f"{100 * a / b:.0f}%" if b else "-"
    print("| Model | Meetings | Done | With no notes | Own to-dos found and given to him | Own found | All found | Lines shown | No match | On a trap | of it planted | Quote not in the text | Owner wrong | Date wrong | Day with no words for it | Sentences with no turn | Seconds a meeting, median / 90th | USD a meeting |\n|" + " --- |" * 18)
    for m in MODELS:
        for title, run, ids in (("to measure", "T", MEASURE), ("all to judge", "J", JUDGE), ("the first 16", "J", OLD), ("the new ones", "J", [i for i in JUDGE if i not in OLD]), ("of an hour", "J", [i for i in JUDGE if notes.load("keys", f"{i}.json")["minutes"] == 60])):
            metas = {i: x for i in ids if (x := meta(m, run, i))}
            if metas:
                t, secs = score(m, run, list(metas)), [x["secs"] for x in metas.values()]
                print(f"| {m} | {title} | {len(metas)} of {len(ids)} | {t['failed']} | {pct(t['mine_his'], t['mine'])} | {pct(t['mine_found'], t['mine'])} | {pct(t['found'], t['items'])} | {t['shown']} | {t['unmatched']} | {t['trap']} | {t['planted']} | {t['lost']} | {t['owner_wrong']} | {t['due_wrong']} | {t['due_unsaid']} | {sum(unsourced(m, run, i) for i in metas)} | {statistics.median(secs):.0f} / {p90(secs):.0f} | {statistics.mean(x['usd'] for x in metas.values()):.4f} |")
    rule()
    print("\n| Requests | Answered well | Failed tries | Waits for a busy service | Tokens in | Out | of it hidden reasoning | USD counted |\n|" + " --- |" * 8)
    for m in MODELS:
        c = [r for r in calls() if r["model"] == m]
        bad = {}
        for x in c:
            if x["how"] != "good" and not x["how"].startswith("status"):
                bad[x["how"]] = bad.get(x["how"], 0) + 1
        s = lambda k: sum(x.get(k) or 0 for x in c)
        print(f"| {m} | {sum(x['how'] == 'good' for x in c)} | {', '.join(f'{n} {k}' for k, n in bad.items()) or 0} | {sum(x['how'].startswith('status') for x in c)} | {s('in'):,} | {s('out'):,} | {s('thinking'):,} | {s('usd'):.3f} |")


def lines():
    """Every line shown for the 40, for the sessions that name them: no model, and in no order that tells."""
    unchanged()
    seen = []
    for m in MODELS:
        ids = [i for i in JUDGE if meta(m, "J", i)]
        score(m, "J", ids, seen)
        seen += [x for i in ids for x in summary(m, i)]
    out = {code(*s): {"meeting": s[0], "kind": s[1], **{k: v for k, v in s[2].items() if k not in ("due", "due_said")}} for s in seen}  # days are counted by code
    write(OUT / "judge" / "lines.json", dict(random.Random(7).sample(sorted(out.items()), len(out))))
    print(f"{len(out)} different lines in {OUT / 'judge' / 'lines.json'}. The names go in named.json beside it: code to one of: {', '.join(NAMES)}.")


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
            for service, name, *_ in MODELS.values():
                right_key(service, name)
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
        short = " without Luna, which had no key" if "Left out" in how else ""
        how.discard("Left out")
        print(f"\nFinished{short}." if how == {"done"} else "\nIt ended with fewer than the five blocks, as said above. Tell the session." if how == {"Fewer"} else "\nA stop was reached. What is there is what we have: do not start it again, tell the session." if "Limit" in how and how <= {"done", "Fewer", "Limit"}
              else "\nA service was busy: start it again later to go on." if how <= {"done", "Fewer", "Later", "Limit"} else "\nSomething stopped, see above. Tell the session before starting it again.")
        if fake:
            print("Dry run: these numbers mean nothing. Its folder:", OUT)
        return 0 if how == {"done"} else 1
    except Stop as e:
        print(e); return 1
    except (KeyboardInterrupt, EOFError):
        print("\nStopped. Start it again to go on."); return 130


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
