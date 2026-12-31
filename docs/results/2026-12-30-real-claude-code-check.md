# The real Claude Code against the contract check: 29 and 30 December 2026

GitHub-hosted Macs (macos-26, image macos26 20261215.0569.1, macOS 26.7.3), Claude Code 2.1.358. Invented logins and
data, a stand-in model, nothing spent. Issue 507. Two green runs were asked for; it took five to have them.

| Run | Result | What it says about the network |
| --- | --- | --- |
| 52644972405 | **red** | A program neither known nor excused used the network. Its records cannot be opened, so it is unexplained |
| 52648163312 | **green**, 7 of 7 | Claude Code, and what it starts, connected to this Mac only |
| 52653606835 | **red (void)** | Nothing: the recording lost 1,059 packets of 13,340 |
| 52722263988 | **red (void)** | Nothing: stopped before Claude Code was started. The made-up burst took 0.54 s, and 0.5 s was the most allowed; none of 39,235 packets was lost |
| 52727617181 | **green**, 7 of 7 | As the first green one. None of its 1,659 packets was lost, nor of the 39,049 of the burst before it (13,000 in 0.43 s) |

The six other questions held in the first three runs and in the fifth: every rule, twice; each start of the script; the
person's login kept away from the stand-in; nothing left behind; and who pays known, or the task stopped before it. The
fourth run asked none of them.

What changed between the runs: a new certificate for the sealed records after the first; a larger buffer for the
recorder after the third, with a made-up burst that must first be recorded whole (12,500 packets in 0.5 s, none lost);
two senders for that burst after the fourth, with the same limit. No rule of the check changed, and no program was added
to its list.

**The two green runs were accepted on 30 December 2026, for 0.4 only while the 22 files the check covers stay the same.**
"Any line without a name is red" was made precise after the records of the fifth run were read: any *outgoing* line
without a name. No outgoing line was without one.

## What these runs do not show

- The first red run is unexplained, and a later green run does not explain it.
- A service of macOS that works on Claude Code's behalf cannot be told apart from one that macOS started for itself. In
  the fifth run 12 such programs and GitHub's own helper used the network and were excused; each has a name, and what
  started it is known.
- Two answers that came in to macOS's name service do not say for whom they were, in both
  green runs. Their questions went out under the name service's own name.
- The burst matches the download that came with the loss over half a second, but not at its fastest: in the fastest tenth
  of a second that run recorded 4,763 packets, and the burst had 3,797. The recording judged in the fifth run never had
  more than 511 in a tenth of a second.
