#!/usr/bin/env python3
"""What the call's sound holds where it is torn (#1630): the f32 samples that a rig build writes with
HYPERME_RIG_RAW_CALL (crates/hyperme-platform/src/meeting_capture/raw.rs, which says the format).

  raw-gaps.py <file.raw or .raw.gz>… [--at <from>-<to>]…   each torn stretch, and those of --at in seconds
  raw-gaps.py --bits <file>                                each block: stream, rate, ns, timed, frames, bits

Seconds are from the first sample of all the files; the ms after them are of HyperMe's log. A stretch is the app's own
rule for a tear with gaps from 0.5 ms on, where a gap is what stays under LOOSE. In it, for silence as exact zeros, as
what 16 bits write as 0 (under HALF) and as LOOSE: how long the gaps and the sound between them are, and the largest
value in the gaps, but for EDGE samples at each end. Then three gaps of it, sample by sample. Exits 1 when a file is
not whole; what it holds is told.
"""

import array
import bisect
import gzip
import statistics
import struct
import sys

HEAD = struct.Struct("<4sIQQII")
HALF, LOOSE = 2.0 ** -16, 2.0 ** -10
SILENCES = (("exact 0.0", 0.0), ("|x| < 2^-16", HALF), ("|x| < 2^-10", LOOSE))
# The app's rule (CRUMBS, TORN, CRUMB) with shorter gaps, and a hole in time.
CRUMBS, TORN_S, CRUMB_S, GAP_S, BREAK_S = 5, 5, 0.05, 0.0005, 0.005
# A gap that is shown in full is no longer than this, and has so many samples of sound at each side.
SHOWN_S, BESIDE = 0.02, 6
# The samples at each end of a gap that may still be of the sound beside it.
EDGE = 3


class NotWhole(Exception):
    pass


def blocks(path):
    """Each block: stream, rate, came in ns, timed, samples."""
    count = 0
    with (gzip.open if path.endswith(".gz") else open)(path, "rb") as f:
        while True:
            head = f.read(HEAD.size)
            if len(head) < HEAD.size:
                raise NotWhole(f"{path}: no end after {count} blocks")
            kind, rate, stream, came, timed, frames = HEAD.unpack(head)
            if kind == b"HEND":
                if came != count or f.read(1):
                    raise NotWhole(f"{path}: its end says {came} blocks, and it has {count}")
                return
            if kind != b"HRAW":
                raise NotWhole(f"{path}: no block after {count} blocks")
            data = f.read(4 * frames)
            if len(data) < 4 * frames:
                raise NotWhole(f"{path}: block {count} is cut")
            samples = array.array("f")
            samples.frombytes(data)
            if sys.byteorder != "little":
                samples.byteswap()
            count += 1
            yield stream, rate, came, timed, samples


class Stream:
    def __init__(self, path):
        self.samples, self.starts, self.times, self.why = array.array("f"), [], [], None
        self.number = self.rate = self.untimed = 0
        try:
            for self.number, self.rate, came, timed, samples in blocks(path):
                self.starts.append(len(self.samples))
                self.times.append(came / 1e9 - len(samples) / self.rate)
                self.untimed += not timed
                self.samples.extend(samples)
        except (NotWhole, EOFError, OSError) as e:
            self.why = str(e)

    def at(self, i):
        """The app's second of a sample."""
        n = bisect.bisect_right(self.starts, i) - 1
        return self.times[n] + (i - self.starts[n]) / self.rate

    def index(self, second):
        n = max(bisect.bisect_right(self.times, second) - 1, 0)
        end = self.starts[n + 1] if n + 1 < len(self.starts) else len(self.samples)
        return min(max(self.starts[n] + round((second - self.times[n]) * self.rate), self.starts[n]), end)

    def breaks(self):
        ends = [t + (b - a) / self.rate for t, a, b in zip(self.times, self.starts, self.starts[1:])]
        return sum(t - end > BREAK_S for end, t in zip(ends, self.times[1:]))

    def gaps(self, under, begin=0, end=None):
        """The stretches of GAP_S or more in which every sample is under that, or 0.0 for exact zeros."""
        found, since, least = [], None, GAP_S * self.rate
        end = len(self.samples) if end is None else end
        for i, x in enumerate(self.samples[begin:end], begin):
            if -under < x < under or x == 0.0:
                if since is None:
                    since = i
            elif since is not None:
                if i - since >= least:
                    found.append((since, i))
                since = None
        if since is not None and end - since >= least:
            found.append((since, end))
        return found


