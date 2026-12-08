# Dictation and speech

## What it is

Hold a key, speak, release: cleaned text is pasted where the cursor is. This theme holds the live
dictation path (key, microphone, speech provider, cleanup, paste), the personal dictionary, tone
and formatting, dictation history and its ground-truth samples, and the layer of speech and model
providers every other theme calls. The hotkey and paste code take input from other apps, so
changes there get two critics ([CLAUDE.md](../../CLAUDE.md), "The build path").

Not here: what happens after "Hyper, …" is heard ([commands-router.md](commands-router.md)), and
how Hyper shows that it is listening ([hyper-panel-look.md](hyper-panel-look.md)).

## Decisions

- Cloud speech and language models first; no local models for dictation in version 1 (owner,
  24 November 2026, [CLAUDE.md](../../CLAUDE.md)).
- Spanish and English, one language per dictation, detected automatically; mixed sentences are
  not a requirement (owner, 24 November 2026, [RESEARCH.md](../RESEARCH.md), section 2). Both
  are tested at public release; other languages work, labelled untested (26 November 2026,
  [PRD](../PRD.md) Q-10).
- One key; "Hyper" in the first words routes to commands (owner, 26 and 27 November 2026, PRD Q-3).
- History keeps audio and text on the Mac, 30 days or unlimited, so a dropped connection never
  loses a dictation (owner, 26 November 2026).
- Speechmatics stays the speech provider (30 November 2026,
  [research](../research/2026-11-30-speech-providers.md)); long dictations are still open.
- Every provider on its own API, a default model for tasks with per-task overrides (owner,
  6 December 2026, [spec 560](../../specs/560-provider-layer/spec.md)). Model names live in
  config, never in code.
- 0.1.0 shipped dictation on 3 December 2026; its open live checks moved to 0.2.
- With a Bluetooth headset as the system's default input and no microphone picked, a dictation
  records from the Mac's own microphone; a switch in Settings, on by default, gives the headset
  back (owner, 8 December 2026, [#645](https://github.com/AndresHG/hyperme/issues/645)). The
  measured headset start is about 0.85 s late
  ([results](../results/2026-12-08-headset-start.md)). With no usable built-in microphone (none
  listed, or the lid closed) the headset is used, so a dictation is never silent.

## Rules

- The choice of microphone is one pure function, `hyperme_core::microphones::choose` (next to
  `pick`); the platform answers its questions through the `Inputs` trait. A start decides from
  the cached kind of each input and never asks the system for one (spec 671); kinds are learnt at
  launch, when the system's inputs change, and after a stop. The one system read a start makes
  for #645 is the lid's state, and only with a Bluetooth default and the switch on: about 12 µs
  (an IOKit registry read, measured on an M-series Mac, 8 December 2026).

- A change to the hotkey, capture, paste or the engine gets two independent critics and merges
  only when both say MERGE.
- Clips and transcripts of real speech never enter the repository; the harness's sets are
  synthetic or stay on the owner's Mac.
- A paid run on the owner's key needs his yes
  ([platform-build-tests.md](platform-build-tests.md), "Rules").

## Open questions

- The late microphone start with a Bluetooth input cuts the first words: redirected to the Mac's
  own microphone ([#645](https://github.com/AndresHG/hyperme/issues/645)); its live measurement
  with the owner's headset (AC-8) is still to do. A Mac with only a headset, or with its lid
  closed, still loses about 0.85 s at the start. AirPods as the default input are unchecked
  ([#486](https://github.com/AndresHG/hyperme/issues/486)).
- Key-down to recording is over budget ([#441](https://github.com/AndresHG/hyperme/issues/441)); the slowest tenth of dictations misses
  800 ms ([#631](https://github.com/AndresHG/hyperme/issues/631)).
- Cleaning text in pieces while the user speaks ([#220](https://github.com/AndresHG/hyperme/issues/220),
  [research](../research/2026-12-01-streaming-cleanup.md)).
- Long dictations on Speechmatics, and Enhanced with the dictionary
  ([research](../research/2026-11-30-speech-providers.md)).
- Provider follow-ups: [#641](https://github.com/AndresHG/hyperme/issues/641), [#636](https://github.com/AndresHG/hyperme/issues/636), a model per task ([#620](https://github.com/AndresHG/hyperme/issues/620)),
  self-hosted providers ([#261](https://github.com/AndresHG/hyperme/issues/261)).

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| Key-down to recording | under 50 ms | the trace store; `scripts/gate-391.sh` |
| Key release to cleaned text | under 800 ms | the trace store; `crates/hyperme-quality` |

Idle memory and CPU are in [platform-build-tests.md](platform-build-tests.md).

## Links

- Specs: [25 dictation core](../../specs/25-dictation-core/spec.md),
  [93 dictionary](../../specs/93-personal-dictionary/spec.md),
  [96 provider settings](../../specs/96-provider-settings/spec.md),
  [182 trace store](../../specs/182-trace-store/spec.md),
  [267 ground truth](../../specs/267-ground-truth-samples/spec.md),
  [560 provider layer](../../specs/560-provider-layer/spec.md).
- Other open issues: tone per app [#252](https://github.com/AndresHG/hyperme/issues/252), formatting on Groq [#253](https://github.com/AndresHG/hyperme/issues/253), dictionary
  checks [#214](https://github.com/AndresHG/hyperme/issues/214), feedback on a dictation [#295](https://github.com/AndresHG/hyperme/issues/295), sharing samples [#288](https://github.com/AndresHG/hyperme/issues/288),
  engine threads [#485](https://github.com/AndresHG/hyperme/issues/485) and [#481](https://github.com/AndresHG/hyperme/issues/481).
- Results: `docs/results/`, the files on speed tests, mic start, dictionary and cleanup.
