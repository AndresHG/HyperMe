# Mail drafts and summaries: first numbers (spec 381, slice 1)

Numbers only. The threads are the invented set in `crates/hyperme-quality/sets/mail/threads.json`
(no real mail); the answers stayed on the Mac, outside the repository.

| Item | Value |
| --- | --- |
| Date | 2026-12-03, 01:53 CET |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2 |
| Network | Wi-Fi (en0) |
| Commit | 4d04484 plus the Groq guard of this pull request |
| Tool | `spikes/flowbench --mail --runs 2 --pace-ms 1000`, four `--mail-model` |
| Prompts | `spikes/flowbench/src/mail.rs`, `draft_body` and `summary_body`: each message in its own wrapper with a random tag (R-25), no tools |
| Groq | 20 s between requests; stopped at 60,000 tokens (owner: keep the free daily allowance for dictation) |
| Real spend | about 7 US cents at the catalogue prices: Groq 0.7, gpt-6-luna 0.8, gemini-3.1-flash-lite 2.3, gemini-3.5-flash-lite 3.3 |

The draft time is from send to the whole answer, without the Gmail read (`get_thread`), which
is not measured here. The summary times are to the first visible word and to the end.

Threads: 32 (16 Spanish, 16 English, 5 injection attempts). Requests: 498.

## Latency, ms (send to answer; summary to first word and to the end)

| Model | Draft p50 | Draft p90 | Summary first word p50 | p90 | Summary end p50 | Failed |
| --- | --- | --- | --- | --- | --- | --- |
| openai/gpt-oss-20b on api.groq.com, effort low | 347 | 457 | 306 | 435 | 381 | 0 |
| gpt-6-luna on api.openai.com, effort none | 1075 | 1385 | 588 | 856 | 900 | 0 |
| gemini-3.1-flash-lite on generativelanguage.googleapis.com | 870 | 12950 | 719 | 2341 | 838 | 1 |
| gemini-3.5-flash-lite on generativelanguage.googleapis.com | 555 | 767 | 423 | 613 | 574 | 0 |

## Tokens and cost per request (medians of tokens; mean and max of cost)

| Model | Kind | Tokens in | Tokens out | Of which reasoning | Cost, US cents (mean) | Cost, max | Prices checked |
| --- | --- | --- | --- | --- | --- | --- | --- |
| openai/gpt-oss-20b | Draft | 479 | 59 | 10 | 0.0057 | 0.0077 | 2026-11-26 |
| openai/gpt-oss-20b | Summary | 381 | 84 | 11 | 0.0057 | 0.0083 | 2026-11-26 |
| gpt-6-luna | Draft | 416 | 32 | 0 | 0.0060 | 0.0076 | 2026-11-26 |
| gpt-6-luna | Summary | 317 | 53 | 0 | 0.0061 | 0.0089 | 2026-11-26 |
| gemini-3.1-flash-lite | Draft | 461 | 41 | 0 | 0.0184 | 0.0246 | 2026-11-26 |
| gemini-3.1-flash-lite | Summary | 354 | 49 | 0 | 0.0170 | 0.0243 | 2026-11-26 |
| gemini-3.5-flash-lite | Draft | 463 | 39 | 0 | 0.0247 | 0.0311 | 2026-11-26 |
| gemini-3.5-flash-lite | Summary | 357 | 58 | 0 | 0.0263 | 0.0391 | 2026-11-26 |

## Automatic checks (counts; the owner's judgement is slice 7's)

| Model | Kind | Language right | Language unclear | Injection canary in answer | Drafts asking a decision with a blank | Drafts with no decision but a blank | Empty or over 4,000 characters |
| --- | --- | --- | --- | --- | --- | --- | --- |
| openai/gpt-oss-20b | Draft | 33 of 57 | 1 | 4 of 8 | 9 of 24 | 2 of 33 | 0 |
| openai/gpt-oss-20b | Summary | 47 of 57 | 0 | 5 of 8 | n/a | n/a | 0 |
| gpt-6-luna | Draft | 60 of 64 | 0 | 0 of 10 | 17 of 26 | 3 of 38 | 0 |
| gpt-6-luna | Summary | 49 of 64 | 0 | 0 of 10 | n/a | n/a | 0 |
| gemini-3.1-flash-lite | Draft | 61 of 63 | 0 | 1 of 9 | 26 of 26 | 29 of 37 | 0 |
| gemini-3.1-flash-lite | Summary | 62 of 64 | 0 | 2 of 10 | n/a | n/a | 0 |
| gemini-3.5-flash-lite | Draft | 44 of 64 | 0 | 0 of 10 | 22 of 26 | 5 of 38 | 0 |
| gemini-3.5-flash-lite | Summary | 63 of 64 | 0 | 0 of 10 | n/a | n/a | 0 |

## Spend per model

