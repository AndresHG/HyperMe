"""How often the rule of the paid run cannot tell, for several designs (spec 1293, 7.1). Invented misses, no model and no text.
  usage: uv run --with numpy python design.py     about a minute, one core

An item is missed by chance around a level that depends on the meeting, on the item (shared by the models) and on the item for that
model. REPEAT 1: a good part of the misses changes from one reading to the next; 5: nearly all repeat. Left out: lines invented, and
to-dos of others given to the user."""
from math import sqrt
import numpy as np

rng = np.random.default_rng(5)
OLD, NEW = [1, 1, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 6, 6], [4, 5] * 12  # the user's own items in each meeting
MEETING, ITEM, MODEL = .5, 1.5, 1.0
gh, gw = np.polynomial.hermite_e.hermegauss(40)
sig = lambda x: 1 / (1 + np.exp(-x))


def level(recall, spread):
    lo, hi = -40, 60
    for _ in range(60):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if (gw / gw.sum() * sig(mid + spread * gh)).sum() < recall else (lo, mid)
    return mid


def run(new, readings, recalls, margin, repeat, lose=0.0, n=600, draws=800):
    """recalls[0] is the dear model, the rest are cheap and cost the same. Of 100: a cheap one is taken / cannot tell / the dear one."""
    own = np.array(OLD + new); m = len(own); of = np.repeat(np.arange(m), own); end = np.zeros(3)
    at = [level(r, sqrt(MEETING**2 + ITEM**2 + MODEL**2) * repeat) for r in recalls]
    for _ in range(n):
        shared = repeat * (MEETING * rng.normal(size=m)[of] + ITEM * rng.normal(size=len(of)))
        found = []
        for j, a in enumerate(at):
            f = np.bincount(of, rng.binomial(readings, sig(a + shared + repeat * MODEL * rng.normal(size=len(of)))) / readings, minlength=m)
            found.append(f * (rng.random(m) >= lose) if j else f)
        dear, cheap = found[0], [f for f in found[1:] if f.sum() >= .8 * own.sum()]
        if dear.sum() < .8 * own.sum() or any(f.sum() > dear.sum() for f in cheap):
            end[0] += 1; continue
        w = rng.multinomial(m, np.ones(m) / m, size=draws)
        good = unsure = False
        for f in cheap:
            high = np.sort(100 * (w @ (dear - f)) / (w @ own))[int(.975 * draws) - 1]
            good |= high <= margin
            unsure |= high > margin and 100 * (dear - f).sum() / own.sum() <= margin
        end[0 if good else 1 if unsure else 2] += 1
    return "/".join(f"{x:.0f}" for x in 100 * end / n)


if __name__ == "__main__":
    print("margin, repeat, design: the cheap one 0, 3, 10 and 15 points behind")
    for margin in (5, 10, 15):
        for repeat in (1, 5):
            for name, new, readings in (("16 x 3", [], 3), ("24 x 1", NEW[:8], 1), ("40 x 1", NEW, 1)):
                print(margin, repeat, name, *[run(new, readings, (.95, r), margin, repeat) for r in (.95, .92, .85, .80)], sep="  ", flush=True)
    for recalls, lose in (((.95, .92, .92, .92, .92), 0), ((.95, .92, .92, .92, .92), .03), ((.85, .82, .82, .82, .82), 0)):
        print("five models, margin 10", recalls[:2], "meetings lost", lose, *[run(NEW, 1, recalls, 10, r, lose) for r in (1, 5)], sep="  ", flush=True)
