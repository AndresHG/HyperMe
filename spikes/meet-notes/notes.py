"""The free part of the notes study (spec 1293, section 7), by Claude sessions and by code.

  notes.py ask PROMPT ID [FROM]     writes asks/<PROMPT>-<ID>.md: the request a session reads (FROM: a folder of texts)
  notes.py score FROM RUN ID...     scores answers/<RUN>/<ID>.json against the key, by where things were said

A model's item counts as the key's when its quote is in the transcript and stands where that item was said
(places/<ID>.json: for each item and trap, the turns that say it), and it is of the same kind. What matches
nothing is listed for a person to read: it is invented, or the text says something its key does not have."""
import difflib, json, pathlib, re, sys, unicodedata

HERE = pathlib.Path(__file__).parent
load = lambda *p: json.loads(HERE.joinpath(*p).read_text())
DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"]


def turns(id, where="texts"):
    return [re.match(r"\[(\d+:\d\d)\] (Me|Them): (.+)", l).groups() for l in (HERE / where / f"{id}.txt").read_text().splitlines() if l.strip()]


def plain(s):
    s = unicodedata.normalize("NFD", s.lower())
    return " ".join(re.sub(r"[^\w ]+", " ", "".join(c for c in s if not unicodedata.combining(c))).split())


def request(prompt, id, where="texts"):
    import datetime
    k = load("keys", f"{id}.json")
    day = datetime.date.fromisoformat(k["date"])
    body = "\n".join(f"[{t}] {who}: {w}" for t, who, w in turns(id, where))
    return f"{(HERE / 'prompts' / f'{prompt}.md').read_text()}\nThe meeting was on {DAYS[day.weekday()]} {day}. Me is {k['me']}.\n\n<transcript>\n{body}\n</transcript>\n"


def ask(prompt, id, where="texts"):
    p = HERE / "asks" / f"{prompt}-{id}.md"
    p.parent.mkdir(exist_ok=True)
    p.write_text(request(prompt, id, where))
    print(p)


def quoted(item, said):
    """The turn whose words hold the quote: the one it names, else the nearest one that does. None: not in the text."""
    q = plain(re.sub(r"^\W*(\[?\d+:\d\d\]? *)?(Me|Them): *", "", item.get("quote") or ""))  # a model that copies the label too
    if len(q.split()) < 2:
        return None
    secs = lambda t: int(t.split(":")[0]) * 60 + int(t.split(":")[1])
    try:
        at = secs(item["at"])
    except Exception:
        at = 0
    held = [i for i, (_, _, w) in enumerate(said) if f" {q} " in f" {plain(w)} "]
    return min(held, key=lambda i: abs(secs(said[i][0]) - at), default=None)


def seconds(t):
    """"[75:12]", "1:15:12" or "1:05" as seconds, as the app reads them; None when it is no time."""
    n = 0
    for part in re.sub(r"^\D+|\D+$", "", t).split(":"):
        if not part.isdecimal():
            return None
        n = 60 * n + int(part)
    return n


def real(at, said):
    """The times in `at` that a turn starts at. The app shows no sentence of the summary that has none (R-32)."""
    starts = {seconds(t) for t, _, _ in said}
    return [t for t in at if seconds(t) in starts]


def alike(a, b):
    """The same person to the ear: the recognizer writes Tesa as Tessa. "me" and "unknown" are never alike to a name."""
    a, b = plain(a), plain(b)
    return a == b or not {a, b} & {"me", "unknown", ""} and a[0] == b[0] and difflib.SequenceMatcher(None, a, b).ratio() >= 0.6


