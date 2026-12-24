"""Cuts a meeting into parts for the shape "parts against whole" (spec 1293, section 7), and joins what came back.
  usage: cut.py ask FOLDER TOKENS ID...     writes asks/part-b-<ID>-<n>.md
         cut.py join RUN ID...              answers/<RUN>-parts/<ID>-<n>.json into asks/merge-<ID>.md"""
import json, sys
from notes import HERE, turns

what, name, *rest = sys.argv[1:]
PROMPT = "part-b"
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
else:
    for id in rest:
        parts = sorted((HERE / "answers" / f"{name}-parts").glob(f"{id}-*.json"))
        body = "\n".join(f"Part {i}:\n{json.dumps(json.loads(p.read_text()), ensure_ascii=False)}" for i, p in enumerate(parts, 1))
        (HERE / "asks" / f"merge-{name}-{id}.md").write_text(f"{(HERE / 'prompts' / 'merge.md').read_text()}\n<parts>\n{body}\n</parts>\n")
