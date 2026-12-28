"""The cleaning prompt of the notes study: a model lists corrections, code applies them, and we count what got better or worse.
  usage: clean.py ask PROMPT TOKENS ID...    writes asks/<PROMPT>-<ID>-<n>.md
         clean.py score RUN ID...     answers/<RUN>/<ID>-<n>.json: words wrong before and after, names, and what code refused"""
import json, re, sys
from cut import split
from notes import HERE, load, plain, turns

NEVER = {"no", "not", "never", "nunca", "ni", "sin", "without", "nor", "nobody", "nadie", "nada", "nothing", "tampoco", "none", "ningun", "ninguno", "ninguna"}
SMALL = """zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty
fifty sixty seventy eighty ninety hundred thousand million half cero uno una dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince
dieciseis diecisiete dieciocho diecinueve veinte treinta cuarenta cincuenta sesenta setenta ochenta noventa cien ciento mil millon medio media
monday tuesday wednesday thursday friday saturday sunday lunes martes miercoles jueves viernes sabado domingo""".split()


def held(s):  # the words a correction may not touch
    return sorted(w for w in plain(re.sub(r"n['’]t\b", " not", s)).split() if w in NEVER or w in SMALL or any(c.isdigit() for c in w))


def wrong(a, b):  # words wrong of b against a
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        prev, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (x != y))
    return row[-1]


def names(id):  # what the app would know: the names on the invitation
    k = load("keys", f"{id}.json")
    return [k["me"], *k["them"]]


def requests(prompt, size, id):
    parts = split([f"[{at}] {who}: {w}" for at, who, w in turns(id, "read")], size)
    return [f"{(HERE / f'prompts/{prompt}.md').read_text()}\nNames: {', '.join(names(id))}\n(Part {i} of {len(parts)}.)\n<transcript>\n" + "\n".join(p) + "\n</transcript>\n" for i, p in enumerate(parts, 1)]


def main(what, name, *rest):
    if what == "ask":
        for id in rest[1:]:
            asks = requests(name, int(rest[0]), id)
            for i, p in enumerate(asks, 1):
                (HERE / "asks" / f"{name}-{id}-{i}.md").write_text(p)
            print(id, len(asks), "parts")
    else:
        score(name, rest)


def score(run, ids, print=print):
    """Returns, over the meetings: words, wrong before, wrong after, names said, right before, right after, corrections made, refused, not found."""
    sums = [0] * 9
    for id in ids:
        said, read = turns(id), [list(t) for t in turns(id, "read")]
        fixes = [f for p in sorted((HERE / "answers" / run).glob(f"{id}-*.json")) for f in json.loads(p.read_text())["fixes"]]
        done, refused, lost = 0, 0, 0
        before = [t[2] for t in read]
        for f in fixes:
            hit = [t for t in read if t[0] == f["at"] and t[2].count(f["wrong"]) == 1]
            if not hit:
                lost += 1
            elif held(f["wrong"]) != held(f["right"]):
                refused += 1
            else:
                hit[0][2] = hit[0][2].replace(f["wrong"], f["right"]); done += 1
        true = {(a, w): plain(s).split() for a, w, s in said}
        total = sum(map(len, true.values())); a = b = better = worse = 0
        # by turn, on the same side and time; a turn the recognizer gave no words to counts as all wrong both times
        for (at, who, now), was in zip(read, before):
            t = true.get((at, who))
            if t is None:
                continue
            x, y = wrong(t, plain(was).split()), wrong(t, plain(now).split())
            a += x; b += y; better += y < x; worse += y > x
        have = " ".join(plain(s) for _, _, s in said).split()
        seen = lambda texts, n: " ".join(map(plain, texts)).split().count(plain(n))
        n0 = sum(min(seen(before, n), have.count(plain(n))) for n in names(id)); n1 = sum(min(seen([t[2] for t in read], n), have.count(plain(n))) for n in names(id))
        there = sum(have.count(plain(n)) for n in names(id))
        sums = [x + y for x, y in zip(sums, (total, a, b, there, n0, n1, done, refused, lost))]
        print(f"{id}: {100 * a / total:.1f}% of words wrong before, {100 * b / total:.1f}% after; {len(fixes)} corrections: {done} made, {refused} refused by code, {lost} not found; "
              f"turns better {better}, worse {worse}; names right {n0} then {n1} of {there}")
    return sums


if __name__ == "__main__":
    main(*sys.argv[1:])
