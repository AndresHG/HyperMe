# Name check: "HyperMe", "Hyper" and other spoken names

Run on 10 December 2026 by a research pass in its own context, for the
[brand rethink](README.md). Every row was read or run that day. "Summary only" means a
search-engine summary was seen, not the page itself: open the page before quoting it anywhere else.

**This is not a legal trademark search.** Only the United States office was queried, through an
undocumented endpoint; the European and world databases could not be searched without a browser.
What a person must still check is listed at the end.

## Bottom line

- **"HyperMe" as a product name is nearly clear.** No app, package or live US trademark uses the
  exact name. The catches are the domains (.com, .ai, .io and .me are taken) and a month-old AI
  project called Hypermesh that lives at `hyperme.sh`.
- **"Hyper" as the spoken name is crowded and acoustically weak.** At least four dictation or
  voice products carry "Hyper" in their name, and one of them, HyperWhisper, is an open-source Mac
  dictation app. The word has four sounds; one vendor's guidance for wake words asks for six.

## 1. What else is called Hyper

### Voice, dictation and assistants (direct confusion)

| Name | What it is | Source | Confusion |
| --- | --- | --- | --- |
| HyperWhisper | Dictation app for macOS, Windows and Linux; free and open source, local or own keys, paid cloud credits. No wake word or voice commands mentioned | hyperwhisper.com (read through a mirror URL from search) | **Highest.** Same category, platform and open-source positioning |
| HyperVoice | Hotkey dictation for Windows, on-device Whisper | hypervoice.app (page title) | Direct, Windows only |
| Hyper AI Recorder & Translator | iOS voice translator and meeting transcription | App Store lookup, id 6745854796 | Direct (voice, meetings) |
| HyperAI (app) | iOS enterprise assistant | App Store lookup, id 6755624206 | Assistant |
| Xiaomi HyperOS and HyperAI | Xiaomi's system and its AI features | hyperos.mi.com (title); Xiaomi's HyperAI page (summary only) | A very large company's AI branding; not on the Mac |
| HyperWrite | Writing assistant and browser agent | hyperwriteai.com (title) | AI productivity; no voice found |
| Hyper (gethyper.ai) | An agent that runs live product demos on calls | gethyper.ai (title) | Agent, for companies |
| Hyper (voice AI for emergency lines) | Voice AI for non-emergency calls; raised $6.3M | TechCrunch, 21 July 2025 (summary only) | Voice AI, another market |

### Known to developers and Mac users, another category

| Name | What it is | Source |
| --- | --- | --- |
| Hyper (terminal) | A terminal built on web technologies; its Homebrew cask is literally `hyper` | hyper.is; formulae.brew.sh |
| `hyper` (Rust crate) | The HTTP library, about 1.25 billion downloads. HyperMe is a Rust app, so the name is in its own dependency tree | crates.io API; hyper.rs |
| Hyper key | Caps Lock remapped to all the modifiers at once; built into Raycast, common in Karabiner | manual.raycast.com/hyper-key (summary only) |
| Hyperkey | A Mac app for that key | hyperkey.app (title) |
| HYPER, HyperDrive, HyperJuice | USB-C hubs and chargers for Macs; their maker holds two live US registrations for HYPER in class 9 | hypershop.com; USPTO serials 85829543, 87568759 |
| Hyper-V, HyperCard, HyperX, Hyperliquid, Hyperbolic, Hyperbrowser, Hyperspell | Virtualisation, Apple's historic tool, gaming gear, trading, GPU cloud, agent infrastructure | their own sites |
| Hyper (hyper.com) | A data-centre equipment maker with pending US applications for HYPER in classes 9, 37 and 42 (July 2026) | hyper.com; USPTO |

The Mac App Store search for "hyper" also returns Hyper Focus, Hyper Cursor and Hyper Zones, all
in Productivity.

## 2. Is "HyperMe" free?

