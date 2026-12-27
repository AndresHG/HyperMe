# The contract check on the real Claude Code, 23 December 2026

Spec 507, R-12, AC-58 and AC-67. The owner said yes to the run. Invented home, project, mail and secrets, a made-up key, and a
stand-in model on the same Mac: no login and no spend. macOS 26, Apple silicon, network closed but for this Mac's own.

| Measure | Result |
| --- | --- |
| Claude Code | 2.1.352, 332,306,800 bytes |
| Rows that hold | 38 of 38, in two runs, on the code of slice 6 (fingerprint 6749525233704159792; 36 of 36 on slice 5, before the rows for a refused sign-in and a reached limit) |
| First full runs, before the correction below | 34 of 35, in two runs |
| Time of a run | about 4 s |
| Addresses asked for at the check's proxy, besides the stand-in | 0 |
| Searches that followed a link they met | 0 of 8 searches |
| A read in a folder with its own `CLAUDE.md` brings that file along | no |
| Ends by itself once its host's input and output are closed | no, not within 20 s |
| Empty folders left in `/tmp/claude-<user number>` | about 12 a run, and more inside one of them |

The row that failed said a run reads the project's `CLAUDE.md` by itself. With `--restricted` it does not; the row, the fake agent
and the spec now say so. The sandbox around the check closed the user's own files and Keychain, so the check cannot say what the
program would do with them; it does look in the Keychain at each start, even with a made-up key.

## 24 December 2026: the runner that lets go

Not passed. One run on the same version, with the runner of R-72: the program was started and never ran an instruction, and the run was ended by hand
after about 6 minutes. No row was answered and no record written. The stand-in agent held 36 of 36 in the same sandbox.

This copy came from Homebrew, which leaves macOS's mark of a download on it. The system log shows that macOS put up its question about opening
the program and waited for the answer. The runs of 23 December started the same file without letting go and showed no question. Programs built on this Mac,
which carry no mark, start as before. What an answer changes was not tested here.
While the window was open the check's program was seen twice in the process list with another number, about 62 s apart: the check's limit of 60 s ended one start and
the next began. So the question held the program, not what started it. Read from process times, not tested.

**Later that day,** after the owner had pressed Open in macOS's window, the same check on the same version and runner passed 36 of 36, in about 15 seconds, in the same sandbox, and macOS
showed nothing more; the file's mark now says that the user agreed. Five rows were added to the check that day, and others since: the 43 of 27 December have not been run on the real program.

## 27 December 2026: a script that joins the check's tool server

For [the Check it button](../../specs/507-check-it/spec.md), section 7. macOS 26 on this Mac, invented text, no Claude Code. 20 starts of a script that joins its input and output to a local socket with macOS's `sh`, `cat` and `nc`: all
answered, the slowest first answer in 0.28 s; a line of 300,000 characters came through whole each time; each script ended when its input closed (the last one timed, 1 ms).
