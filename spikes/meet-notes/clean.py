"""The cleaning prompt of the notes study: a model lists corrections, code applies them, and we count what got better or worse.
  usage: clean.py ask PROMPT TOKENS ID...    writes asks/<PROMPT>-<ID>-<n>.md
         clean.py score RUN ID...     answers/<RUN>/<ID>-<n>.json: words wrong before and after, names, and what code refused"""
import json, re, sys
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


def main(what, *rest):
    if what == "ask":
        prompt, rest = rest[0], rest[1:]
        for id in rest[1:]:
            t = [f"[{at}] {who}: {w}" for at, who, w in turns(id, "read")]
            many = max(1, round(sum(map(len, t)) / 3.6 / int(rest[0]))); each = sum(map(len, t)) / many
            parts, n = [[]], 0
            for l in t:
                if n > each * len(parts) and len(parts) < many:
                    parts.append([])
                parts[-1].append(l); n += len(l)
            for i, p in enumerate(parts, 1):
                (HERE / "asks" / f"{prompt}-{id}-{i}.md").write_text(f"{(HERE / f'prompts/{prompt}.md').read_text()}\nNames: {', '.join(names(id))}\n(Part {i} of {len(parts)}.)\n<transcript>\n" + "\n".join(p) + "\n</transcript>\n")
            print(id, len(parts), "parts")
        return
    for id in rest[1:]:
        said, read = turns(id), [list(t) for t in turns(id, "read")]
        fixes = [f for p in sorted((HERE / "answers" / rest[0]).glob(f"{id}-*.json")) for f in json.loads(p.read_text())["fixes"]]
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
        print(f"{id}: {100 * a / total:.1f}% of words wrong before, {100 * b / total:.1f}% after; {len(fixes)} corrections: {done} made, {refused} refused by code, {lost} not found; "
              f"turns better {better}, worse {worse}; names right {n0} then {n1} of {sum(have.count(plain(n)) for n in names(id))}")


main(*sys.argv[1:])