def torn(gaps, rate):
    """Where the pieces of sound under CRUMB_S come CRUMBS within TORN_S: from the gap before the first to the one after."""
    crumbs = [(a, d) for (a, b), (c, d) in zip(gaps, gaps[1:]) if c - b < CRUMB_S * rate]
    found = []
    for (a, _), (e, d) in zip(crumbs, crumbs[CRUMBS - 1:]):
        if e - a <= TORN_S * rate:
            if found and a <= found[-1][1]:
                found[-1][1] = d
            else:
                found.append([a, d])
    return found


def spread(lengths, rate):
    ms = sorted(n / rate * 1000 for n in lengths)
    if not ms:
        return "none"
    return f"{len(ms)} of {ms[0]:.2f} to {ms[-1]:.2f} ms, 5 % under {ms[len(ms) // 20]:.2f}, half under {statistics.median(ms):.2f}, 95 % under {ms[-1 - len(ms) // 20]:.2f}"


def tell(stream, begin, end, zero):
    samples, rate = stream.samples, stream.rate
    a, b = stream.at(begin), stream.at(max(end - 1, begin))
    print(f"stretch {a - zero:.3f}-{b - zero:.3f} s ({b - a:.3f} s, log {a * 1000:.0f}-{b * 1000:.0f}) of stream {stream.number}")
    for name, under in SILENCES:
        gaps = stream.gaps(under, begin, end)
        inside = [abs(x) for c, d in gaps for x in samples[c + EDGE:d - EDGE]]
        print(f"  silence {name}")
        print(f"    gaps:  {spread([d - c for c, d in gaps], rate)}")
        print(f"    sound: {spread([e - d for (_, d), (e, _) in zip(gaps, gaps[1:])], rate)}")
        if inside:
            print(f"    inside the gaps: largest {max(inside):.9g}, {sum(x == 0 for x in inside)} of {len(inside)} samples are 0.0")
    short = [(c, d) for c, d in gaps if d - c <= SHOWN_S * rate]
    for c, d in dict.fromkeys(short[n] for n in (0, len(short) // 2, -1)) if short else ():
        print(f"  gap at {stream.at(c) - zero:.4f} s, {d - c} samples, with {BESIDE} at each side")
        shown = [f"{x:.9g}" for x in samples[max(c - BESIDE, 0):d + BESIDE]]
        for n in range(0, len(shown), 12):
            print("    " + " ".join(shown[n:n + 12]))


def main(args):
    if args[:1] == ["--bits"]:
        try:
            for stream, rate, came, timed, samples in blocks(args[1]):
                bits = array.array("I", samples.tobytes())
                print(stream, rate, came, timed, len(samples), " ".join(f"{x:08x}" for x in bits))
        except NotWhole as e:
            sys.exit(str(e))
        return 0
    paths, asked = [], []
    rest = iter(args)
    for arg in rest:
        if arg == "--at":
            asked.append(tuple(map(float, next(rest).split("-"))))
        else:
            paths.append(arg)
    streams = [Stream(p) for p in paths]
    whys = [s.why for s in streams if s.why]
    for why in whys:
        print(f"NOT WHOLE: {why}")
    streams = sorted((s for s in streams if s.samples), key=lambda s: s.times[0])
    if not streams:
        print("NOT WHOLE: no sound")
        return 1
    zero = streams[0].times[0]
    for s in streams:
        a, b = s.times[0] - zero, s.at(len(s.samples) - 1) - zero
        print(f"stream {s.number}: {a:.3f}-{b:.3f} s, {s.rate} a second, {len(s.starts)} blocks, {s.breaks()} holes in time, {s.untimed} blocks with no time of the system's")
    for s in streams:
        for a, b in torn(s.gaps(LOOSE), s.rate):
            tell(s, a, b, zero)
    for a, b in asked:
        for s in streams:
            i, j = s.index(a + zero), s.index(b + zero)
            if i < j:
                print("asked for:")
                tell(s, i, j, zero)
    return 1 if whys else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
