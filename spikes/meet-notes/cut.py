"""Cuts a meeting into parts for the shape "parts against whole" (spec 1293, section 7), and joins what came back.
  usage: cut.py ask FOLDER TOKENS ID...     writes asks/part-d-<ID>-<n>.md
         cut.py glue RUN ID...              the parts one after another, by code: answers/<RUN>/<ID>.json
         cut.py join RUN ID...              answers/<RUN>-parts/<ID>-<n>.json into asks/merge-<ID>.md"""
import json, sys
from notes import HERE

PROMPT = "part-d"


def split(lines, size):
    """Parts of about `size` tokens, cut between two turns; about 3.6 letters a token in both languages."""
    parts, n = [[]], 0
    many = max(1, round(sum(map(len, lines)) / 3.6 / size))
    each = sum(map(len, lines)) / many
    for l in lines:
        if n > each * len(parts) and len(parts) < many:
            parts.append([])
        parts[-1].append(l); n += len(l)
    return parts


def requests(whole, size):
    """The request for a whole meeting, as one for each part."""
    head, _, tail = whole.partition("<transcript>\n")
    parts = split(tail.split("\n</transcript>")[0].splitlines(), size)
    return [f"{head}(Part {i} of {len(parts)}.)\n<transcript>\n" + "\n".join(p) + "\n</transcript>\n" for i, p in enumerate(parts, 1)]


def merge(parts):
    body = "\n".join(f"Part {i}:\n{json.dumps(p, ensure_ascii=False)}" for i, p in enumerate(parts, 1))
    return f"{(HERE / 'prompts' / 'merge-d.md').read_text()}\n<parts>\n{body}\n</parts>\n"


def main(what, name, *rest):
    if what == "ask":
        for id in rest[1:]:
            asks = requests((HERE / "asks" / f"{PROMPT}-{id}.md").read_text(), int(rest[0]))
            for i, p in enumerate(asks, 1):
                (HERE / "asks" / f"{PROMPT}-{id}-{i}.md").write_text(p)
            print(id, len(asks), "parts")
    elif what == "glue":
        for id in rest:
            whole = {"decisions": [], "open": []}
            for p in sorted((HERE / "answers" / f"{name}-parts").glob(f"{id}-*.json")):
                try:
                    part = json.loads(p.read_text())
                except ValueError:
                    print(p.name, "is not in the form"); continue
                for k in whole:
                    whole[k] += part.get(k, [])
            (HERE / "answers" / name).mkdir(exist_ok=True)
            (HERE / "answers" / name / f"{id}.json").write_text(json.dumps(whole, ensure_ascii=False, indent=1))
    else:
        for id in rest:
            parts = sorted((HERE / "answers" / f"{name}-parts").glob(f"{id}-*.json"))
            (HERE / "asks" / f"merge-{name}-{id}.md").write_text(merge([json.loads(p.read_text()) for p in parts]))


if __name__ == "__main__":
    main(*sys.argv[1:])