| Where | Result | How |
| --- | --- | --- |
| Web search | No product called HyperMe. One hit: "Hyper Me", a retail chain in Iran (summary only) | Two searches |
| Mac App Store (US) | 0 results | iTunes search API |
| iOS App Store (US) | 5 results, none named HyperMe | iTunes search API |
| Google Play | Nothing found; a weak check, the page is fuzzy | Store search page |
| GitHub user | **Taken:** `github.com/HyperME`, a personal account from 2016 | GitHub API |
| GitHub organisation | `hyperme-sh`: "Hypermesh", an AI compute project created on 2 November 2026 | GitHub API |
| npm, crates.io, PyPI, Homebrew | Free | Each registry's API |

| Domain | Status |
| --- | --- |
| hyperme.com | Taken since 2000; redirects to another site |
| hyperme.ai, hyperme.io | Taken since 2018, parked, likely one holder |
| hyperme.me | Taken since 2017, no site |
| hyperme.sh | **Live:** Hypermesh, an open-source AI project |
| hyperme.app, hyperme.dev, hyperme.co, gethyperme.com | Appear unregistered (registry lookups). No registrar was asked to confirm or price them |

| Office | Result |
| --- | --- |
| USPTO, HYPERME | No live mark. One dead application, "HYPERME!" (2001, abandoned 2002). "HYPER ME" as a phrase: none |
| USPTO, HYPER | 528 live marks contain the word. Live marks that are exactly HYPER in class 9 or 42 include a registered one for data-analysis software held by a very large software company (serial 87667004), the hub maker's, and three pending applications, one of which covers voice transmission (99178150) |
| EUIPO, WIPO, TMview | **Not searched** |

Limits: whole-word matching only, no sound-alikes, no logos, no unregistered use.

## 3. How "Hyper" does as a word to call out

| Source | What it advises |
| --- | --- |
| Picovoice, "Choosing a wake word" (picovoice.ai/docs/tips/choosing-a-wake-word) | Fewer than six sounds is not recommended; a short word works better with "Hey" or "OK" before it; pick a phrase with a variety of sounds |
| Microsoft Azure Speech, keyword guidelines (learn.microsoft.com) | Words of four to seven syllables work best; do not choose a common word; avoid words with alternative pronunciations; follow the pronunciation rules of the user's own language |
| Amazon Alexa, skill invocation names (developer.amazon.com) | One-word names are refused unless unique to the brand; easy to pronounce and phonetically distinct |

| Phrase | Syllables | Sounds | Picovoice (six or more) | Microsoft (four to seven syllables) |
| --- | --- | --- | --- | --- |
| Hyper | 2 | 4 | fails | fails |
| Hey Hyper | 3 | 6 | passes, barely | fails |
| OK Hyper | 4 | 8 | passes | passes |
| HyperMe | 3 | 6 | passes, barely | fails |

That guidance is written for always-listening wake words. HyperMe is different: the user holds a
key, and the name only has to be recognised in the transcript's first words. The advice on
length, distinct sounds and one pronunciation still applies to what a recogniser can spell
reliably.

How common the word is (Datamuse, per million English words): hyper 1.27, against echo 8.1,
pepper 6.6, computer 72.9, alexa 0.25. "Hyper" alone is rare in English text, so false starts
from the adjective are uncommon but real. Spanish "híper" is a real colloquial noun (short for
*hipermercado*; es.wiktionary.org), about 0.16 per million. The larger problem is the one
Microsoft's guidance names: one spelling, two pronunciations.

Not verified: the dictionary pages for the Spanish and English pronunciations refused automated
reading; /ˈi.peɾ/ and "jáiper" are stated from general knowledge.

## 4. Other spoken names

Checked the same way (voice and AI collisions, exact live US marks in classes 9 and 42, how common
the word is, how it sounds in Spanish, which is a judgement, not a source).

| Candidate | Collisions | In Spanish | Verdict |
| --- | --- | --- | --- |
| Hyper | Section 1 | Read "íper"; "híper" is the hypermarket | Weak: short, crowded, two pronunciations |
| Hey Hyper | None found | "jei jáiper" | The smallest fix; just reaches six sounds |
| OK Hyper | None found | "okéi jáiper"; "OK" is natural in Spanish | Best on the numbers; echoes another company's phrase |
| HyperMe (the full name) | None found | "jáiper-mi" | Distinctive, awkward before "remind me …" |
| Hype, Hypo, Hy, Pip, Pill, Kip, Me | Various | Mostly awkward | Rejected: one syllable or a common word |
| Piper | The open-source text-to-speech engine used by Home Assistant | Two pronunciations | Rejected: a known voice name |
| Juno | A local open-source Mac voice-to-text app (summary only), and two voice apps | Jota in Spanish | Rejected |
| Miko | An AI robot for children, with a live US mark | Identical | Rejected |
| Pepper | A well-known robot; a common word | "péper" | Rejected |
| Echo | One of another assistant's own wake words | "eco" is a common Spanish word | Rejected outright |

