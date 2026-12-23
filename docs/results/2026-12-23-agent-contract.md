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