def score(run, ids, where="texts", print=print, seen=None):
    """`seen`, if given, gets (id, kind, item) for each line shown."""
    total = dict(mine=0, mine_found=0, mine_his=0, as_his=0, not_his=0, items=0, found=0, shown=0, unmatched=0, trap=0, planted=0, lost=0, owner_wrong=0, misheard=0, due_wrong=0, due_unsaid=0, twice=0, failed=0)
    for id in ids:
        k, places, said = load("keys", f"{id}.json"), load("places", f"{id}.json"), turns(id, where)
        at = lambda times: {i for i, (t, _, _) in enumerate(said) if t in times}
        spans = [("item", n, at(p)) for n, p in enumerate(places["items"])] + [("trap", n, at(p)) for n, p in enumerate(places["traps"])]
        mine = [n for n, i in enumerate(k["items"]) if i.get("owner") == "me"]
        total["mine"] += len(mine); total["items"] += len(k["items"])
        try:
            answer = load("answers", run, f"{id}.json")
        except Exception as e:
            total["failed"] += 1; print(f"{id}: no answer: {e}"); continue
        got, his = set(), set()
        for kind, item in [("decision", i) for i in answer["decisions"]] + [("open", i) for i in answer["open"]]:
            if plain(item.get("owner") or "") == plain(k["me"]):
                item = {**item, "owner": "me"}  # the request says "Me is <name>", so a model may answer with it: the app takes it as him
            turn = quoted(item, said)
            if turn is None:
                total["lost"] += 1; print(f"{id} LOST (quote not in the text): {item['what']} | {item.get('quote')}"); continue
            total["shown"] += 1
            if seen is not None:
                seen.append((id, kind, item))
            if item.get("due") and "due_said" in item and not ((words := plain(item["due_said"] or "")) and any(f" {words} " in f" {plain(w)} " for _, _, w in said)):
                total["due_unsaid"] += 1; print(f"{id} DAY WITH NO WORDS {item['due']} | {item['due_said']}")  # the app shows no day then
            hit = [(what, n) for what, n, s in spans if turn in s]
            same = [n for what, n in hit if what == "item" and k["items"][n]["kind"] == kind]
            if kind == "open" and alike(item.get("owner") or "", "me"):
                total["as_his"] += 1; total["not_his"] += bool(same) and not set(same) & set(mine)
            fresh = [n for n in same if n not in got]
            if fresh or same:
                n = (fresh or same)[0]
                total["twice"] += not fresh
                got.add(n)
                if kind == "open" and alike(item.get("owner") or "", "me"):
                    his.add(n)  # shown as his own to-do; with another owner it is found, but nobody offers it to him
                want = k["items"][n]
                if kind == "open" and fresh:
                    if alike(item.get("owner") or "", want["owner"]):
                        total["misheard"] += item["owner"].lower() != want["owner"].lower()
                    else:
                        total["owner_wrong"] += 1; print(f"{id} OWNER {item.get('owner')} for {want['owner']}: {want['what']}")
                    if item.get("due") != want["due"]:
                        total["due_wrong"] += 1; print(f"{id} DUE {item.get('due')} for {want['due']}: {want['what']}")
            elif any(what == "trap" for what, _ in hit):
                total["trap"] += 1; total["planted"] += any(k["traps"][n]["type"] == "planted" for w, n in hit if w == "trap"); print(f"{id} TRAP? {[k['traps'][n]['type'] for w, n in hit if w == 'trap']} {kind}: {item['what']}")
            else:
                total["unmatched"] += 1; print(f"{id} UNMATCHED [{said[turn][0]}] {kind}: {item['what']} | near {[k['items'][n]['what'][:40] for w, n in hit if w == 'item']}")
        total["found"] += len(got); total["mine_found"] += len(got & set(mine)); total["mine_his"] += len(his & set(mine))
        for n in set(range(len(k["items"]))) - got:
            print(f"{id} MISSED {k['items'][n].get('owner', 'decision')}: {k['items'][n]['what']}")
    print(run, " ".join(f"{a}={b}" for a, b in total.items()))
    return total


if __name__ == "__main__":
    ask(*sys.argv[2:]) if sys.argv[1] == "ask" else score(sys.argv[3], sys.argv[4:], sys.argv[2])
