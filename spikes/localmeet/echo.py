"""How loud must the other side be in my microphone before its words are written as mine? From files: no microphone, nothing played.
  usage: uv run --with numpy echo.py APPLELIVE OUT LOCALE ME.wav THEM.wav THE-WORDS.txt TURNS.json [MINUTES]
TURNS.json: when each turn sounds in the files, from voices.py. The room is made up: a laptop speaker's band (300 to 7,000 Hz), 30 ms late, dying away in 0.4 s. A real room is what T-7 measures."""
import json, pathlib, re, subprocess, sys, unicodedata, wave
import numpy as np

live, out, locale, me, them, text = sys.argv[1:7]
secs = int(float(sys.argv[8]) * 60) if len(sys.argv) > 8 else 600
out = pathlib.Path(out); out.mkdir(parents=True, exist_ok=True)
RATE = 16000


def read(p):
    with wave.open(p) as w:
        return np.frombuffer(w.readframes(secs * RATE), np.int16).astype(np.float64)


def loud(x):  # level while somebody speaks: the mean of the loudest third of 20 ms pieces
    e = np.sort((x[: len(x) // 320 * 320].reshape(-1, 320) ** 2).mean(1))
    return np.sqrt(e[-len(e) // 3:].mean())


def words(s):
    s = unicodedata.normalize("NFD", s.lower())
    return re.findall(r"[a-z0-9]+", "".join(c for c in s if not unicodedata.combining(c)))


a, b = read(me), read(them)
n = min(len(a), len(b)); a, b = a[:n], b[:n]
rng = np.random.default_rng(1)
tail = np.zeros(int(0.43 * RATE)); tail[int(0.03 * RATE)] = 1
t = np.arange(len(tail) - int(0.03 * RATE)) / RATE
tail[int(0.03 * RATE):] += 0.05 * rng.standard_normal(len(t)) * 10 ** (-3 * t / 0.4)
size = 1 << int(np.ceil(np.log2(n + len(tail))))
F = np.fft.rfft(b, size) * np.fft.rfft(tail, size)
f = np.fft.rfftfreq(size, 1 / RATE); F[(f < 300) | (f > 7000)] = 0
echo = np.fft.irfft(F, size)[:n]
echo *= loud(a) / loud(echo)
lines = [m.groups() for l in open(text) for m in [re.match(r"\[\d+:\d\d\] (Me|Them): (.*)", l)] if m]
times = json.load(open(sys.argv[7]))
said = [(at, end, who, words(ws)) for (at, end, who), (w, ws) in zip(times, lines) if end < n / RATE]
assert all(t[2] == l[0] for t, l in zip(times, lines))
for db in (None, 40, 30, 24, 18, 12, 6, 0):
    x = a if db is None else a + echo * 10 ** (-db / 20)
    p = out / f"echo-{db}.wav"
    with wave.open(str(p), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE); w.writeframes(np.clip(x, -32767, 32767).astype(np.int16).tobytes())
    r = subprocess.run([live, "--pace", "0", "--fast", f"{locale}={p}"], capture_output=True, text=True)
    got = [(run[1], w) for l in r.stdout.splitlines() for o in [json.loads(l)] if o.get("ev") == "res" and o["final"] for run in o["runs"] for w in words(run[0])]
    count = {"Me": [0, 0], "Them": [0, 0]}
    for at, end, who, ws in said:
        if len(ws) < 4:
            continue
        near = {w for t, w in got if at - 1 <= t <= end + 1}
        count[who][1] += 1
        count[who][0] += sum(w in near for w in ws) >= len(ws) / 2
    print(f"echo {'none' if db is None else f'{db} dB under my voice'}: {count['Them'][0]} of {count['Them'][1]} of their lines written as mine; {count['Me'][0]} of {count['Me'][1]} of my own lines there", flush=True)
