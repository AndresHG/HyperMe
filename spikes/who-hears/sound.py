"""The sound of the run: docs/research/2026-12-25-who-hears-a-voice.md, section 4, by its table and a fixed seed.
Opens no microphone and plays nothing: `say` and `afconvert` write to files. Everything is 16 kHz mono."""
import hashlib, json, random, re, subprocess, wave, zipfile
from pathlib import Path
from xml.etree import ElementTree
import numpy as np

RATE, LEAD = 16000, .05  # every piece of voice begins 0.05 s before its first word
LIVE = Path(__file__).resolve().parents[1] / "localmeet" / "live"
# No voice, text, song, speaker or random number is in both sets.
SETS = {
    "judge": dict(seed=1384, text="a", meetings=["ES2004a", "IS1009a", "TS3003a"], singers=["Cellos", "Good News", "Organ"],
                  voices={"es": ["Mónica", "Eddy (Español (España))", "Flo (Español (España))"], "en": ["Samantha", "Daniel", "Karen"]},
                  short={"es": ["Sí, te oigo.", "Vale, perfecto.", "Un momento, por favor.", "No, todavía no.", "Creo que sí."],
                         "en": ["Yes, I can hear you.", "Okay, sounds good.", "One moment, please.", "No, not yet.", "I think so."]}),
    "tune": dict(seed=4831, text="b", meetings=["ES2011a"], singers=["Bells"],
                 voices={"es": ["Reed (Español (España))"], "en": ["Rishi"]},
                 short={"es": ["Hola, buenos días.", "Claro, sin problema.", "Ahora lo miro."],
                        "en": ["Hello, good morning.", "Sure, no problem.", "Let me check."]}),
}
MEN = ["00610", "01523", "02484", "03397", "04310", "05223", "06136", "07049", "07508", "08421", "08784", "09334", "09697"]
SPAIN = ["esw_02484", "esw_03397", "esw_04310"]
SPEAKERS = {"judge": [f"arm_{m}" for m in MEN[:10]] + ["arf_02485", "arf_03398"], "tune": [f"arm_{m}" for m in MEN[10:]] + ["arf_04311"]}


def load(path):
    with wave.open(str(path)) as w:
        assert (w.getframerate(), w.getnchannels(), w.getsampwidth()) == (RATE, 1, 2), path
        return np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float32) / 32768


def save(path, s):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
        w.writeframes(np.clip(np.rint(s * 32768), -32767, 32767).astype("<i2").tobytes())


