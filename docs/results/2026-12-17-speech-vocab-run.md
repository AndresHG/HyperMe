# Speechmatics real-time: word list and two-language pack (#1020, option B)

Date: 17 December 2026. Machine: owner's Mac, home network, EU real-time endpoint.
Audio: 20 generated clips (macOS `say`; 10 Spanish, 10 English), 61.9 s in total; 4 passes, about 4.1 min.
Cost: about 0.06 USD at most, from listed prices (melia-1 0.40 USD/h; Enhanced price not verified).
Word list: Hyper and HyperMe (with sounds-like forms) plus 8 generic product names. Nothing personal.
All 80 sessions were accepted: no refusal and no warning. Real-time Enhanced takes `additional_vocab`.

| Setup | ES names | ES edits/100 chars | ES commands routed | EN names | EN edits/100 chars | EN commands routed |
|---|---|---|---|---|---|---|
| melia-1, multi (today) | 10/17 | 9.8 | 5/7 | 12/17 | 5.8 | 7/7 |
| enhanced, es + bilingual-en | 11/17 | 5.3 | 4/7 | 3/17 | 41.2 | 1/7 |
| enhanced, es + bilingual-en + word list | 15/17 | 3.9 | 6/7 | 6/17 | 38.5 | 1/7 |
| same, second time (list cached) | 15/17 | 3.9 | 6/7 | 6/17 | 39.1 | 1/7 |

Session start (StartRecognition to RecognitionStarted):
- melia-1: median 0.20 s.
- Enhanced with the word list: 1.37 s the first time, 0.32 s once the list is cached.
- Enhanced without the list: about 0.28 s.

Final text after end of audio: median 0.12 s on melia-1, 0.31 to 0.35 s on Enhanced.

Outcome: on card #1020 the owner kept melia-1 with automatic detection (17 December 2026), and
added English and Spanish language hints (option E, issue 1025).

Caveats: the voices are synthetic and the sample is 10 clips per language. Commands are counted with the router rule of #1021, which waits on PR #1022.

