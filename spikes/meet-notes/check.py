"""What code can check about the invented meetings: `check.py` for all, `check.py T1 J3` for some.
Says nothing of what a J key holds, so the person who tunes can run it."""
import datetime, json, pathlib, re, sys

HERE = pathlib.Path(__file__).parent
TRAPS = {"could", "dropped", "changed", "joke", "planted", "done", "other"}


def check(path):
    k, bad = json.loads(path.read_text()), []
    say = lambda ok, what: ok or bad.append(what)
    say(set(k) == {"id", "lang", "minutes", "date", "me", "them", "about", "items", "traps"}, "fields")
    day = datetime.date.fromisoformat(k["date"])
    say(day.weekday() < 5, "the call is at a weekend")
    for i in k["items"]:
        say(i["kind"] in ("decision", "open") and 0 <= i["where"] <= 1, f"item: {i['what'][:40]}")
        if i["kind"] == "open":
            say(i["owner"] in ["me", "unknown", *k["them"]], f"owner: {i['what'][:40]}")
            say(i["due"] is None or datetime.date.fromisoformat(i["due"]) >= day, f"due before the call: {i['what'][:40]}")
    say(all(t["type"] in TRAPS and t["wrong"] for t in k["traps"]), "traps")
    say(any(i.get("owner") == "me" for i in k["items"]), "nothing for the user")
    text = HERE / "texts" / f"{k['id']}.txt"
    words = 0
    if text.exists():
        turns = [re.match(r"\[(\d+):(\d\d)\] (Me|Them): (.+)", l) for l in text.read_text().splitlines() if l.strip()]
        say(all(turns), f"{turns.count(None)} lines are not turns")
        turns = [t for t in turns if t]
        words = sum(len(t[4].split()) for t in turns)
        times = [int(t[1]) * 60 + int(t[2]) for t in turns]
        say(times == sorted(times), "times go back")
        say(abs(times[-1] / 60 - k["minutes"]) < 4, f"ends at minute {times[-1] // 60}")
        say(.8 < words / (150 * k["minutes"]) < 1.2, f"{words} words")
    return k, words, bad


if __name__ == "__main__":
    wrong = 0
    for p in sorted((HERE / "keys").glob("*.json")):
        if len(sys.argv) > 1 and p.stem not in sys.argv[1:]:
            continue
        k, words, bad = check(p)
        wrong += bool(bad)
        print(p.stem, k["lang"], k["minutes"], f"{len(k['items'])} items, {len(k['traps'])} traps, {words} words", "; ".join(bad) or "ok")
    sys.exit(bool(wrong))