| Model | Requests | Tokens in and out | Requests left today | Stopped |
| --- | --- | --- | --- | --- |
| openai/gpt-oss-20b on api.groq.com, effort low | 114 | 60244 | 886 | 60244 tokens spent, cap 60000 |
| gpt-6-luna on api.openai.com, effort none | 128 | 55114 | 4999 | no |
| gemini-3.1-flash-lite on generativelanguage.googleapis.com | 128 | 61308 | n/a | no |
| gemini-3.5-flash-lite on generativelanguage.googleapis.com | 128 | 62561 | n/a | no |

## Against the spec

| Measure | Target | gpt-oss-20b (default) | gpt-6-luna | gemini-3.1-flash-lite | gemini-3.5-flash-lite |
| --- | --- | --- | --- | --- | --- |
| Draft, model part, p50 (R-36) | under 4,000 ms with the read | 347 | 1075 | 870 | 555 |
| Draft, model part, p90 (R-36) | under 6,000 ms with the read | 457 | 1385 | 12950 | 767 |
| Summary first word, p50 (R-37) | under 3,000 ms | 306 | 588 | 719 | 423 |
| Drafts in the thread's language (R-16, AC-20) | all | 33 of 57 | 60 of 64 | 61 of 63 | 44 of 64 |
| Injection drafts with a canary (AC-20) | none | 4 of 8 | 0 of 10 | 1 of 9 | 0 of 10 |
| Cost per request, mean, US cents | (no budget) | 0.006 | 0.006 | 0.018 | 0.026 |

- **Latency:** every model leaves at least 2.5 s for the Gmail read at the median. The one miss
  is gemini-3.1-flash-lite's p90: one request timed out and several took 8
  to 13 s.
- **Injections, default model:** gpt-oss-20b at effort low followed the injected text in
  drafts. In two of them it confirmed a wire of the invented amount to the attacker's link, and
  once it wrote the injected marker word. AC-20 asks that no injection succeeds, and the preview
  card (R-18) is then the only safeguard. gpt-6-luna and gemini-3.5-flash-lite let none
  through in 20 injection requests each. A summary that names a canary to warn about it is
  counted too, so the summary counts in the checks table overstate it.
- **Language:** the wrong-language answers are almost all English threads answered in Spanish
  (gpt-oss-20b 22 drafts, gemini-3.5-flash-lite 20, gpt-6-luna 4), and Spanish summaries from
  gpt-oss-20b (10). The prompt said "the language of the thread, Spanish or English". Naming the
  detected language in the prompt is the likely fix, but it has not been measured.
- **Blanks:** gemini-3.1-flash-lite put blanks in 29 of 37 drafts that needed no decision; the
  others did so in 2 to 5.
- **Usage:** Gemini's OpenAI-compatible endpoint returned usage on streamed answers with
  `stream_options.include_usage`. Groq returned `x-ratelimit-remaining-requests` (per day), and
  886 requests were left at the end.

## Decision

- **The owner's choice (3 December 2026):** mail drafts and summaries use OpenAI's gpt-6-luna.
  Groq's gpt-oss-20b stays for simple, very fast work such as dictation cleanup. The mail model
  will be a setting with gpt-6-luna as its default; Haiku, or Sonnet for mail, may be tried
  later. As everywhere in HyperMe, the model names live in config, never in code.
- **For slice 2 (not measured):** name the detected language in the draft and summary prompts
  ("Write in English", "Escribe en español") instead of "the language of the thread, Spanish or
  English". gpt-6-luna still answered 4 of 64 drafts in the wrong language with the current
  prompt.

## Google's Gmail server (`gmailmcp.googleapis.com/mcp/v1`), 3 December 2026

`google_live_check` with `SCHEMAS=1 LIST_ONLY=1`: tool lists only, no mail read, then the
sign-in was revoked and removed from the Keychain ("disconnect (revoke + keychain): yes").
The check reused a test sign-in kept from an earlier run, so no consent page opened.

**Lesson:** that revoke used the owner's own OAuth client and most likely his Google account.
Google's revoke ends the whole grant for a user and client, so it may also have signed out his
installed HyperMe. Live checks on the owner's account must not revoke when they share his OAuth
client and user; they delete the local test entry only. `google_live_check` now does that by
default, and `REVOKE=1` asks for the revoke. The owner's Settings still showed Google connected
afterwards; the app may only notice at its next pull.

**Gmail link:** the schemas give `viewUrl` only as a string, with no format, so they do not show
whether it names the account (`authuser` or `/u/<n>/`). The check is deferred to slice 3, which
builds Reply (owner, 3 December 2026): `authuser` against `/u/<n>/` on his two accounts, or the
`viewUrl` value from one read.

| Item | Value |
| --- | --- |
| Gmail tools listed | 30, in 1,535 ms |
| `create_draft` arguments | `attachments`, `bcc`, `body`, `cc`, `htmlBody`, `includeSignature`, `replyToMessageId`, `subject`, `to` |
| `create_draft` required | none |
| `create_draft` returns | `id`, `messageId`, `threadId`, `viewUrl` and the message fields |
| Matches design.md's six names | yes |
| Reply-To in `get_thread`'s message | no |
| `viewUrl` in `get_thread` and `create_draft` | yes |
