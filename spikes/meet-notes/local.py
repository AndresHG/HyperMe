"""Candidate 7 of the notes study: a model on this Mac, the real thing, speed included.
  usage: uv run --python 3.12 --with mlx-lm==0.32.2 python local.py REPO RUN PROMPT ID...
Reads asks/<PROMPT>-<ID>.md, writes answers/<RUN>/<ID>.json and prints tokens, seconds and memory."""
import json, pathlib, re, sys, time
import mlx.core as mx
from mlx_lm import load, stream_generate
from mlx_lm.sample_utils import make_sampler

HERE = pathlib.Path(__file__).resolve().parent
repo, run, prompt, *ids = sys.argv[1:]
model, tok = load(repo)
for id in ids:
    text = tok.apply_chat_template([{"role": "user", "content": (HERE / "asks" / f"{prompt}-{id}.md").read_text()}], add_generation_prompt=True, tokenize=False)
    mx.reset_peak_memory()
    start, first, out = time.perf_counter(), None, ""
    for r in stream_generate(model, tok, text, max_tokens=4000, sampler=make_sampler(temp=0.0)):
        first = first or time.perf_counter()
        out += r.text
    end = time.perf_counter()
    found = re.search(r"\{.*\}", out, re.S)
    p = HERE / "answers" / run / f"{id}.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(found[0] if found else out)
    try:
        json.loads(p.read_text()); ok = "form kept"
    except ValueError:
        ok = "FORM BROKEN"
    print(f"{id}: {r.prompt_tokens} tokens in, {r.generation_tokens} out, {first - start:.0f} s to read, {end - first:.0f} s to write, {mx.get_peak_memory() / 1e9:.1f} GB, {ok}", flush=True)