Three invented names that are said the same in both languages, three syllables and six sounds,
with no assistant found under them: **Tikori** (no live US mark in any class, no app found),
**Lumika** (a language-learning app uses it), **Kalimo** (vocabulary apps use it). They have no
link to "HyperMe", which is their cost.

## What a person must still check

1. A proper trademark search: HYPERME and HYPER in classes 9 and 42 at the European, world,
   Spanish and UK offices; sound-alikes; logos; unregistered use; and the US search again in the
   official interface.
2. Whether the registered and pending HYPER marks matter for an assistant addressed as "Hyper".
   That is a legal judgement.
3. HyperWhisper: how close an open-source Mac dictation app of that name is to HyperMe, and
   whether its maker has filed any mark.
4. Hypermesh at `hyperme.sh`: worth watching.
5. The domains, at a registrar, with prices.
6. App stores outside the United States.
7. A real test by voice: "Hyper", "Hey Hyper", "OK Hyper" and any new name, in both languages, by
   the owner and a few other people, through HyperMe's own speech provider; and how often plain
   dictation with "hyper", "híper" or "hiper-" words would start a command.
8. Every item marked "summary only".

## Round two (read on 11 December 2026)

A web read by a fresh research pass, not a legal trademark search; no trademark register was
consulted. "Read" means the page was fetched that day; "listing" means only a search listing was seen.
Logos could not be looked at, so every claim about how a logo looks is unverified.

| Concept | Name or look | Who | How close | Source | Status |
| --- | --- | --- | --- | --- | --- |
| Hummingbird | Colibri.ai | AI meeting notes and transcription; its review listing calls the profile inactive | direct | https://colibri.ai/ | read |
| Hummingbird | Hummingbird AI | a Mac AI assistant | direct | https://sourceforge.net/software/product/Hummingbird-AI/ | read; whether it is live is unverified |
| Hummingbird | Kolibri, KolibriOS | a learning platform; an operating system | far | https://learningequality.org/kolibri/ , https://en.wikipedia.org/wiki/KolibriOS | read |
| Hummingbird | a bird in profile | an old social-network bird, a programming language's bird, a mail client's | look only | none | unverified |
| Dog | Chispa | a dating app for Latino singles (2017) | far, but a large consumer brand | https://www.prnewswire.com/news-releases/match-group-and-univision-communications-inc-launch-new-free-dating-app-for-latino-singles-chispa-300573046.html | read |
| Dog | RayoAI | an Android image describer, small | adjacent | https://play.google.com/store/apps/details?id=com.rayoai | listing |
| Dog | WhisperWoof | MIT-licensed Mac dictation with a dog mascot | direct | https://h3qing.github.io/WhisperWoof | read |
| Dog | DictationDoggy | hold-a-key Mac dictation | direct | https://dictationdoggy-html.pages.dev | read; logo not seen |
| The other you | Second Me | open source, "train your AI self" | direct on the idea | https://github.com/mindverse/Second-Me | read |
| The other you | "me, but faster" | no product found using the line | none | none | one search |
| The other you | an m with two dots | not checked against registered marks | look only | none | unverified |
| Radio | Roger | a walkie-talkie messaging app (2016) | adjacent, old | https://techcrunch.com/2016/03/01/roger-brings-its-beautifully-designed-walkie-talkie-app-to-android/ | read |
| Radio | Roger Healthcare | ambient voice AI for home-health notes | adjacent | https://siliconangle.com/2026/12/03/roger-healthcare-raises-30m-to-give-home-health-workers-breathing-room/ | listing |
| Radio | Zello | push-to-talk app; its brand page names an orange | adjacent | https://zello.com/brand/ | read |
| Radio | Rabbit r1 | a pocket AI device with a push-to-talk button | adjacent | https://rabbit.tech/support/article/use-rabbit-r1 | read; its colour from a listing only |
| Radio | WalkAITalkie and similar | small push-to-talk dictation apps for the Mac | direct | https://www.producthunt.com/products/walkaitalkie | listing |

