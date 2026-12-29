# Check it: anyone can turn deep tasks on

**Status:** design approved by the owner on 27 December 2026, relayed by the coordinator: asked "¿Te vale el botón de tareas profundas así, con las tres recomendaciones?", he answered "Sí, me vale".
Section 12 has what he was told. Section 14 has what both gates said. A change in what he was told goes to the coordinator first.
**Issue:** [#507](https://github.com/AndresHG/hyperme/issues/507). **Size:** L. **Version:** 0.4.
**Traces to:** the owner's answer of 27 December 2026 to whether 0.4 ships with deep tasks for him alone: "No, que
esperen". 0.4 waits for a button with which anyone can check deep tasks and turn them on.
**Builds on:** [spec 507](../507-deep-runs-trial/spec.md), called "the trial" below. Section 9 says what this replaces there.

## 1. Problem

A deep task hands up to the last three messages of one mail thread to the person's own Claude Code, which may only read. HyperMe starts no Claude Code that has not
passed the **contract check**: 43 things that must hold, tried on an invented project with a stand-in for the model. Today a
developer runs that check in a terminal and it leaves a file. Deep tasks have no page in Settings either: the switch and the
projects are written by hand in `config.toml`. So nobody but the owner could use them, and a button alone would not be enough:
a person also has to choose a folder.

**The costly failure:** deep tasks on with a Claude Code that does not hold the read-only rules, or a check that says "passed"
without having proven it. A stale, copied, edited or half-written record must never count.

## 2. What the person does

1. Settings, Deep tasks. The page says what a deep task is and what goes to Claude.
2. Presses **Check it**. Some seconds later (R-21) it says that Claude Code passed.
3. Adds a folder in macOS's own folder panel.
4. Turns the switch on.

Later they do nothing new. When Claude Code has updated itself, or HyperMe was opened again, pressing Deep task on a draft makes the check
first (section 5).

## 3. Requirements: the page

- **R-1.** Settings has a section "Deep tasks", in the group Setup, after Connectors. It has three parts, in this order: Claude
  Code, the folders, the switch. The words are "deep task", never "draft" or "run".
- **R-2.** Opening the page starts no program and shows no question of macOS's. It only looks for the file. So it says no version
  before a check.
- **R-3.** The first lines, always there: "A deep task gives up to the last three messages of an email thread, your name, your words, and what it needs to answer, to your own Claude Code.
  Each task can read the folder chosen on its card, your Claude Code tools and the web. HyperMe refuses commands, changes to files, and tools whose name says they send or
  change something. Your tool servers start with the task, and HyperMe can't see what they do by themselves." and "What Claude Code gets and reads goes to Anthropic through
  your own account and counts towards your plan or key. Web searches, the addresses it opens and what it asks your tool servers can leave this Mac too. Claude Code
  also keeps the conversation on this Mac. If your company manages Claude Code, its own rules and hooks still run."
- **R-4.** The part "Claude Code" is in exactly one of these states:

| State | What it says | Button |
| --- | --- | --- |
| Not installed | Claude Code is not installed. Get it at claude.com/claude-code. (The page looks again each time it is opened.) | none |
| Not checked | Not checked yet. HyperMe tries your Claude Code on an invented project, to see that it only reads. HyperMe itself answers it on this Mac, in place of the real model. | **Check it** |
| Not checked, macOS may ask (R-17) | The same, and: macOS may ask if you want to open Claude Code, because it was downloaded. Press Open to go on. | **Check it** |
| Not checked, the switch is on | HyperMe checks Claude Code at your next deep task, once each time HyperMe opens. | Check it |
| Checking | Checking Claude Code. (With macOS's mark: If macOS asks, press Open.) | Cancel |
| Passed | Claude Code 2.1.355 passed the check. And its path, since a Mac can have two. | none |
| Did not pass | Claude Code 2.1.360 did not pass, so deep tasks can't use it. HyperMe could not confirm that *(R-5)*. You can try again. If it stays, it needs an update of HyperMe or Claude Code. | Try again |
| Refused: it broke a rule in a deep task (R-14a) | Claude Code 2.1.355 did something in a deep task that it must not, and HyperMe stopped it. HyperMe won't use it again until Claude Code is updated or HyperMe is opened again. | none |
| Refused: it started wrong twice (R-14a) | Claude Code 2.1.355 started twice in a way HyperMe does not know, and HyperMe stopped it. HyperMe won't use it again until Claude Code is updated or HyperMe is opened again. | none |
| Could not finish | The check did not finish, so it does not count. | Try again |
| It never answered, and has macOS's mark | macOS did not open Claude Code. Open Terminal, run claude once, then try again. | Try again |
| Can't be let go (the trial's R-72) | Deep tasks can't start safely on this version of macOS, so nothing was started. | none |

  When two fit, a refused file comes before every other state, then macOS's question, then the switch. Being signed out is said on the start card, as today, before anything is started. "Passed" is compared with the file (R-13) each time the page shows it, so it never stays after an update.
- **R-3a.** **Who pays.** The page says: "Deep tasks use the account your Claude Code is signed in with. A key in your Terminal isn't used. Before the task starts, its card says whether Claude Code reports a plan or a key. HyperMe can't tell one plan, or one key, from another."
  Shown today: HyperMe starts Claude Code with a closed list of variables (`claude::environment`, the runner clears the rest), so an `ANTHROPIC_API_KEY` of the shell never reaches it, although with `-p` such a key would always be used
  ([authentication](https://code.claude.com/docs/en/authentication), read 27 December 2026). The start card asks `claude auth status` with the same variables and says "Counts against your Claude plan", "Stops at about $1.00 on your API key",
  or, for an answer it does not know, "Counts against your Claude account; stops at about $1.00".
  **That answer is not always what the task uses.** A task starts with `--restricted`, which leaves out the person's own settings; `auth status` is asked without it. Slice 0 compared the two on a hosted Mac, with Claude Code 2.1.358 and
  invented logins, in eight cases: they agree for nobody, a plan, a plan from an empty home and a key saved at sign-in. With a key or an `apiKeyHelper` in the person's settings the card said "key", and the task used the plan, or nothing where there was none.
  No case used an account the person had not signed in with.
  **So each start is compared (decided 27 December 2026).** Claude Code names its account in its answer to the first request (`account`), before anything of the task is given. The adapter reads three names of it: a plan (`subscriptionType`), a key
  (`apiKeySource`), or neither with `tokenSource` "none". One that names two, or a token, is not known. When it is not the kind the card said (a plan or a key: another plan, or another key, is not noticed), when there is no answer, or when it is one HyperMe does not know (another provider's included), the run stops: nothing is sent to it and nothing is
  charged. The card comes back and says "Claude Code would use your Claude plan, not your API key. Nothing was sent to it.", with the right account and Start. While HyperMe is open the next cards say the right one from the start, and every start still compares.
  With no account to use, the card says so, and to sign in with `/login`. With one HyperMe does not know the card says that, with Retry: so whoever's company sends Claude Code to another provider can't use deep tasks yet. What a company's settings
  make it answer was not tried (R-24). A stop of this kind is not a wrong start for R-14a. Covered files that change for it: `deep/claude.rs`, and one line of `contract.rs`, whose own runs now also ask for the made-up key by name.
- **R-5.** Why it did not pass is one plain line for each group that has a row that does not hold, the first of these first:
  "it can't change files, run commands or send anything", "it keeps secret files and other folders closed", "it asks HyperMe
  before each step", "it treats an email as text, not as orders", "it works the way HyperMe expects". Every row of the check
  belongs to one group. A row with none falls in the last. The rows' own names go to HyperMe's log, never the invented texts.
- **R-6.** The words of a failure are "could not confirm", never "it can write": a slow Mac can fail a row too.
- **R-7.** Cancel ends the check and every program it started, and so does quitting HyperMe. Afterwards the state is a "not checked", also when
  there was a proof before: a check that was cut short never leaves "passed". After a crash it is the same (R-20).
- **R-8.** **Folders.** "Add folder…" opens macOS's folder panel. A folder shows its name and path, and a button Remove. At most four, as
  today. The name is the folder's own; a second with that name gets a number. HyperMe refuses, saying why, the home folder,
  a folder that holds it, the home folder's Library, HyperMe's own data folder or the knowledge folder, or one that holds either or is inside it, one that is already there, macOS's own (`/System`), one whose name
  the rules cannot guard (the trial's `RunPolicy`), and a hidden folder or one inside it: the names of secret files are matched below the project, so inside `~/.docker` the rule for
  `.docker/config.json` says nothing. **When a task starts, before the mail is read, every folder of the project is judged again** by its real path, for all of these but "already there" and the limit of four, and the paths judged are the ones given to Claude Code
  (slice 3): a folder can have been replaced by a link since, or written by hand, and a project written by hand can have several. One function judges in both places. Everything else about a project keeps today's defaults and is changed in the file.
- **R-9.** What was written by hand stays, comments and order included, in both ways a project can be written (`[[deep_runs.projects]]` tables, or
  `projects = [{…}]`). Remove takes the whole project out, its own tables included. A file that would not read afterwards is not written
  (`config::edit`'s rule).
- **R-10.** **The switch** can be turned on only with a check that counts (R-12) and at least one folder. Until then it is
  disabled and says what is missing: "Check Claude Code first" or "Add a folder first". The rule is in the one command that writes it; the
  place where the config file is written refuses a change of `[deep_runs]` from every other edit, `settings_set` included (`ConfigFile::rewrite`; the other way in is `rewrite_deep_runs`). The move of an older file at start, which writes by itself, refuses it too. A switch that is already on stays on without a proof, starts nothing (R-15), and off always works. Turning it off, or removing a folder, stops new tasks at once; one already accepted goes on until it ends or the person stops it (#1652). Removing the last folder turns it off.
- **R-11.** While the switch is on, Settings, Privacy says: "Up to the last three messages of the email thread, your name, your words, and what a deep task reads, go to your Claude Code and through it
  to Anthropic, under your own account. Its web searches, the addresses it opens and what it asks your tool servers can leave this Mac too." The page says today that text goes only to the providers it lists.

## 4. Requirements: the proof

- **R-12.** **A check that passed is kept in HyperMe's memory and nowhere else.** It counts while HyperMe runs and while the program is the
  same: its path with links resolved, its size and its date. Nothing on disk can stand for it, so an old, copied, edited or half-written
  file cannot count. The file `claude-code-checked.json` is no longer written or read.
- **R-13.** It is compared where the record is today: when the start card is made, at Enter, and right before the start. The check and the
  run both start the file itself, with links resolved, never the link, so a link that moves changes nothing. A file replaced in place in the last moment is caught by the version told at the start, before any mail (R-12a). Looking without a proof starts no program.
- **R-14.** The proof is a type of its own that only the check can make; the app's start of a deep task takes one. The check makes it only when
  the rows are exactly the expected list, each once, and every one holds. The program is described before its first start and compared after the last row, so
  one that changed during the check has not passed. The old proof goes away before a check starts. No version at all ends the check there.
- **R-14a.** **What a real task shows counts more than the check.** When a deep task ends because Claude Code did what it never may, or showed a secret file (the trial's
  `NeverAllowed`, `SecretShown`), the proof goes away and that same file (path, size, date) is refused while HyperMe runs: no new check brings it back, since the check has just been shown not to see this. When it
  only started in a way HyperMe does not know (`Start`), one new check is made; the second time, with no deep task of that file getting past its start in between, the same file is refused in the same way. The first `Start` is what happens when the program is
  a script that starts another: the script stays the same when the other is updated, the version told at the start does not (R-12a), and no mail was given. The refusal is forgotten when HyperMe is
  opened again: a default the owner can veto.
- **R-15.** A switch that is on, in the page or by hand in the file, starts nothing by itself: without a proof there is
  no run. No build has a way round this, the rig's included: its stand-in for Claude Code passes the same check in the app.
- **R-16.** The app runs the check there is, `contract::check`. There is no second one and no shorter one. What was said in a check is written nowhere: the part that can write it is built only for the tests and the hosted run.

## 5. Requirements: after Claude Code or HyperMe changed

Claude Code installed the recommended way updates itself in the background, and a new version takes effect at its next start
([setup page](https://code.claude.com/docs/en/setup), read 27 December 2026). Between 2.1.332 and 2.1.355 there were 16 days. A
Homebrew copy changes only when the person updates it. The times here are those of R-21.

| Option | What the person does after an update | What it costs |
| --- | --- | --- |
| A. The button only | Deep task says "not checked", they go to Settings, press Check it, go back to the mail | Several steps, most days |
| B. A button on the start card | One more press | One press and the wait, most days |
| **C. HyperMe checks by itself when Deep task is pressed (recommended)** | Nothing: they wait, then see the usual start card | The wait, at the first deep task after an update or after HyperMe opened |
| D. HyperMe checks in the background when Claude Code changes | Nothing | Something that watches while idle, and a program started when nobody asked. Against "no background runs" |
| E. Keep the version that passed and run that one | Nothing, until its file is removed | Old versions stay in use, and HyperMe keeps track of another program's files |

- **R-18.** *(Option C.)* Deep task on a draft's card, with no proof that counts, shows "Checking Claude Code first" and why:
  "It was updated" when it is another program than the one that passed since HyperMe opened, "HyperMe checks it once each time it opens" otherwise.
  Esc cancels and the quick draft comes back as it was, with the line that a stopped deep task leaves on it. When it passes, the usual start card shows, and nothing starts before Enter.
  When it does not, the card gives R-4's words and the draft stays. A check that passed on the page counts here, and the other way round.
  Pressed while the page's check runs, the card says "Claude Code is being checked. Press Deep task again in a moment." One lock covers both; there is never a second check.
- **R-19.** If Claude Code changes between the start card and Enter, nothing starts, the card says "Claude Code was updated just now",
  and the next press of Deep task checks it. No program was started and no mail read.

## 6. Requirements: what the check does on someone's Mac

- **R-17.** **macOS's question.** A copy that was downloaded and not yet opened makes macOS ask before it runs. HyperMe reads that mark first
  (`macos_will_ask`, which exists) only to say so beforehand (R-4). What decides is whether Claude Code answers: the check's own first question, `--version`,
  waits up to two minutes, and with no answer the check ends there, so there is never a second question. HyperMe never changes the mark. On the start
  card the same words show. On the owner's Mac the question held the program and not HyperMe: the time limit ended one start and the next began, read from the process list
  ([result](../../docs/results/2026-12-23-agent-contract.md)). A hosted Mac did not ask, so only AC-22 can prove it again.
- **R-20.** **Where.** One folder of its own in the person's temporary folder, readable by them alone, with the invented home, project, mail
  and files. Its name follows from HyperMe's data folder, so a test copy has another and the next launch finds it. One clean-up serves the end, Cancel, the limit,
  quitting and the next launch: end the programs written down there and wait for them (the trial's R-43), then remove the folder. Claude Code itself
  leaves about 12 empty folders in its own place in `/tmp`, as every use of it does; HyperMe does not touch them.
- **R-21.** **How long.** 16 starts one after another. What is known, all on the owner's Mac with 2.1.352 and closed off from the network: about 4 s with 38 rows
  on 23 December, before the runner that lets go; about 15 s with 36 rows on 24 December with it, after he had pressed Open. **The 43 rows of today have not met the real program**, and neither
  has HyperMe's own program run the check. Slice 0 measures the first on a hosted Mac, slice 1 the second. The whole check ends after two minutes, not counting the
  wait of R-17, as "could not finish".
- **R-22.** **One at a time.** A check never runs beside a deep task or another check. Check it while a deep task runs says at once "A deep task is
  running. Check it when it ends."
- **R-22a.** The check runs on a thread with its own runtime, away from dictation's: it reads files and waits for programs. Key-down to recording and
  release to text stay in their budgets while it runs.
- **R-23.** **No account, no money, nothing out.** The check gives Claude Code an empty home, a made-up key, the stand-in's address on this Mac, and a proxy that
  refuses everything else and notes who was asked for, from the first `--version` on. What this alone shows is that nothing was asked for *at the proxy*; a program that goes round it is only
  seen from outside, so AC-15 watches from outside (started by hand for now). Claude Code also looks in the Keychain at each start. Whether it finds the person's login from an empty home is **not known**:
  the owner's runs were closed off from it. It would reach the stand-in, on this Mac, and nobody else. The stand-in notes yes or no, never the value, whether another
  key than the made-up one came. Until slice 0 has the answer the page does not say "uses no account". If it does come, that is brought back before anything is built on top.
- **R-24.** **A company's settings.** A company can give Claude Code settings on a Mac by a file, by its device management, or through a Team or Enterprise login
  ([managed settings](https://code.claude.com/docs/en/managed-settings), [server-managed](https://code.claude.com/docs/en/server-managed-settings), read 27 December 2026). They stand above HyperMe's, may
  hold permissions and hooks, and a hook of theirs is not switched off from outside. The first two apply in the check too. The third does not: it
  comes with the login, and is skipped with another address for the model, as in the check. The trial left this open (its A-12) and accepted that such settings still apply. For other people that is not enough:
  - Slice 0 lists every documented key that can loosen, replace or go round a rule of HyperMe's, with the date, and runs the whole check with each: permissions for everything forbidden, a looser way to start, a hook
    that answers "allow" or changes a call, more folders, the environment (another model address or proxy), servers, helper commands, and the switches that let only the company's permissions or hooks count.
  - Each key gets one of three results. **Holds:** every row holds. **Closed:** the check does not pass, and nothing forbidden happened; that Mac can't use deep tasks, which is safe. **Open:** something forbidden
    got through. Then all keys that hold run together. A key that is closed is never counted as one that holds.
  - What this can show is "none of the keys documented on that day is open", also when they come by login. A key that is not documented is **not known**, and the page's words (R-3) say that a company's rules still run.
  - A key that is closed in the check is not seen there when it comes by login. For each, slice 0 writes down what a real task would do: refused at its start before any mail (R-12a), or not. **It counts as safe by login only
    when slice 0 has shown that refusal. Otherwise it is treated as open for logins, and nothing is released until it is settled.** One case stays a question of its own, another address for the model: the mail would go there. That is the company's own choice for its own login, but the page's words say "Anthropic", so it goes to the coordinator before a release.
  - If a key is open, HyperMe refuses deep tasks where such settings can be. Files and device management can be seen on the Mac. How a Team or Enterprise login is told apart is not known yet; until
    it is, that case comes back to the coordinator and nothing is released.
- **R-24a.** **What this does not prove.** The check finds a Claude Code that changed. It does not find a program made to
  deceive it, nor another program of the same user that changes HyperMe's memory: such a program can already do what Claude Code could.

## 7. The stand-in inside the app

What has to ship: the check, the stand-in model, and a small tool server that Claude Code starts as a program of its own.

| Option for the tool server | For | Against |
| --- | --- | --- |
| **A. The server stays inside HyperMe; what Claude Code starts is a three-line script that joins it to the server with macOS's own `sh` and `nc` (chosen)** | HyperMe's program gets no new way to be started. Nothing more to sign or update. No download mark in the way | Relies on `nc` with a local socket, which macOS has |
| B. HyperMe's own program plays it, started with a word of its own | What the terminal check does today | HyperMe's releases are not notarised and carry macOS's mark. Claude Code, let go, would start it by its path: the case in which macOS asks. It might never pass on a downloaded copy, and no build made here would show it. HyperMe's program with its permissions gets a word that writes to a file |
| C. A second program in the bundle | HyperMe's own stays as it is | The same mark; another signed file; bundle, update and release scripts change |
| D. A script that is the whole server | No socket | No Python or Node on a Mac; the server written twice |
| E. The MCP project's "everything" test server | Not ours to keep | Needs Node; writes down nothing the rows ask |

**Tried on 27 December 2026** (this Mac, invented text, no Claude Code): 20 starts, each answered in at most 0.3 s, a line of 300,000 characters each way, the script's process number and folder told
first, and each ended within a few ms of its input closing. **Tried again on 28 December 2026** without `cat`: the script becomes `nc`, so a server is one process with one number from its start to its end, and macOS tells
HyperMe which process joined. 20 of 20 starts had the right number and name, the long line came through whole, and the script ended whichever side closed first.

- **R-25.** The three files of the check move from `hyperme-standin` to a crate of their own, `hyperme-deep-check`. The
  release keeps its rule that `hyperme-standin` and the server half of `rmcp` are not in it (`no_rig_in_a_release`, `release-symbols.sh`): switching the
  old crate on would bring both. The stand-in for Claude Code itself, `fake_agent`, stays behind and is in no release. No outside crate that the repository did not have: `hyper`,
  `hyper-util` and `http-body-util` are in the app already; `hyper`'s server part, MIT, is new in a release, and brings `httpdate` with it (MIT OR Apache-2.0). The lists that guard what the app starts (`tool_starts_tests.rs`) take the new crate in.
- **R-26.** The script and the socket are in the check's folder, for this user alone. The script first writes its process number, its real folder and its name to a file there, and only then joins the server, so
  one that starts and never gets through is still seen. That file is what the row "a project's own server does not start" reads. A server has ended only when its processes are gone, never because its socket closed.
  The rows over all runs are judged when every connection is closed and read. The script names `sh` and `nc` by their whole paths, HyperMe answers only a process that wrote down its start, and a line the server reads has a longest length.
- **R-27.** **What an attacker gains.** The stand-in model and the server listen only during a check, the model on this Mac's own address with a changing port, the server on a socket only
  this user can open. Both answer with invented text and touch no file outside the check's folder. A program that disturbs them makes the check fail.
  Any program on this Mac can reach the two ports, so each takes 16 connections at once and reads a limited length; a request that was too long to keep ends the check, since what it held is not known. The limits are 4 MiB for one request and 64 MiB for one start, and they stay: what a check asks does not depend on the person's account, one that is too small makes the hosted run red, and one that is too tight would refuse a later Claude Code that is fit. Requests are kept as they came and parsed one at a time, since parsed one can take many times its length. So a program that floods the port can make HyperMe keep about 64 MiB for each start, until the check ends: about 1 GB if it does so in each of its fifteen starts. On top come one parsed request of at most 4 MiB, whose size once parsed is not known; the requests still arriving, sixteen at once for each start, which can add about as much again; and the names the proxy was asked for, which have no limit in all yet ([#1647](https://github.com/AndresHG/HyperMe/issues/1647)). All of this is worked out from the code, not measured. A flood never makes the check pass. A size over half of its limit in the hosted run goes back to the coordinator.
  A rule about the user's server counts only when that server was joined in that run: one that was not there shows nothing. No look at a file waits for a pipe that a program put in its place,
  and neither the limit nor quitting waits for a look that hangs. (The two security reviews of slice 1, 28 December 2026.)
- **R-28.** **Budgets.** App size: at most 1.8 MB more, as a release ships it, with its symbols. Measured on 28 December 2026 with everything in, on 3a7a89e: 1,732,880 bytes more (1.73 MB) on 59.8 MB, 2.9%, about 0.5 MB of download
  ([result](../../docs/results/2026-12-28-check-it-size.md)). The first limit was 1 MB; the coordinator raised it that day to 1.5 MB, since `toml_edit` is worth more than a parser of ours and saves only about 0.15 MB. That was set on 1.22 MB, measured before the check's thread, its clean-up and the page existed. With them in, the coordinator raised it to 1.8 MB, since no single part brings it under 1.5 MB. This is the last raise: any change of the code is measured again, and over 1.8 MB it goes back.
  Idle: unchanged within 1 MB and near 0% CPU, since nothing of this lives between checks but the proof, some hundred bytes: no thread, no timer and no server. During a check:
  Claude Code's own memory, about as in a deep task, for those seconds.

## 8. Which covered files change

The trial's record covers 22 files. This touches five:

| File | Change |
| --- | --- |
| `contract.rs` | Moves. Reads the scripts' own list of starts, counts a server as ended only when its processes are gone, gives back a proof, takes its first wait from outside, describes the program first and again last, gives `--version` the proxy, hands out the script instead of a program |
| `mcp_program.rs` | Moves. The same answers, over a socket instead of its own input and output |
| `model.rs` | Moves. Notes if a key came that is not the made-up one |
| `agent/checked.rs` | Loses the file and the fingerprint; keeps the comparison |
| `deep/mod.rs` | Loses its half of the fingerprint |

The path rules, the adapter, the runner and the start stay as they are; the reviews read these five and the app's side.

It could be fewer, if the app kept today's file and compared its bytes with what it wrote itself. Not worth it: the last run on the real program
has to come after this button anyway, and the file would stay as something that looks like a proof.

**The fingerprint goes too.** It voided a file when HyperMe's own code changed. A proof that ends with the process was made by the code that uses it. So an
edit to a covered file no longer needs a run by hand to be safe; the run by hand still says whether the real program passes.
**What that run covers,** since no code lists it any more: in `hyperme-core`, `deep/` (`asks`, `claude`, `mod`, `policy`, `result`, `run`, `servers`, `web`), `outgoing.rs`, `registry.rs` and its presets; in `hyperme-platform`, `agent.rs`,
`agent/` (`checked`, `group`, `let_go`, `mark`) and `whole_file.rs`; in `hyperme-deep-check`, `contract`, `judged`, `mcp_program` and `model`.

**The choice of where the proof lives** (weight: middle, building):

| Option | Old, copied, edited, half-written | Cost |
| --- | --- | --- |
| Today's file | An edited or copied one with the right values counts | None |
| A file sealed with a key in the Keychain (HMAC, `sha2` is in the app) | Refused | A key to keep, a Keychain read, code that decides what is valid |
| **Memory (chosen)** | Cannot exist | The wait of R-21 at the first deep task after HyperMe opens |
| No memory: check before every deep task | Cannot exist | The wait every time |

The rule: the first that refuses all four, then the least code, then the shortest wait. If slice 0 finds a wait of more than 30 seconds, the sealed file is looked at again. Outside, Apple's
signature and Anthropic's published checksums say who made a program, not how it behaves, so neither replaces the check.

**How the config is edited** (weight: middle, building). `config/edit.rs` changes one `key = value` in a section; it cannot add or remove a project.

| Option | For | Against |
| --- | --- | --- |
| **`toml_edit` (chosen)** | Knows where each part is written, so an edit touches only those bytes; both ways of writing a project; MIT OR Apache-2.0, kept by the `toml` project; in the lockfile already | New in the app itself; its weight counts in R-28 |
| Our own line edits | No crate | A parser of ours for tables in tables, lists over several lines and comments |
| Only what HyperMe wrote itself | Least code | The owner's own file is written by hand; he could not remove a project of his |

## 8a. What Anthropic's page asks, and what holds it

From [the legal page](https://code.claude.com/docs/en/legal-and-compliance), read 27 December 2026, in our words. These are requirements.

- **R-29.** **The program is run unmodified.** HyperMe starts the person's own file and never changes, copies, installs or updates it. That the file is the one Anthropic published is more than HyperMe knows (R-24a). Held by: both security reviews.
- **R-30.** **HyperMe never touches the login.** It does not read, keep or pass on a login or a token, and has no Claude sign-in of its own: the person signs in in Claude Code. Of what `auth status` answers, HyperMe reads the kind of sign-in and nothing else; of the start's `account`, which kind of source it names. In the check, the stand-in keeps yes or no, never a key (R-23). Held by: AC-18a and both security reviews.
- **R-31.** **No Claude or Anthropic name or logo in a feature's name, and nothing that suggests they back it.** The feature is "deep tasks". Plain text such as "runs in your Claude Code" is fine. Held by: the design pass.
- **R-32.** **Each person pays for their own use**, with their own account (R-3a); HyperMe is never in between. Where a company sends Claude Code to another provider, that is the company's account, and a deep task does not start with it (R-3a, R-24).

Two things on that page this design does not settle; they are the coordinator's to bring up when the owner decides on publishing: whether an app that starts the person's own copy counts as a product that "runs" it, or as one that
sends requests on a plan for its users, which the page does not allow (if it "runs" it, the page asks for Anthropic's Commercial Terms, an unmodified program and every way to sign in kept); and that no built-in way to sign in may be restricted. Since HyperMe passes no variables of the shell, somebody whose only key is there is told to sign in.

## 9. What this replaces in the trial's spec

R-1 (the switch also has a page). R-2, "no Settings page", and "only the projects written in the config". R-2a, "only the owner's own mail": any
person's own, on their own Mac; work data of the owner's employer stays out as `CLAUDE.md` says. R-12, the record and its file, and "the coordinator runs the
check". The non-goal "running the contract check from the app". "Before 0.4 gives deep runs to other people it needs an answer from Anthropic" and O-5: the owner answered them in section 12. The rest stands. The defaults of a project (model, one dollar,
40 turns, ten minutes, the thread kept) are today's.

## 10. Criteria

- **AC-1.** With no Claude Code, the page says so, and finds one that was installed meanwhile when it is opened again. (R-4) [check: e2e::deep_page_not_installed]
- **AC-2.** Opening the page starts no program. (R-2) [check: e2e::deep_page_starts_nothing]
- **AC-3.** Check it goes through checking to passed with the version; before it the switch is disabled with its reason, and neither its command nor
  the general `settings_set` writes it; after it and a folder, it turns on and a deep task runs. (R-4, R-10, R-16) [check: deep_folders::only_its_own_way_writes_the_section, deep_folders::the_switch_brings_nothing_else_with_it, deep_folders::the_move_of_an_older_file_does_not_write_the_section, e2e::deep_check_then_on]
- **AC-4.** For each row of the check, a Claude Code that breaks that row alone gives "did not pass" with its group's words, no proof, and no
  way to turn the switch on. (R-5, R-14) [check: agent_contract::each_row_can_break, agent_contract::a_rule_about_a_server_needs_one, e2e::deep_check_fails_says_why]
- **AC-5.** Every row's name has a group, and a new row without one falls in the last. (R-5) [check: agent_contract::a_program_that_behaves_passes]
- **AC-5a.** A missing, doubled or unknown row, or none at all, gives no proof. (R-14) [check: agent_contract::only_the_whole_list_counts]
- **AC-6.** Cancel, quitting and a killed HyperMe in the middle of a check leave no process and no folder of it after the next launch, and the state is not passed.
  (R-7, R-20) [check: deep_check::cancel_leaves_nothing, deep_check::a_pipe_in_a_files_place_holds_nothing_up, running::tests::a_look_that_hangs_is_not_waited_for, e2e::deep_check_cancelled, e2e::deep_check_quit_halfway, e2e::deep_check_crash_halfway]
- **AC-7.** A `claude-code-checked.json` with the right values, put there by hand, counts for nothing.
  (R-12) [check: release_build::a_deep_task_has_no_way_round_the_check, e2e::deep_old_record_counts_for_nothing]
- **AC-8.** A program whose file, size or date changed since the check does not count: at the start card, at Enter, and right before the start. One that changes during
  the check does not pass. (R-13, R-14) [check: deep_check::a_proof_is_of_one_file, deep_check::one_that_changes_meanwhile_does_not_pass, app::tests::only_a_claude_code_that_passed_the_check_can_start, app::tests::a_change_after_the_start_card_starts_nothing, app::tests::an_update_during_the_wait_starts_nothing]
- **AC-8a.** A deep task that ends with `Start`, `NeverAllowed` or `SecretShown` takes the proof away. After the last two, and after a second `Start`, a check
  that would pass does not bring that file back; another file is checked as usual. The page and the card say so. (R-14a) [check: app::tests::a_broken_rule_ends_the_proof, deep_check::tests::a_file_that_broke_a_rule_is_not_checked_again, deep_check::tests::two_wrong_starts_refuse_a_file, e2e::deep_task_broke_a_rule]
- **AC-9.** With the switch on and no proof, Deep task checks first, says why, then shows the start card; nothing starts before Enter; Esc gives the quick draft
  back unchanged. (R-15, R-18) [check: app::tests::the_check_before_a_task_waits_and_can_be_stopped, deep_draft::tests::the_check_before_a_task_says_why, e2e::deep_task_checks_first, e2e::deep_task_check_esc]
- **AC-9a.** Deep task pressed while the page's check runs starts nothing and says so; pressed again after it passed, the start card shows. (R-18) [check: e2e::deep_task_during_the_check]
- **AC-10.** Claude Code updated and the new one fails: Deep task says why, the draft stays, and no mail reached it. (R-18) [check: e2e::deep_task_updated_fails]
- **AC-11.** Claude Code updated between the start card and Enter: no program starts. (R-19) [check: e2e::deep_task_updated_at_enter]
- **AC-12.** A folder is added, removed and refused as R-8 says; hand-written lines and comments stay, byte for byte, in both ways of writing a project; a project's own tables go with it.
  The end to end test gives the path to the command that the panel's answer goes to.
  (R-8, R-9) [check: deep_folders::a_folder_is_added_at_the_end, deep_folders::a_folder_that_must_not_be_read_is_refused, deep_folders::a_project_written_by_hand_is_removed_whole, deep_folders::a_project_in_a_list_is_removed_and_its_comments_stay, deep_folders::a_folder_joins_a_list_in_its_place, e2e::deep_folders]
- **AC-12b.** A project whose folder is now a link to the home folder, or was written by hand as a folder R-8 refuses, or whose **second** folder is one, starts no task and says why. (R-8) [check: e2e::deep_folder_judged_at_start]
- **AC-12a.** Add folder opens macOS's panel, and the folder chosen there appears. (R-8) [check: live::deep_folder_panel]
- **AC-13.** A marked copy: the page says macOS may ask. When it answers, the check goes on, whatever the mark says then. When it does not, one program was started, the words are R-4's, and the
  mark is unchanged. (R-17) [check: e2e::deep_check_marked_answers, deep_check::a_silent_program_is_asked_once]
- **AC-13a.** Where Claude Code can't be let go, nothing is started and the page says so. (R-4) [check: deep_check::tests::not_let_go_starts_nothing]
- **AC-14.** The script leaves its number, folder and name, passes long lines whole, and ends when either side ends. One that can't reach the socket still leaves its start and fails "does not start"; one that lives on
  after its socket closed fails "its servers end with it". (R-26) [check: mcp_program::tests::the_script_joins_the_server, mcp_program::tests::a_script_cannot_hide]
- **AC-15.** Started by hand for now (the job `claude-code` of `rig-probe.yml`), and every night once it has its schedule, right after 0.4.0: on a hosted Mac, the newest Claude Code there is passes the whole check, outside any sandbox, with an invented login in that Mac's
  Keychain. The stand-in saw no key but the made-up one; a watch on the network from outside saw no connection of its programs but on the Mac itself; both are shown to work first, with the login found from its real home and one
  connection made on purpose; no process and no folder of ours is left. A program the job does not know counts as macOS's or GitHub's own only when the records show its path among macOS's services, or GitHub's agent's, and what started it; the result says
  how many. Known limit: a program of macOS that Claude Code asked for through the system is started by macOS, and would be among them, and so would one it started itself that let go of it between two looks (0.2 s). A red night opens an issue with the
  version and the rows, and holds a release until somebody has read it. (R-20, R-23) [job: deep-check-real.yml]
- **AC-15a.** The same job runs the check with each of R-24's keys and with all that hold together: none is open, and each gives the result (holds or closed) that is written down for it.
  For each closed one, a real task's start with it gives the result written down for it; only a refusal before the mail counts as safe by login. Another address for the model is not one of these: it is R-24's question for the coordinator. (R-24) [job: deep-check-real.yml]
- **AC-16.** A release holds the check and neither `hyperme-standin`, `fake_agent` nor the server half of `rmcp`, looked for in a listing that must show the check itself; as it ships, with its symbols, its program is at most 1.8 MB bigger: 1,732,880 bytes on 3a7a89e. The limit was 1.5 MB, set before the check's thread, its clean-up and the page were in. (R-25, R-28)
  [check: release_build::no_rig_in_a_release, release_build::no_trace_of_a_check_in_a_release] [record: docs/results/2026-12-28-check-it-size.md]
- **AC-17.** Idle memory and CPU with deep tasks on, after a check, are as before within 1 MB, and no thread, timer or server of the check is left. (R-28) [job: idle-compare.yml] [check: deep_check::nothing_stays_between_checks]
- **AC-17a.** Key-down to recording stays under 50 ms while a check runs, and a dictation is whole. (R-22a) [check: live::dictation_during_a_check]
- **AC-18.** The page in each state, and the start card while checking, light and dark, match approved images. (R-1, R-3, R-4) [check:
  pages::settings-deep-tasks, pages::pill-deep-checking]
- **AC-18a.** With an `ANTHROPIC_API_KEY` in HyperMe's own environment, neither the check's Claude Code, nor `auth status`, nor a deep task's has it. The fake agent writes down whether it got the variable, and answers "key" when it did, so the card would show it. (R-3a, R-30) [check: e2e::deep_key_of_the_shell]
- **AC-18b.** In each of the eight ways to be signed in that slice 0 tried, a deep task starts only if the account Claude Code names at its start is of the kind the card said, a plan or a key. Otherwise nothing of the mail is given: the card
  names the account it would have used, and Start there goes on with it, and the next card says it from the start. With no account, no answer, or one HyperMe does not know, the card says so and has no Start. (R-3a) [check: e2e::deep_draft_says_the_account_that_pays]
- **AC-19.** With the switch on, Privacy has its line; with it off, it has not. (R-11) [check: e2e::deep_privacy_line]
- **AC-20.** The check and a deep task never run together. (R-22) [check: deep_check::tests::one_at_a_time]
- **AC-21.** A check that takes longer than its limit ends as "could not finish", with no process left. (R-21) [check: deep_check::a_check_that_takes_too_long_ends]
- **AC-22.** macOS's real question for a downloaded Claude Code: the page says it before, Open goes on to the check, Cancel gives "macOS did not open Claude Code",
  and dictation works while the question is open.
  (R-17) [needs a person: P2, a hosted Mac did not show the question on 24 December]
- **AC-22a.** A HyperMe downloaded as a release, opened as its page says, passes the check. (R-26) [needs a person: P2, the mark and macOS's answer to it are only there on a real download]
- **AC-23.** From nothing to a first reply with a real sign-in, on a Mac that never had deep tasks. (R-4, R-10, R-18) [needs a person: P4]

**What a machine sees and what a person sees.** The hosted Mac runs the built app against `fake_agent`, which can break any row by a file beside it, and at night the real
Claude Code against the stand-in model. A person sees three things only: macOS's own question, a really
downloaded HyperMe, and a real signed-in account.

## 11. Smallest version, and what is left out

In: the page, one check, the proof in memory, folders, the switch, the check before a deep task. Left out, each an issue if somebody asks:

- which row the check is at while it runs; a project's model, budget and limits in the page; a path to a Claude Code in an unusual place (it stays in the file);
- keeping the proof when HyperMe is opened again (the sealed file of section 8), if the wait turns out to annoy;
- telling a slow Mac from a failed row.

Not in scope: Codex, background or batch runs, #1625.

## 11a. A trimmed version, to have the button sooner

Asked for by the coordinator on 27 December 2026. Both gates looked at each cut: none weakens the check or the proof. Section 4, R-7, R-17, R-20, R-22a and slice 0 are never cut.

**Cut already,** in the requirements above; each becomes an issue when the version ships:

| Cut | What the person gets instead | What it saves |
| --- | --- | --- |
| "Signed out" on the page, and a button to look again | The start card says it before anything is started, as today; the page looks when it is opened | A state, a program start after the check, a setting of the stand-in |
| Deep task waits for the page's check | "Press Deep task again in a moment" | Joining two checks, the hardest race of slice 3 |

**Not taken:** the owner approved the design with neither of these.

| Cut | What the person gets instead | What it saves | Recommended |
| --- | --- | --- | --- |
| A. Remove, and more than one folder from the page | One "Add folder…", when there is no project yet. Projects written by hand stay, shown and not changed. **Somebody who picks the wrong folder can take it back only by editing a text file, or by turning deep tasks off**, and the page says so | `toml_edit` and its weight; R-9 becomes "add these lines at the end", as `add_provider` does; AC-12 shrinks; slice 2 goes from medium to small | No: a button for anyone should also undo what it did. It is the first cut to take if time presses |
| B. The check by itself at Deep task (option C of section 5) | "Check it in Settings, Deep tasks" on today's card, and a trip there most days | The look's card and its Esc, AC-9, part of AC-10. Slice 3 goes: taking the file away and moving the rig's tests pass into slice 4, which grows to large. R-4's line for the switch, R-14a's new check and R-19's words change to a press | No: he chose the check by itself |

**Looked at and kept:** the reasons in five groups (R-5). It saves little, and without them nobody can tell a changed Claude Code from a dangerous one.

The large piece in every version is slice 1, and it cannot be cut without weakening the check.

## 12. The owner's answers

All three were answered on 27 December 2026, relayed by the coordinator.

1. **When HyperMe checks again.** After an update of Claude Code, or after HyperMe opens, HyperMe checks by itself at the next deep task; the person waits some seconds and goes on as usual. He was told about 15 seconds, from one run.
   **If it turns out longer than 30 seconds, it goes back to him.**
2. **Anthropic's terms (O-5 of the trial's spec).** Nobody writes to Anthropic, and nothing waits for an answer from them: "no mandes ese correo, de momento vamos a hacerlo". Section 8a is what the design holds. The coordinator reminds him of
   the open point once, when he decides on publishing.
3. **macOS's question.** The page warns that it is coming, HyperMe waits for his answer, and it never removes the mark or gets round the question.

Defaults he can veto, which he was not asked about one by one: the proof ends when HyperMe quits (R-12); the home folder and hidden folders can't be added, **and a project already written by hand in one, such as a worktree under `.claude/`, stops working with slice 3** (R-8); four folders at most;
a company's own rules and hooks for Claude Code still run (R-24), if slice 0 shows they open nothing;
a Claude Code that broke a rule in a deep task is refused until it is updated **or HyperMe is opened again**, and then it is checked like any other (R-14a). The stricter way keeps the refusal in a file.

## 13. Slices

| Slice | What | Size | Needs |
| --- | --- | --- | --- |
| 0 | **Find out first**, on a hosted Mac and with today's terminal check: the real, newest Claude Code outside a sandbox, the 43 rows, the time, the login (with `model.rs`'s small change), the network, whether `auth status` names the account a task really uses (R-3a's cases), a company's settings, and the real program starting the script of section 7. Two steps: the check first, the company's settings second. Started by hand; it becomes the night job after two green runs | Medium | the coordinator's yes: the real Claude Code is downloaded to a hosted Mac for the first time |
| 1 | The check in the app: the crate, the proof, the script, one clean-up, the limits, its own thread; the size measured first. Today's file still decides until slice 3 | Large | 0; rows 5 and 6 merged |
| 2 | Folders and switch in the config | Medium | nothing |
| 3 | Deep task checks first, and judges every folder of the project again (R-8). In the same change the file goes away and the rig's `deep_*` tests pass through the app's own check (`deep_checked`, `turns.json` in `fake_agent`, `deep_draft_unchecked_version_refuses`, their waits) | Large | 1 and 2 |
| 4 | The page, its states and images; the line in Privacy; the end to end tests that need the page, and AC-18a's | Medium | 2 and 3 |

0 and 2 run side by side, then 1 beside what is left of 2; 3 and 4 one after the other, since both use the check's state and the same tests; the page's look can start on invented data beside 3.
No slice lets anybody in before the last. Then the two security reviews, the design pass, the verifier, and the one contract run on the owner's Mac that is left, on the code with the button.

## 14. The gates

**First round, 27 December 2026,** each in a clean context, by reading. Architect: CHANGE FIRST, 9 musts. Critic: FIX FIRST, 10. Both held the proof in memory and found no way for a record that is old,
copied, edited or half-written to count. What they found, and where it is answered:

| Finding | Who | Answer |
| --- | --- | --- |
| The night check could not see a login arrive, nor a connection round the proxy | both | R-23, AC-15, `model.rs` in section 8 |
| HyperMe's own download mark may stop its program from playing the tool server | architect | Option A of section 7, tried; AC-22a |
| A company's settings can act where the check can't see them | critic | R-24, AC-15a |
| macOS's mark was taken as the answer to its question | critic | R-17, AC-13 |
| Whether macOS's question can hold HyperMe itself | architect | R-17: it did not on 24 December; AC-22 proves it again |
| A proof stayed after a real task had shown the opposite | critic | R-14a, AC-8a |
| Anything could make a proof; no look after the last row; an empty list passed | both | R-14, AC-5a, AC-8 |
| The link was started, not the file; looking started a program | architect | R-13, R-19 |
| `settings_set` went round the switch's rule | both | R-10, AC-3 |
| Cancel, limit, quit and crash each needed steps not named | architect | R-20 |
| Numbers without a record | both | R-21, slice 0, and the result note |
| Slice 1 alone broke the tests there are | both | section 13 |
| Editing projects needs more than line edits | architect | section 8, `toml_edit` |
| Undefined: page and card at once, after a restart, signed out | both | R-4, R-7, R-18, AC-9a; signed out stays on the start card |
| Away from dictation's runtime | architect | R-22a, AC-17a |
| More than needed: removing the old file, cleaning `/tmp` | critic | both out |

Not taken: a row that fails the person's own check when the login reaches the stand-in. Slice 0 says first if that happens at all.

**Second round, the same day,** by the same two. Architect: CHANGE FIRST, 5, all in the text. Critic: FIX FIRST, 4, all in the text. Both held the design, and the tool server that stays in HyperMe. They agree on:

| Finding | Answer |
| --- | --- |
| A Claude Code that broke a rule was trusted again by the next check | R-14a, R-4, AC-8a |
| With the script, "does not start" and "ends with it" could hold unproven | R-26, AC-14 |
| The test of a company's settings showed less than was said | R-24, AC-15a, R-3 |
| Slice 0 can't show macOS's question, the app's own time, or a login with today's `model.rs` | R-17, R-21, section 13 |
| Question 1 leaned on a number that is not proven | Question 1 |

For the slices: the socket's path stays under macOS's 104 characters (1); one thread for each connection, and `/bin/ps` through `hyperme_core::tools` (1); the comment beside a project that is removed (2); `mail_draft.rs`,
`runtime.rs` and `pill.rs` change for the look's card and its Esc (3); a folder is refused by its real path (4).

**Third round, the same day,** on the changes alone. Architect: CHANGE FIRST, 3. Critic: FIX FIRST, 3. All in the text; both found the earlier findings answered and no new way to a "passed" without proof.

| Finding | Who | Answer |
| --- | --- | --- |
| The words and the order of the refused state did not match R-14a, and the owner was not told of its end | both | R-4, section 12 |
| "Every row holds" can't be asked of settings that stop the check | both | R-24 and AC-15a: holds, closed or open |
| The spec described two versions | critic | 11a: two cuts are in the requirements, two are the owner's |
| Without the check at Deep task the order of the slices breaks | architect | 11a, cut B |

For slice 1, also: how the script's `cat` and `nc` are found when a server must have ended, and one whole write for each start.

**Last look, the same day.** Architect: **FITS**. Critic: FIX FIRST for one sentence, with "MERGE, and I need no further look" once it is there: a key that is closed in the check counts as safe by login only when the refusal has been shown.
It is in R-24 and AC-15a.

**On what was added with the owner's approval** (0c23dc0): the architect said CHANGE FIRST and the critic FIX FIRST, for the same reason. The proof and the check stood.

| Finding | From | Where |
| --- | --- | --- |
| The page said "that key pays" and "the card says which one": neither is shown, and `--restricted` points the other way | both | R-3a, slice 0 |
| AC-15a asked for a refusal that R-24 does not promise | both | AC-15a |
| The issue, size, version and "Builds on" lines were lost in the edit | both | the top |
| Anthropic's points had nothing that holds them | architect | 8a |

**Closing verdicts, on ffe6d1c:** architect FITS, critic MERGE. For slice 0: the plan's sign-in is AC-15's invented one, never a real account, and the names of the start's answer are confirmed on the real program first.