def convert(path, to, *how):
    r = subprocess.run(["afconvert", *how, str(path), str(to)], capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(f"afconvert refused {path}: {r.stderr.strip()}")


def read(path, tmp):
    """Any sound file of the downloads. `--mix` is refused for one that is mono already, as the meetings are."""
    to, info = tmp / "read.wav", subprocess.run(["afinfo", str(path)], capture_output=True, text=True).stdout
    mix = [] if re.search(r"Data format: +1 ch", info) else ["-c", "1", "--mix"]
    convert(path, to, "-f", "WAVE", "-d", f"LEI16@{RATE}", *mix)
    return load(to)


def codec(s, tmp):
    """Through a call's Opus at 16 kbps and back, of the same length."""
    a, b, c = tmp / "a.wav", tmp / "b.caf", tmp / "c.wav"
    save(a, s)
    convert(a, b, "-f", "caff", "-d", f"opus@{RATE}", "-b", "16000")
    convert(b, c, "-f", "WAVE", "-d", f"LEI16@{RATE}", "-c", "1")
    return np.pad(load(c), (0, len(s)))[:len(s)]


def db(s):
    return 10 * np.log10(max(np.mean(np.square(s, dtype=np.float64)), 1e-12))


def at(s, level):
    return s * 10 ** ((level - db(s)) / 20)


def noise(n, level, rng):
    return at(rng.standard_normal(n), level)


def keys(n, level, rng):
    """The maker of T-12 (rig/probe/meet/speech.py)."""
    s, i = np.zeros(n), int(rng.integers(4000))
    while i < n - 900:
        s[i:i + 800] += rng.uniform(.3, 1) * rng.standard_normal(800) * np.exp(-np.arange(800) / 90)
        i += int(rng.choice([.09, .12, .16, .25, .9]) * RATE * rng.uniform(.8, 1.3))
    return at(s, level)


def chords(n, level, rng):
    """The maker of T-12."""
    s, i = np.zeros(n), 0
    while i < n:
        j = np.arange(min(int(RATE * rng.choice([.25, .5, 1])), n - i))
        notes = [rng.choice([110, 131, 147, 165, 196]) * m for m in (1, 1.25, 1.5, 2)]
        s[i:i + len(j)] = np.exp(-j / (RATE * .5)) * sum(np.sin(2 * np.pi * f * h * j / RATE) / h for f in notes for h in (1, 2, 3)) \
            + rng.normal(0, 2, len(j)) * np.exp(-j / 300)
        i += len(j)
    return at(s, level)


def fan(n, level, rng):
    """Noise that loses 6 dB an octave over 200 Hz."""
    f = np.fft.rfftfreq(n, 1 / RATE)
    return at(np.fft.irfft(np.fft.rfft(rng.standard_normal(n)) / (1 + f / 200), n), level)


def bump(level, rng):
    """A cough or a door: 0.4 s, high or low."""
    n = int(.4 * RATE)
    f = np.fft.rfftfreq(n, 1 / RATE)
    keep = (f > 300) & (f < 3000) if rng.random() < .5 else f < 150
    return at(np.fft.irfft(np.fft.rfft(rng.standard_normal(n)) * keep, n) * np.exp(-np.arange(n) / (.08 * RATE)), level)


def far(s, rng):
    """A room of 60 m3: an echo of 0.4 to 0.8 s, the speaker at 3 to 5 m. The echo's strength is that of the distance."""
    echo, away = rng.uniform(.4, .8), rng.uniform(3, 5)
    n = int(echo * RATE)
    tail = rng.standard_normal(n) * 10 ** (-3 * np.arange(n) / n)
    tail[:40] = 0
    tail *= away / (.057 * np.sqrt(60 / echo)) / np.sqrt(np.sum(tail ** 2))
    tail[0] = 1
    size = 1 << int(len(s) + n).bit_length()
    return np.fft.irfft(np.fft.rfft(s, size) * np.fft.rfft(tail, size), size)[:len(s) + n]


def trim(s):
    """From LEAD before the first loud 20 ms to LEAD after the last."""
    n = RATE // 50
    loud = [k for k, l in enumerate([db(s[i:i + n]) for i in range(0, len(s) - n + 1, n)]) if l > -60]
    peak = max(db(s[k * n:k * n + n]) for k in loud)
    loud = [k for k in loud if db(s[k * n:k * n + n]) > peak - 30]
    lead = int(LEAD * RATE)
    return np.concatenate([np.zeros(lead), s[loud[0] * n:(loud[-1] + 1) * n], np.zeros(lead)])


def place(bed, s, second, own_room=False):
    """Puts a sound in a bed, with soft ends. A sound that carries its own room takes the place of the bed."""
    i = int(second * RATE)
    s = s[:len(bed) - i].copy()
    ends = np.ones(len(s))
    k = min(int((.04 if own_room else .01) * RATE), len(s) // 2)
    ends[:k], ends[-k:] = np.linspace(0, 1, k), np.linspace(1, 0, k)
    if own_room:
        bed[i:i + len(s)] *= np.sqrt(1 - ends ** 2)
    bed[i:i + len(s)] += s * ends


def spans(words, others):
    """Where one person talks and nobody else makes a sound: (start, end of the words of 1 to 2 s, end of up to 10 s)."""
    got, i = [], 0
    alone = lambda a, b: not any(x < b + .2 and y > a - .2 for x, y in others)
    while i < len(words):
        a, short, long = words[i][0], None, None
        j = i
        while j < len(words) and words[j][1] - a <= 10 and (j == i or words[j][0] - words[j - 1][1] <= 1) and alone(a, words[j][1]):
            long = words[j][1]
            short = long if 1 <= long - a <= 2 else short
            j += 1
        if long:
            got.append((a, short, long))
        i = max(j, i + 1)
    return got


class Voices:
    """The people of one set. Nobody's sentence is given twice."""

    def __init__(self, data, which, tmp, rng):
        self.tmp, self.rng, self.turn, self.lists, self.rooms, self.home = tmp, rng, {}, {}, {}, {}
        self.sound = {f"{m}.{mic}": read(data / f"{m}.{mic}.wav", tmp) for m in SETS[which]["meetings"] for mic in ("Mix-Headset", "Array1-01")}
        self.levels, people = [], []
        notes = zipfile.ZipFile(data / "ami_public_manual_1.6.2.zip")
        who = notes.read(next(n for n in notes.namelist() if n.endswith("corpusResources/meetings.xml"))).decode("latin-1")
        for m in SETS[which]["meetings"]:
            block = re.search(rf'<meeting [^>]*observation="{m}".*?</meeting>', who, re.S).group()
            names = {re.search(r'nxt_agent="(\w)"', t).group(1): re.search(r'global_name="(\w+)"', t).group(1) for t in re.findall(r"<speaker [^>]*>", block)}
            said, sounds = {}, {}
            for n in notes.namelist():
                if hit := re.search(rf"(?:^|/)words/{m}\.(\w)\.words\.xml$", n):
                    a = names[hit.group(1)]
                    all_ = [(float(e.get("starttime")), float(e.get("endtime")), e) for e in ElementTree.fromstring(notes.read(n)) if e.get("starttime") and e.get("endtime")]
                    sounds[a] = [(x, y) for x, y, _ in all_]
                    said[a] = sorted((x, y) for x, y, e in all_ if e.tag == "w" and not e.get("punc") and y > x)
            people += said
            self.home |= dict.fromkeys(said, m)
            table = self.sound[f"{m}.Array1-01"]
            for a, words in said.items():
                others = [s for b in sounds if b != a for s in sounds[b]]
                for x, short, long in spans(words, others):
                    if short or long - x >= 4:
                        self.levels.append(db(table[int(x * RATE):int(long * RATE)]))
                    if long - x >= 4:
                        self.put("en", "long", a, (m, x, long))
                    elif short:
                        self.put("en", "short", a, (m, x, short))
            self.rooms[m], end = [], None
            for x, y in sorted(s for b in sounds.values() for s in b):
                if end is not None and x - end >= 2:
                    self.rooms[m].append(table[int((end + .5) * RATE):int((x - .5) * RATE)])
                end = max(end or 0, y)
            assert sum(map(len, self.rooms[m])) > 5 * RATE, f"{m}: under 5 s of its table microphone with nobody speaking"
        assert len(set(people)) == 4 * len(SETS[which]["meetings"]), f"the meetings share people: {sorted(people)}"
        self.zips = {}
        for z in (zipfile.ZipFile(data / "es_ar_male.zip"), zipfile.ZipFile(data / "es_weather_messages.zip")):
            text = dict(l.split("\t", 1) for n in z.namelist() if n.endswith(".tsv") for l in z.read(n).decode().splitlines() if "\t" in l)
            for n in sorted(n for n in z.namelist() if n.endswith(".wav")):
                id = n.rsplit("/", 1)[-1][:-4]
                # A text belongs to one set, whoever reads it: a third of them tune.
                if id in text and (hashlib.sha1(text[id].strip().lower().encode()).digest()[0] % 3 == 0) == (which == "tune"):
                    self.zips.setdefault("_".join(id.split("_")[:2]), []).append((z, n))
        for a, names in self.zips.items():
            rng.shuffle(names)
            half = len(names) // 4 * 2
            for i in range(0, half, 2):
                self.put("spain" if a in SPAIN else "es", "long", a, names[i:i + 2])
            for n in names[half:]:
                self.put("spain" if a in SPAIN else "es", "short", a, [n])
        for (lang, _), by in self.lists.items():
            want = {"es": SPEAKERS[which], "spain": SPAIN, "en": people}[lang]
            for a in [a for a in by if a not in want]:
                del by[a]
            assert lang == "en" or set(by) == set(want), f"not all of the {lang} speakers are in the files: {sorted(by)}"
            for a in by:
                rng.shuffle(by[a])
        self.level = float(np.median(self.levels))

    def put(self, lang, shape, who, what):
        self.lists.setdefault((lang, shape), {}).setdefault(who, []).append(what)

    def take(self, lang, short, mic, meeting=None):
        """The next person's next piece: the sound, and who. By turns, so that all are heard about as often.
        `meeting`: only somebody of that one."""
        by = self.lists[lang, "short" if short else "long"]
        self.turn[lang] = self.turn.get(lang, -1) + 1
        order = sorted(a for a in by if meeting is None or self.home[a] == meeting)
        order = order[self.turn[lang] % len(order):] + order[:self.turn[lang] % len(order)]
        who = next((a for a in order if by[a]), None)
        if who is None:
            raise SystemExit(f"no more pieces of {lang}, {'short' if short else 'long'}: the plan needs more than {meeting or 'these files'} can give")
        what = by[who].pop()
        if lang == "en":
            m, a, b = what
            return self.sound[f"{m}.{mic}"][max(0, int((a - LEAD) * RATE)):int((b + LEAD) * RATE)].astype(np.float64), who
        parts = []
        for z, n in what:
            (self.tmp / "z.wav").write_bytes(z.read(n))
            parts += [trim(read(self.tmp / "z.wav", self.tmp)), np.zeros(int(.3 * RATE))]
        s = np.concatenate(parts[:-1])
        return s[:int((LEAD + self.rng.uniform(1, 2)) * RATE)] if short else s[:10 * RATE], who

    def distant(self, lang, short, n, meeting=None):
        """A far voice, who, `n` samples of its room, and the meeting of that room: always the voice's own, or the
        background would jump at the first word. In Spanish the room is made up, and there is no meeting."""
        if lang == "en":
            v, who = self.take(lang, short, "Array1-01", meeting)
            return v, who, self.table_room(n, self.home[who]), self.home[who]
        v, who = self.take(lang, short, None)
        return at(far(v, self.rng), self.level), who, noise(n, -60, self.rng), None

    def table_room(self, n, meeting):
        """The table microphone of one meeting with nobody speaking, pieces joined over 40 ms until there is enough."""
        out, k, rooms = np.zeros(0), int(.04 * RATE), self.rooms[meeting]
        while len(out) < n:
            s = rooms[int(self.rng.integers(len(rooms)))].astype(np.float64)
            if len(out):
                up = np.linspace(0, 1, k)
                out[-k:] = out[-k:] * np.sqrt(1 - up ** 2) + s[:k] * up
                s = s[k:]
            out = np.concatenate([out, s])
        return out[:n]


def say(voice, text, tmp):
    """One of the Mac's voices, to a file. Never played."""
    f = tmp / "say.wav"
    f.unlink(missing_ok=True)
    r = subprocess.run(["say", "-v", voice, "-o", str(f), f"--data-format=LEI16@{RATE}", text], capture_output=True, text=True)
    if r.returncode or not f.exists() or f.stat().st_size < 5000:
        raise SystemExit(f"this Mac has no voice {voice}: {r.stderr.strip()}")
    return trim(load(f))


def wrong(tune, judge):
    """What may not be in the two sets, read from their lists: a voice or a song in both, a room that is not the voice's."""
    who = lambda items: {w for i in items for w in i.get("who", "").split(",")} - {"", "chords"}
    why = [f"in both sets: {w}" for w in sorted(who(tune) & who(judge))]
    for i in tune + judge:
        if i.get("lang") == "en" and (i["kind"] == "far" or i.get("away")) and set(i["homes"]) != {i["bed"]}:
            why.append(f"{i['file']}: the room of {i['bed']} under voices of {', '.join(sorted(set(i['homes'])))}")
    return why


def make(data, out, which):
    """480 clips and 44 starts in all, of both sets. The numbers of the files are in mixed order. Gives the list of them."""
    this, judge = SETS[which], which == "judge"
    rng, d, tmp = np.random.default_rng(this["seed"]), out / which, out / "tmp"
    d.mkdir(parents=True, exist_ok=False); tmp.mkdir(exist_ok=True)
    people, items = Voices(data, which, tmp, rng), []
    songs = [(s, read(data / s["file"], tmp)) for s in json.loads(Path(__file__).with_name("sources.json").read_text()) if s.get("set") == which]
    lines = {l: [p for p in (LIVE / f"{l}-{this['text']}.txt").read_text().split("\n") if len(p.split()) > 15] for l in ("es", "en")}
    CLIP = 15 * RATE

    def shares(n, langs=("es", "en")):
        """Half and half of each thing in each language, dealt at random so that no two go together."""
        rows = []
        for k, lang in enumerate(langs):
            m = n // len(langs) + (k < n % len(langs))
            deal = lambda: rng.permutation(np.arange(m) < (m + (k % 2 == 0)) // 2).tolist()
            rows += [dict(lang=lang, short=s, codec=c, made=v, low=h) for s, c, v, h in zip(deal(), deal(), deal(), deal())]
        return rows

    def add(s, kind, first, clip=True, **about):
        if about.get("codec"):
            s = codec(s, tmp)
        save(tmp / f"item-{len(items)}.wav", s)
        items.append(dict(kind=kind, first=round(first, 3), clip=clip, **about))

    def start_of(short):
        return 5 + (rng.uniform(0, 6) if short else 0)

    def soft(lang, short, low):
        v, who = people.take(lang, short, "Mix-Headset")
        return at(v, rng.uniform(-55, -45)), who, -65 if low else -60

    normal, count = [], {}
    for r in shares(40 if judge else 20):
        l = r["lang"]
        if r["made"]:
            k = count[l, r["short"]] = count.get((l, r["short"]), -1) + 1
            who, texts = this["voices"][l][k % len(this["voices"][l])], this["short"][l] if r["short"] else lines[l]
            v = say(who, texts[k % len(texts)], tmp)[:(2 if r["short"] else 10) * RATE]
        else:
            v, who = people.take(l, r["short"], "Mix-Headset")
        normal.append((r, v, who))
    for r, v, who in normal:
        bed, t = noise(CLIP, -60, rng), start_of(r["short"])
        place(bed, at(v, rng.uniform(-42, -20)), t)
        add(bed, "normal", t + LEAD, who=who, **{k: r[k] for k in ("lang", "short", "codec", "made")})
    murmur = np.concatenate([say(this["voices"][l][0], " ".join(lines[l][:2]), tmp) for l in ("es", "en")])[::-1]
    for i, (r, v, who) in enumerate(normal):  # the same voices, now under a noise
        under = ("keys", "murmur", "fan")[i % 3]
        s = {"keys": lambda: keys(CLIP, -45, rng), "fan": lambda: fan(CLIP, -45, rng),
             "murmur": lambda: at(sum(np.roll(np.resize(murmur, CLIP), int(rng.integers(CLIP))) for _ in range(5)), -45)}[under]()
        bed, t = noise(CLIP, -60, rng) + s, start_of(r["short"])
        place(bed, at(v, -40), t)
        add(bed, "noise", t + LEAD, who=who, under=under, **{k: r[k] for k in ("lang", "short", "codec", "made")})
    rows = [(k, r) for k in ("soft", "far") for r in shares(60 if judge else 30)]
    if judge:  # the 3 from Spain, besides: one soft and one far each, shown apart
        rows += [(k, dict(lang="spain", short=k == "far", codec=False, low=True)) for _ in SPAIN for k in ("soft", "far")]
    for kind, r in rows:
        about = {k: r[k] for k in ("lang", "short", "codec")}
        t = start_of(r["short"])
        if kind == "soft":
            v, who, hiss = soft(r["lang"], r["short"], r["low"])
            bed, own = noise(CLIP, hiss, rng), False
            about["room"] = hiss
        else:
            v, who, bed, own = people.distant(r["lang"], r["short"], CLIP)
            if own:
                about.update(bed=own, homes=[people.home[who]])
        place(bed, v, t, bool(own))
        add(bed, "spain" if r["lang"] == "spain" else kind, t + LEAD, who=who, **about)
    for r in shares(40 if judge else 20, ("-",)):
        bed = noise(CLIP, -60, rng)
        place(bed, keys(10 * RATE, rng.uniform(-50, -25), rng), 5)
        add(bed, "keys", 5, codec=r["codec"])
    seen = {True: 0, False: 0}
    for r in shares(40 if judge else 20):
        level, k, bed = rng.uniform(-35, -15), seen[r["made"]], noise(CLIP, -60, rng)
        seen[r["made"]] += 1
        if r["made"]:
            s, sung, who = chords(10 * RATE, level, rng), k % 4 == 0, "chords"
            if sung:
                who = this["singers"][k // 4 % len(this["singers"])]
                place(s, at(say(who, " ".join(lines[r["lang"]][k % len(lines[r["lang"]])].split()[:14]), tmp), level + 3), 0)
        else:
            song, whole = songs[k % len(songs)]
            i = int(rng.uniform(.1, .85) * (len(whole) - 10 * RATE))
            s, sung, who = at(whole[i:i + 10 * RATE].astype(np.float64), level), song["sung"], song["file"]
        place(bed, s, 5)
        add(bed, "music", 5, codec=r["codec"], made=r["made"], sung=sung, who=who)
    for i, r in enumerate(shares(30 if judge else 15, ("-",))):
        level = (-65, -60, -55)[i % 3]
        add(noise(CLIP, level, rng), "quiet", 0, codec=r["codec"], room=level)
    for r in shares(10 if judge else 5, ("-",)):
        add(np.zeros(CLIP), "zeros", 0, codec=r["codec"])

    START = 300 * RATE
    for k in range(10):
        level = (-65, -60, -55)[k % 3]
        add(noise(START, level, rng), "empty", 0, clip=False, room=level)
    for k in range(10 if judge else 2):
        # 7 turns of 1 to 2 s, one in each seventh of the 5 minutes. In 3 of the 10 the first comes at once.
        # A far one in English is one meeting: its room, and its people.
        lang, away, bed, own, who = ("es", "en")[k // 2 % 2] if judge else ("es", "en")[k], k % 2 == 1, None, None, []
        times = [i * 300 / 7 + rng.uniform(10, 300 / 7 - 4) for i in range(7)]
        if judge and k in (0, 3, 6):
            times[0] = rng.uniform(0, .9)
        for t in times:
            if away:
                v, a, room, own = people.distant(lang, True, START if bed is None else 1, own)
            else:
                v, a, hiss = soft(lang, True, k // 4 % 2 == 0)
                room = noise(START, hiss, rng) if bed is None else None
            bed = room if bed is None else bed
            place(bed, v, t, bool(own))
            who.append(a)
        add(bed, "talk", times[0] + LEAD, clip=False, lang=lang, away=away, at_once=times[0] < 1, who=",".join(who),
            **(dict(bed=own, homes=[people.home[a] for a in who]) if own else {}))
    for k in range(10 if judge else 2):
        bed = noise(START, -60, rng)
        for i in range(10):
            place(bed, keys(int(rng.uniform(10, 20) * RATE), rng.uniform(-50, -25), rng), i * 30 + rng.uniform(0, 10))
        for _ in range(3):
            place(bed, bump(rng.uniform(-35, -20), rng), rng.uniform(5, 290))
        add(bed, "typing", 0, clip=False)

    mixed, whole = list(enumerate(items)), hashlib.sha256()
    random.Random(this["seed"]).shuffle(mixed)
    for n, (made_as, about) in enumerate(mixed):
        about["file"] = f"{n:03}.wav"
        (tmp / f"item-{made_as}.wav").rename(d / about["file"])
        whole.update((d / about["file"]).read_bytes())
    return dict(sha256=whole.hexdigest(), far_level=people.level, items=[a for _, a in mixed])
