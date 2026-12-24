"""Cuts a meeting into parts for the shape "parts against whole" (spec 1293, section 7), and joins what came back.
  usage: cut.py ask FOLDER TOKENS ID...     writes asks/part-c-<ID>-<n>.md
         cut.py glue RUN ID...              the parts one after another, by code: answers/<RUN>/<ID>.json
         cut.py join RUN ID...              answers/<RUN>-parts/<ID>-<n>.json into asks/merge-<ID>.md"""
import json, sys
from notes import HERE, turns

what, name, *rest = sys.argv[1:]
PROMPT = "part-c"
if what == "ask":
    size, ids = int(rest[0]), rest[1:]
    for id in ids:
        head, _, tail = (HERE / "asks" / f"{PROMPT}-{id}.md").read_text().partition("<transcript>\n")
        lines = tail.split("\n</transcript>")[0].splitlines()
        parts, n = [[]], 0
        many = max(1, round(sum(map(len, lines)) / 3.6 / size))  # about 3.6 letters a token in both languages
        each = sum(map(len, lines)) / many
        for l in lines:
            if n > each * len(parts) and len(parts) < many:
                parts.append([])
            parts[-1].append(l); n += len(l)
        for i, p in enumerate(parts, 1):
            (HERE / "asks" / f"{PROMPT}-{id}-{i}.md").write_text(f"{head}(Part {i} of {len(parts)}.)\n<transcript>\n" + "\n".join(p) + "\n</transcript>\n")
        print(id, len(parts), "parts")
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
        body = "\n".join(f"Part {i}:\n{json.dumps(json.loads(p.read_text()), ensure_ascii=False)}" for i, p in enumerate(parts, 1))
        (HERE / "asks" / f"merge-{name}-{id}.md").write_text(f"{(HERE / 'prompts' / 'merge.md').read_text()}\n<parts>\n{body}\n</parts>\n")
