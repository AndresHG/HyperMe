"""How far two field judges agree, and whether either favours its own family (issue #1037).

Reads two outputs of ``fields_judge.py`` (for example Opus 5.5 on every case and GPT-6.2 Sol on a
sample) and compares them on the calls both judged:
- agreement on "the speaker would accept the card", as a share and as Cohen's kappa;
- the mean absolute gap on the 1 to 5 field score;
- per setup, each judge's mean field score, and Spearman's rho over the setups' order;
- the family gap: each judge's mean score on Anthropic-made calls minus OpenAI-made calls. If the
  two judges' gaps differ, at least one leans toward a family.

    python agreement.py ../target/judge-opus.json ../target/judge-sol.json

Prints numbers only.
"""

from __future__ import annotations

import json
import statistics
import sys


def family(setup: str) -> str:
    # The setup names the model that filled the fields last ("… → anthropic-messages …").
    last = setup.split("→")[-1]
    if "claude" in last or "anthropic" in last:
        return "anthropic"
    if "gpt" in last or "openai" in last:
        return "openai"
    return "other"


def kappa(pairs):
    n = len(pairs)
    observed = sum(a == b for a, b in pairs) / n
    pa = sum(a for a, _ in pairs) / n
    pb = sum(b for _, b in pairs) / n
    expected = pa * pb + (1 - pa) * (1 - pb)
    return (observed - expected) / (1 - expected) if expected < 1 else 1.0


def ranks(values):
    order = sorted(range(len(values)), key=lambda i: values[i])
    r = [0.0] * len(values)
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and values[order[j + 1]] == values[order[i]]:
            j += 1
        for k in range(i, j + 1):
            r[order[k]] = (i + j) / 2 + 1
        i = j + 1
    return r


def spearman(xs, ys):
    if len(xs) < 3:
        return None
    rx, ry = ranks(xs), ranks(ys)
    mx, my = statistics.mean(rx), statistics.mean(ry)
    num = sum((a - mx) * (b - my) for a, b in zip(rx, ry))
    den = (sum((a - mx) ** 2 for a in rx) * sum((b - my) ** 2 for b in ry)) ** 0.5
    return num / den if den else None


def main() -> int:
    a, b = (json.load(open(p)) for p in sys.argv[1:3])
    both = []  # (setup, score by a, score by b)
    for case_id, by_setup in b["cases"].items():
        for setup, sb in by_setup.items():
            sa = a["cases"].get(case_id, {}).get(setup)
            if sa and sb:
                both.append((setup, sa, sb))
    if not both:
        print("no call judged by both")
        return 1
    accept = [(x["accept"], y["accept"]) for _, x, y in both]
    share = sum(p == q for p, q in accept) / len(accept)
    gap = statistics.mean(abs(x["fields"] - y["fields"]) for _, x, y in both)
    print(f"{a['judge']} against {b['judge']}: {len(both)} calls judged by both")
    print(f"accept agrees on {share:.1%}, Cohen's kappa {kappa(accept):.2f}")
    print(f"mean absolute gap on the field score: {gap:.2f}")

    setups = sorted({s for s, _, _ in both})
    mean_a = [statistics.mean(x["fields"] for s, x, _ in both if s == setup) for setup in setups]
    mean_b = [statistics.mean(y["fields"] for s, _, y in both if s == setup) for setup in setups]
    for setup, ma, mb in zip(setups, mean_a, mean_b):
        print(f"  {setup:<70} {ma:.2f}  {mb:.2f}")
    rho = spearman(mean_a, mean_b)
    print("Spearman's rho over setups:", "n/a" if rho is None else f"{rho:.2f}")

    for name, pick in ((a["judge"], 1), (b["judge"], 2)):
        by_family = {}
        for row in both:
            by_family.setdefault(family(row[0]), []).append(row[pick]["fields"])
        if "anthropic" in by_family and "openai" in by_family:
            diff = statistics.mean(by_family["anthropic"]) - statistics.mean(by_family["openai"])
            print(f"{name}: Anthropic-made minus OpenAI-made field score {diff:+.2f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
