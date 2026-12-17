"""Where the punctuation lands: commas turned into full stops, and paragraph breaks in place.

Aligns each pasted text with the samples folder's gold.json word by word (case and punctuation
ignored) and looks at what follows each aligned gold word:

- a gold comma that became a sentence end ('.', '?', '!') in the pasted text: the owner's
  complaint that a pause after a comma turns into a full stop;
- a gold paragraph break with a break at the same place in the pasted text ("in place"), and
  pasted breaks where the gold has none ("elsewhere").

Only gold words that align with a pasted word are counted. Prints counts per run for all clips
and for each set named in sets.json; texts never leave the machine.

Usage:
  python positions.py --set DIR --pasted label=FILE [--pasted label=FILE ...]
"""

import argparse
import difflib
import json
import re
from pathlib import Path

WORD = re.compile(r"[\w'’-]+", re.UNICODE)


def tokens(text: str) -> list[tuple[str, str]]:
    """(normalised word, what follows it: 'break', 'stop', 'comma' or '')."""
    out = []
    for m in WORD.finditer(text):
        nxt = re.match(r"[^\w]*", text[m.end():]).group(0)
        if "\n" in nxt:
            after = "break"
        elif re.search(r"[.?!…]", nxt):
            after = "stop"
        elif "," in nxt or ";" in nxt:
            after = "comma"
        else:
            after = ""
        out.append((m.group(0).lower(), after))
    return out


def score(pasted: str, gold: str) -> dict[str, int]:
    g, p = tokens(gold), tokens(pasted)
    # The last word has nothing after it in either text; drop its mark so it is not counted.
    if g:
        g[-1] = (g[-1][0], "")
    if p:
        p[-1] = (p[-1][0], "")
    sm = difflib.SequenceMatcher(None, [w for w, _ in g], [w for w, _ in p], autojunk=False)
    c = dict.fromkeys(
        ["commas", "comma_to_stop", "breaks", "breaks_in_place", "breaks_elsewhere"], 0
    )
    aligned_p = set()
    for i, j, n in sm.get_matching_blocks():
        for k in range(n):
            gw, pw = g[i + k], p[j + k]
            aligned_p.add(j + k)
            if gw[1] == "comma":
                c["commas"] += 1
                c["comma_to_stop"] += pw[1] == "stop"
            if gw[1] == "break":
                c["breaks"] += 1
                c["breaks_in_place"] += pw[1] == "break"
            elif pw[1] == "break":
                c["breaks_elsewhere"] += 1
    # Breaks after pasted words that align with nothing in the gold are elsewhere too.
    c["breaks_elsewhere"] += sum(
        1 for j, (_, a) in enumerate(p) if a == "break" and j not in aligned_p
    )
    return c


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", required=True, type=Path)
    ap.add_argument("--pasted", action="append", required=True)
    args = ap.parse_args()
    gold = json.loads((args.set / "gold.json").read_text())
    sets_file = args.set / "sets.json"
    sets = json.loads(sets_file.read_text()) if sets_file.exists() else {}
    # sets.json maps each sample to its set name.
    by_set: dict[str, set[str]] = {}
    for sample, name in sets.items():
        by_set.setdefault(name, set()).add(sample)
    groups = {"all": None} | dict(sorted(by_set.items()))
    print(
        "| Run | Clips | Commas | Comma became full stop | Gold breaks | Breaks in place "
        "| Breaks elsewhere |\n|---|---|---|---|---|---|---|"
    )
    for item in args.pasted:
        label, path = item.split("=", 1)
        pasted = json.loads(Path(path).read_text())
        for gname, ids in groups.items():
            tot = dict.fromkeys(
                ["clips", "commas", "comma_to_stop", "breaks", "breaks_in_place", "breaks_elsewhere"], 0
            )
            for sample, text in pasted.items():
                if sample not in gold or (ids is not None and sample not in ids):
                    continue
                tot["clips"] += 1
                for k, v in score(text, gold[sample]).items():
                    tot[k] += v
            if tot["clips"]:
                print(
                    f"| {label}, {gname} | {tot['clips']} | {tot['commas']} | {tot['comma_to_stop']} "
                    f"| {tot['breaks']} | {tot['breaks_in_place']} | {tot['breaks_elsewhere']} |"
                )


if __name__ == "__main__":
    main()