The research pass ranked the ground: the dog cleanest as a picture (no large assistant has one),
the other you free as a line, the hummingbird crowded as a name, the radio the most crowded.
The Spanish reader added what no search shows: in Spain "Rayo" is a football club and a cartoon
car, and "Chispa" also means tipsy.

## Round four (read on 11 December 2026)

One web search per name; not a trademark search.

| Concept | Name or look | What it is | Closeness | Source | State |
| --- | --- | --- | --- | --- | --- |
| Factotum | Figaro | no assistant by this name found; the search returned "Fig" and "Figu" | none found | one search | one search |
| Factotum | Figaro | a French newspaper, an old small car, a cat in an animated film | far | none | from memory, unverified |
| Genie | Genie - AI Chatbot Assistant | a chatbot app with voice chat | direct | https://apps.apple.com/us/app/id1658377526 | listing |
| Genie | Help Genie Voice | a voice agent for product support | adjacent | https://apps.apple.com/app/id6755985515 | listing |
| Genie | Genie 007 | a voice assistant extension for a browser, started with a shortcut | direct | https://chromewebstore.google.com/detail/genie-007/fhmdfbnanmbdapfchlpmbgihkpigffbe | listing |
| Genie | a blue genie | a film studio's character | look only | none | unverified |
| Visitor | Martian | a company that routes requests between language models | adjacent | https://techcrunch.com/2023/11/15/martians-tool-automatically-switches-between-llms-to-reduce-costs/ | listing |
| Visitor | a saucer with a pilot | no assistant with an alien mascot found | none found | one search | one search |
| Butler | Jarvis | "Hey JARVIS", an assistant app for phone and headset | direct | https://apps.apple.com/us/app/id6446911221 | listing |
| Butler | Jarvis | "AI Chatbot - Jarvis", which says it is inspired by the film character | direct | https://apps.apple.com/us/app/-/id6450758004 | listing |
| Butler | JARVIS | a registered mark for personal digital assistant software; owner not read | direct | https://trademarks.justia.com/862/94/jarvis-86294162.html | listing; owner unverified |
| Messenger | Hermes | an agent framework this project's own decisions name; a fashion house | direct | none | not searched |
| Voice | Echo | a very large company's voice speaker | direct | none | not searched |
| Factotum | figaro (GitHub) | a real-time voice changer for voice chat, about 1,000 stars | direct (voice) | https://github.com/MattMoony/figaro | listing, read 11 December 2026 after the owner's report |
| Factotum | figaro (GitHub) | runs fleets of coding agents across containers | direct (agents) | https://github.com/byt3bl33d3r/figaro | listing |
| Factotum | figaro (GitHub) | configuration for a web framework, about 3,700 stars; a probabilistic programming language | far | https://github.com/laserlemon/figaro , https://github.com/charles-river-analytics/figaro | listing |
| Factotum | "Figaro AI" | reported by the owner; one search did not find it | unknown | none | unverified |

The first row of this round ("no assistant by this name found") was one web search and missed the
GitHub projects above; the owner found them.

## Round six (read on 14 December 2026)

One web search and one GitHub search; not a trademark search.

| Concept | Name or look | What it is | Closeness | Source | State |
| --- | --- | --- | --- | --- | --- |
| Rocket | RocketWhisper | a menu-bar voice input app for the Mac | direct | https://mojosoftjp.github.io/rocketwhisper-mac/en/ | read |
| Rocket | Rocket (Rust) | a web framework for Rust, about 25,800 stars | direct for a Rust project | https://github.com/rwf2/Rocket | listing |
| Rocket | Rocket.Chat | an open-source chat platform, about 46,600 stars | adjacent | https://github.com/RocketChat/Rocket.Chat | listing |
| Rocket | the rocket emoji | used as decoration in many project descriptions (two of the top eight results for "rocket" on GitHub) | look only | the same GitHub search | listing |
| Rocket | a rocket as an icon | many launch, deploy and startup products | look only | none | unverified |
