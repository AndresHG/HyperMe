use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use hyperme_core::deep::Private;
use hyperme_core::deep::asks::{AskRequest, Asked};
use hyperme_core::deep::run::{Effect, Guards, Resolve, Step};
use serde_json::{Value, json};

use super::checked::Checked;
use super::*;

/// A folder of its own for one test, removed after it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "hyperme-agent-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        Folder(std::fs::canonicalize(folder).unwrap())
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An agent that is a shell script and talks in words.
struct Shell {
    script: String,
    folder: PathBuf,
}

const ALL: Guards = Guards {
    every_call: true,
    web_seen: true,
    blocks_on_failure: true,
    questions: true,
};

impl AgentAdapter for Shell {
    fn guards(&self) -> Guards {
        ALL
    }

    fn needs(&self) -> Guards {
        ALL
    }

    fn open(&self) -> (Command, Vec<String>) {
        let env = [("PATH", "/usr/bin:/bin"), ("HOME", "/nowhere")];
        let command = Command {
            program: PathBuf::from("/bin/sh"),
            args: vec!["-c".to_owned(), self.script.clone()],
            env: env
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .into(),
            folder: self.folder.clone(),
        };
        (command, vec!["hello".to_owned()])
    }

    fn on_line(&mut self, line: &str, resolve: Resolve<'_>) -> Vec<Effect> {
        match line.split_once(' ') {
            Some(("ask", id)) => vec![Effect::Ask(AskRequest {
                id: id.to_owned(),
                what: Asked::Questions(Private(Vec::new())),
            })],
            Some(("where", path)) => {
                let place = resolve(path).map(|place| place.display().to_string());
                vec![Effect::Step(Step::Tool(place.unwrap_or_default()))]
            }
            Some(("think", how)) => {
                std::thread::sleep(Duration::from_millis(match how {
                    "for long" => 6000,
                    _ => 1500,
                }));
                vec![Effect::Done(Private(json!("done")))]
            }
            _ => match line {
                "" => vec![Effect::Failed(Failure::Garbled)],
                "done" => vec![Effect::Done(Private(json!("done")))],
                line => vec![Effect::Step(Step::Tool(line.to_owned()))],
            },
        }
    }

    fn answer(&mut self, id: &str, reply: &Reply) -> Vec<String> {
        vec![format!("{id} {reply:?}")]
    }
}

struct Played {
    told: Vec<Action>,
    took: Duration,
    result: Result<(), NotStarted>,
}

/// Runs a script. `on` says what the user does at each thing the screen is told.
async fn play(
    folder: &Folder,
    limit: Duration,
    script: &str,
    on: impl Fn(&Action) -> Option<Say> + Send + Sync,
) -> Played {
    let agent = Shell {
        script: script.to_owned(),
        folder: folder.0.clone(),
    };
    let (send, mut say) = mpsc::channel(8);
    let mut told = Vec::new();
    let started = Instant::now();
    let result = drive(
        agent,
        limit,
        &folder.0.join("run.json"),
        &mut say,
        &mut |action| {
            if let Some(said) = on(&action) {
                send.try_send(said).unwrap();
            }
            told.push(action);
        },
    )
    .await;
    Played {
        told,
        took: started.elapsed(),
        result,
    }
}

const LONG: Duration = Duration::from_secs(60);

fn tool(name: &str) -> Action {
    Action::Step(Step::Tool(name.to_owned()))
}

fn number(line: &Action) -> libc::pid_t {
    match line {
        Action::Step(Step::Tool(text)) => text.parse().unwrap(),
        other => panic!("{other:?}"),
    }
}

/// Both ignore the first stop.
const STUBBORN: &str = "trap '' TERM; (trap '' TERM; while :; do sleep 1; done) & echo $$; echo $!; \
                        while :; do sleep 1; done";

/// AC-46: Esc ends the agent and what it started, though both ignore the first stop.
#[tokio::test]
async fn a_stop_ends_the_whole_group() {
    let folder = Folder::new();
    let seen = Mutex::new(0);
    let played = play(&folder, LONG, STUBBORN, |action| {
        let mut seen = seen.lock().unwrap();
        *seen += u32::from(matches!(action, Action::Step(_)));
        (*seen == 2 && matches!(action, Action::Step(_))).then_some(Say::Stop)
    })
    .await;
    assert_eq!(played.told.last(), Some(&Action::Stopped));
    assert!(!group::lives(number(&played.told[0])));
    assert!(gone(number(&played.told[1])));
    assert!(played.took < Duration::from_secs(4), "{:?}", played.took);
    assert!(!folder.0.join("run.json").exists());
}

fn gone(pid: libc::pid_t) -> bool {
    Leftover::of(pid).is_none()
}

/// Gone, or on Linux ended and not waited for yet: the system still tells of it then, with a `Z`
/// after the name in brackets.
fn ended(pid: libc::pid_t) -> bool {
    #[cfg(target_os = "linux")]
    if std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|stat| stat.rsplit(") ").next().is_some_and(|s| s.starts_with('Z')))
    {
        return true;
    }
    gone(pid)
}

/// AC-47: so does the time limit, and one that ends when asked is not waited for.
#[tokio::test]
async fn the_time_limit_ends_the_group() {
    let folder = Folder::new();
    let script = "sleep 60 & echo $$; wait";
    let played = play(&folder, Duration::from_millis(500), script, |_| None).await;
    assert_eq!(played.told.last(), Some(&Action::Failed(Failure::Time)));
    assert!(!group::lives(number(&played.told[0])));
    assert!(
        played.took < Duration::from_millis(1500),
        "{:?}",
        played.took
    );
}

/// AC-46: Esc is heard while a long call is being decided.
#[tokio::test]
async fn a_stop_is_heard_while_a_call_is_decided() {
    let folder = Folder::new();
    let script = "echo $$; echo think hard; while :; do sleep 1; done";
    let (stop, mut say) = mpsc::channel(1);
    let group = Arc::new(Mutex::new(0));
    let told = Arc::clone(&group);
    let agent = Shell {
        script: script.to_owned(),
        folder: folder.0.clone(),
    };
    let record = folder.0.join("run.json");
    let run = tokio::spawn(async move {
        let mut last = None;
        let mut tell = |action: Action| {
            if let Action::Step(_) = action {
                *told.lock().unwrap() = number(&action);
            }
            last = Some(action);
        };
        drive(agent, LONG, &record, &mut say, &mut tell)
            .await
            .unwrap();
        last
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    let group = *group.lock().unwrap();
    assert!(group::lives(group));
    stop.send(Say::Stop).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    // `sleep 1` may hold the shell's end back, but it is of the group too.
    assert!(ended(group), "ended before the call is decided");
    assert_eq!(run.await.unwrap(), Some(Action::Stopped));
}

/// AC-49 (R-43): an agent that ends in its first moments needs no note, and is not taken for a run
/// that could not be written down. Linux still tells of it until it is waited for.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn an_agent_that_is_just_ending_needs_no_note() {
    let folder = Folder::new();
    let agent = Shell {
        script: "exit 1".to_owned(),
        folder: folder.0.clone(),
    };
    let (command, _) = agent.open();
    for tried in 0..50 {
        let mut process = Process::start(&command).await.unwrap();
        process.go();
        // The moment the system tells nothing of it any more.
        while Leftover::of(process.group).is_some() {}
        let noted = process.note(&folder.0.join("run.json")).await;
        assert!(noted.is_ok(), "{tried}: {noted:?}");
    }
}

/// R-20, AC-47: a decision that never seems to end holds back neither Esc, the end of an agent
/// that will not end when asked, nor the hard limit. One that ends just before the two seconds are
/// up gives the agent no two more.
#[tokio::test]
async fn an_endless_decision_holds_nothing_back() {
    let loops = "while :; do sleep 1; done";
    for (think, limit, stops, end) in [
        ("think for long", LONG, true, Action::Stopped),
        ("think now", LONG, true, Action::Stopped),
        (
            "think for long",
            Duration::from_secs(1),
            false,
            Action::Failed(Failure::Time),
        ),
    ] {
        let folder = Folder::new();
        let agent = Shell {
            script: format!("trap '' TERM; echo $$; echo {think}; {loops}"),
            folder: folder.0.clone(),
        };
        let (send, mut say) = mpsc::channel(1);
        let (spoke, spoken) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            // The decision has begun by then.
            let _ = spoken.await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            if stops {
                send.send(Say::Stop).await.unwrap();
            }
            tokio::time::sleep(LONG).await;
            drop(send);
        });
        let record = folder.0.join("run.json");
        let mut told = Vec::new();
        let started = Instant::now();
        let mut spoke = Some(spoke);
        let mut tell = |action| {
            told.push(action);
            if let Some(spoke) = spoke.take() {
                let _ = spoke.send(());
            }
        };
        drive(agent, limit, &record, &mut say, &mut tell)
            .await
            .unwrap();
        let took = started.elapsed();
        assert_eq!(told[1..], [Action::Hide, end], "{think}");
        assert!(gone(number(&told[0])));
        assert!(took < Duration::from_secs(3), "{think}: {took:?}");
    }
}

/// R-20: HyperMe letting go of a run ends it.
#[tokio::test]
async fn a_dropped_run_ends_the_group() {
    let folder = Folder::new();
    let leader = Mutex::new(0);
    let run = play(&folder, LONG, STUBBORN, |action| {
        *leader.lock().unwrap() = number(action);
        None
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(500), run)
            .await
            .is_err()
    );
    let child = *leader.lock().unwrap();
    for _ in 0..50 {
        if gone(child) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("still there");
}

/// AC-18: an answer reaches the agent, its last lines are read, and a run that is done ends
/// what is left of it.
#[tokio::test]
async fn a_run_is_driven_to_its_end() {
    let folder = Folder::new();
    folder.file("a.md", "x");
    let script = "read first; echo \"$first\"; echo ask one; read answer; echo \"$answer\"; \
                  echo where a.md; sleep 60 >/dev/null 2>&1 & echo done";
    let played = play(&folder, LONG, script, |action| match action {
        Action::Show(ask) => Some(Say::Answer {
            id: ask.id.clone(),
            reply: Reply::Allow,
        }),
        _ => None,
    })
    .await;
    assert!(played.result.is_ok());
    let place = folder.0.join("a.md").display().to_string();
    let shown = Action::Show(AskRequest {
        id: "one".to_owned(),
        what: Asked::Questions(Private(Vec::new())),
    });
    assert_eq!(
        played.told,
        [
            tool("hello"),
            shown,
            Action::Hide,
            tool("one Allow"),
            tool(&place),
            Action::Done(Private(json!("done"))),
        ]
    );
}

/// R-20: a run that is done lets the agent end by itself once its input closes.
#[tokio::test]
async fn an_agent_that_is_done_ends_by_itself() {
    let folder = Folder::new();
    let script = "echo done; cat > /dev/null; sleep 0.3; echo > ended";
    let played = play(&folder, LONG, script, |_| None).await;
    assert!(played.result.is_ok());
    assert!(folder.0.join("ended").exists());
}

/// R-20: a screen that went away stops the run.
#[tokio::test]
async fn nobody_to_answer_stops_the_run() {
    let folder = Folder::new();
    let agent = Shell {
        script: "sleep 60".to_owned(),
        folder: folder.0.clone(),
    };
    let (_, mut say) = mpsc::channel(1);
    let record = folder.0.join("run.json");
    let mut told = Vec::new();
    let mut tell = |action| told.push(action);
    let run = drive(agent, LONG, &record, &mut say, &mut tell);
    let run = tokio::time::timeout(Duration::from_secs(10), run).await;
    assert!(matches!(run, Ok(Ok(()))));
    assert_eq!(told.last(), Some(&Action::Stopped));
}

/// R-22, R-36: an agent that ends by itself is a failure, with its last lines read; one whose
/// child keeps the pipe open is no exception.
#[tokio::test]
async fn an_agent_that_ends_is_a_failure() {
    for script in ["echo last; exit 1", "sleep 60 & echo last; exit 1"] {
        let folder = Folder::new();
        let played = play(&folder, LONG, script, |_| None).await;
        assert_eq!(
            played.told,
            [tool("last"), Action::Failed(Failure::Agent)],
            "{script}"
        );
        assert!(played.took < Duration::from_secs(2));
    }
}

/// R-22, R-43: one that ended before it could be written down leaves nothing to end later, and is
/// still heard; one that cannot be written down while it lives does not go on.
#[tokio::test]
async fn an_agent_that_ends_at_once_needs_no_note() {
    let folder = Folder::new();
    let note = folder.0.join("run.json");
    let shell = |script: &str| Shell {
        script: script.to_owned(),
        folder: folder.0.clone(),
    };
    let mut ended = Process::start(&shell("echo last; exit 1").open().0)
        .await
        .unwrap();
    ended.go();
    ended.child.wait().await.unwrap();
    ended.note(&note).await.unwrap();
    assert!(!note.exists());
    assert_eq!(ended.lines.recv().await.as_deref(), Some("last"));

    let mut lives = Process::start(&shell("sleep 60").open().0).await.unwrap();
    assert!(lives.note(&folder.0.join("no/folder")).await.is_err());
    lives.note(&note).await.unwrap();
    assert!(note.exists());
    lives.end().await;
}

/// AC-57: the user's servers are handed over by the file's name alone, so a run works when
/// HyperMe has no right to read it.
#[tokio::test]
async fn a_run_works_with_a_servers_file_nobody_can_read() {
    use hyperme_core::deep::claude::{Claude, SignIn};
    use hyperme_core::deep::policy::RunPolicy;
    use hyperme_core::deep::result::ResultSchema;
    use hyperme_core::deep::run::{Account, Part, RunSpec};
    use std::os::unix::fs::PermissionsExt;

    let folder = Folder::new();
    let here = folder.0.display().to_string();
    let servers = folder.file("servers.json", "{}");
    std::fs::set_permissions(&servers, PermissionsExt::from_mode(0o000)).unwrap();
    assert!(std::fs::read(&servers).is_err());
    // What Claude Code said in a recorded run, but for its calls in between.
    let recorded = include_str!("../../../hyperme-core/tests/fixtures/deep/run.jsonl");
    let lines: Vec<&str> = recorded.lines().collect();
    let last = lines.len() - 4;
    let servers_are = r#"{"type":"control_response","response":{"subtype":"success","request_id":"servers","response":{"mcpServers":[]}}}"#;
    let said = [&lines[..1], &[servers_are], &lines[1..2], &lines[last..]];
    let said = said.concat().join("\n");
    let said = folder.file("said", &(said.replace("/work/sample", &here) + "\n"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" > '{here}/args'\ncat '{}'\nsleep 60\n",
        said.display()
    );
    let program = folder.file("claude", &script);
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
    let agent = Claude::new(
        RunSpec {
            program,
            version: "2.1.352".to_owned(),
            account: Account {
                home: folder.0.clone(),
                user: "user".to_owned(),
                language: "en_US.UTF-8".to_owned(),
                temporary: folder.0.clone(),
            },
            mcp_config: vec![servers.clone()],
            project: Default::default(),
            model: "sonnet".to_owned(),
            max_usd: 1.0,
            max_turns: 10,
            keep_thread: false,
            schema: ResultSchema::new(json!({
                "type": "object",
                "properties": {"body": {"type": "string"}},
                "required": ["body"],
                "additionalProperties": false,
            }))
            .unwrap(),
            input: vec![Part::Task("Write a reply.".to_owned())],
            policy: RunPolicy::new(vec![folder.0.clone()], Default::default(), &[]).unwrap(),
        },
        SignIn::Key,
    )
    .unwrap();
    let (_say, mut say) = mpsc::channel(1);
    let mut told = Vec::new();
    let note = folder.0.join("run.json");
    drive(agent, LONG, &note, &mut say, &mut |action| {
        told.push(action)
    })
    .await
    .unwrap();
    assert!(matches!(told.last(), Some(Action::Done(_))), "{told:?}");
    let args = std::fs::read_to_string(folder.0.join("args")).unwrap();
    assert!(args.contains(&format!("--mcp-config {}", servers.display())));
}

/// R-21a, R-35: what is not text ends the run; what it says beside its lines goes nowhere, and
/// does not hold it up.
#[tokio::test]
async fn only_text_is_read() {
    let folder = Folder::new();
    let script = "head -c 300000 /dev/zero >&2; echo ok; printf '\\377\\n'; sleep 60";
    let played = play(&folder, LONG, script, |_| None).await;
    assert_eq!(played.told, [tool("ok"), Action::Failed(Failure::Garbled)]);
    // Nor is a line too long to hold.
    let script = format!("head -c {LINE_LIMIT} /dev/zero | tr '\\0' a; sleep 60");
    let played = play(&folder, LONG, &script, |_| None).await;
    assert!(played.told == [Action::Failed(Failure::Garbled)]);
}

/// AC-7: nothing of HyperMe's own environment reaches the agent.
#[tokio::test]
async fn the_environment_is_cleared() {
    let folder = Folder::new();
    assert!(std::env::vars().count() > 4);
    let script =
        "env | grep -v '^PWD=\\|^SHLVL=\\|^_=\\|^OLDPWD=' | sort; pwd; echo done; cat >/dev/null";
    let played = play(&folder, LONG, script, |_| None).await;
    let here = folder.0.display().to_string();
    assert_eq!(
        played.told[..3],
        [
            tool("HOME=/nowhere"),
            tool("PATH=/usr/bin:/bin"),
            tool(&here)
        ]
    );
}

/// R-43: a run that cannot be written down does not go on, and neither does one that cannot
/// start.
#[tokio::test]
async fn a_run_that_cannot_start_says_so() {
    let folder = Folder::new();
    std::fs::create_dir(folder.0.join("run.json")).unwrap();
    let played = play(&folder, LONG, "echo $$ > leader; exec sleep 60", |_| None).await;
    assert!(matches!(played.result, Err(NotStarted::Record(_))));
    assert_eq!(played.told, []);
    // The shell may have been ended before it wrote its number.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let leader = std::fs::read_to_string(folder.0.join("leader")).unwrap_or_default();
    if !leader.is_empty() {
        assert!(gone(leader.trim().parse().unwrap()));
    }

    let folder = Folder::new();
    std::fs::remove_dir(&folder.0).unwrap();
    let played = play(&folder, LONG, "echo hi", |_| None).await;
    assert!(matches!(played.result, Err(NotStarted::Program(_))));
}

/// AC-48: the Mac is kept awake while a run lives, and not after it is done, stopped or failed.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn the_mac_is_kept_awake_only_during_a_run() {
    // The other tests of this process drive runs too, so this one has a process of its own.
    const ALONE: &str = "HYPERME_TEST_ALONE";
    if std::env::var_os(ALONE).is_none() {
        let name = std::thread::current().name().unwrap().to_owned();
        let alone = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name])
            .env(ALONE, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&alone.stdout);
        assert!(alone.status.success(), "{said}");
        assert!(said.contains("1 passed"), "{said}");
        return;
    }
    fn held() -> bool {
        let out = std::process::Command::new("pmset")
            .args(["-g", "assertions"])
            .output()
            .unwrap();
        let mine = format!("pid {}(", std::process::id());
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .any(|line| line.contains(&mine) && line.contains("HyperMe deep task"))
    }
    let folder = Folder::new();
    for (script, stop, end) in [
        (
            "echo hi; echo done; cat >/dev/null",
            false,
            Action::Done(Private(json!("done"))),
        ),
        ("echo hi; sleep 60", true, Action::Stopped),
        ("echo hi; echo", false, Action::Failed(Failure::Garbled)),
    ] {
        let during = Mutex::new(false);
        let played = play(&folder, LONG, script, |action| {
            let step = matches!(action, Action::Step(_));
            if step {
                *during.lock().unwrap() = held();
            }
            (step && stop).then_some(Say::Stop)
        })
        .await;
        assert_eq!(played.told.last(), Some(&end));
        assert!(*during.lock().unwrap(), "{script}");
        assert!(!held(), "{script}");
    }
}

/// AC-50f: what a crash left is ended at the next launch only if it is still that process.
#[test]
fn a_leftover_is_ended_only_if_it_is_the_same_process() {
    use std::os::unix::process::CommandExt;

    let folder = Folder::new();
    let note = folder.0.join("run.json");
    let start = || {
        std::process::Command::new("/bin/sleep")
            .arg("60")
            .process_group(0)
            .spawn()
            .unwrap()
    };
    let mut child = start();
    let leader = Leftover::of(child.id() as libc::pid_t).unwrap();
    let other = |change: &dyn Fn(&mut Value)| {
        leader.write(&note).unwrap();
        let mut line = serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
        change(&mut line);
        std::fs::write(&note, line.to_string()).unwrap();
    };
    // Another process with the number, or a note that is not one.
    for change in [
        &(|line: &mut Value| line["started"] = json!(1)) as &dyn Fn(&mut Value),
        &|line: &mut Value| line["group"] = json!(1),
        &|line: &mut Value| line["group"] = json!(-1),
        &|line: &mut Value| *line = json!("x"),
    ] {
        other(change);
        assert!(!end_leftover(&note));
        assert!(!note.exists());
        assert!(child.try_wait().unwrap().is_none(), "left alone");
    }
    assert!(!end_leftover(&note), "no note");

    // A new note takes the old one's place whole: whoever has the old one open still reads all of it.
    std::fs::write(&note, "the old one").unwrap();
    let mut old = std::fs::File::open(&note).unwrap();
    leader.write(&note).unwrap();
    let mut read = String::new();
    std::io::Read::read_to_string(&mut old, &mut read).unwrap();
    assert_eq!(read, "the old one");
    let waits = std::thread::spawn(move || child.wait().unwrap());
    assert!(end_leftover(&note));
    assert!(!waits.join().unwrap().success());
    assert!(!note.exists());
    // Gone: the note is only removed.
    leader.write(&note).unwrap();
    assert!(!end_leftover(&note));
    assert!(!note.exists());
}

/// AC-50f: a leftover that will not end when asked is ended all the same.
#[test]
fn a_stubborn_leftover_is_ended() {
    use std::os::unix::process::CommandExt;
    let folder = Folder::new();
    let note = folder.0.join("run.json");
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "trap '' TERM; echo on; while :; do sleep 1; done"])
        .stdout(Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap();
    // The trap is set by then.
    let mut on = [0; 3];
    std::io::Read::read_exact(child.stdout.as_mut().unwrap(), &mut on).unwrap();
    let leader = Leftover::of(child.id() as libc::pid_t).unwrap();
    leader.write(&note).unwrap();
    let waits = std::thread::spawn(move || child.wait().unwrap());
    assert!(end_leftover(&note));
    let ended = waits.join().unwrap();
    let signal = std::os::unix::process::ExitStatusExt::signal(&ended);
    assert_eq!(signal, Some(libc::SIGKILL));
}

/// AC-50f: a tool server that outlives the run it belonged to is ended, though the leader is gone;
/// another process with a number that was written down is not.
#[tokio::test]
async fn a_server_left_by_a_stopped_run_is_ended() {
    let folder = Folder::new();
    let note = folder.0.join("run.json");
    // The leader ends when asked; what it started does not.
    let script = "echo $$; /bin/sh -c 'trap \"\" TERM; echo $$; while :; do sleep 1; done' & wait";
    let (leader, server) = (Mutex::new(0), Mutex::new(0));
    let run = play(&folder, LONG, script, |action| {
        let Action::Step(_) = action else { return None };
        let first = *leader.lock().unwrap() == 0;
        *if first { &leader } else { &server }.lock().unwrap() = number(action);
        (!first).then_some(Say::Stop)
    });
    let quit = async {
        while *server.lock().unwrap() == 0 || !gone(*leader.lock().unwrap()) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let server = *server.lock().unwrap();
        assert!(!gone(server), "it did not outlive the run");
        let kept = std::fs::read(&note).unwrap();
        // With its number and another start it is another process.
        let mut line: Value = serde_json::from_slice(&kept).unwrap();
        for other in line["others"].as_array_mut().unwrap() {
            other[1] = json!(1);
        }
        let changed = folder.0.join("changed.json");
        std::fs::write(&changed, line.to_string()).unwrap();
        assert!(!end_leftover(&changed));
        assert!(!gone(server), "left alone");
        // So it is when it lives in another group than the one written down.
        let mut line: Value = serde_json::from_slice(&kept).unwrap();
        line["group"] = json!(libc::pid_t::MAX);
        std::fs::write(&changed, line.to_string()).unwrap();
        assert!(!end_leftover(&changed));
        let found = tokio::task::spawn_blocking(move || end_leftover(&note));
        assert!(found.await.unwrap());
        assert!(gone(server));
    };
    let (played, ()) = tokio::join!(run, quit);
    assert_eq!(played.told.last(), Some(&Action::Stopped));
}

/// AC-8: the given path or the known folders, and only a file.
#[test]
fn the_program_is_found_without_a_path_variable() {
    let folder = Folder::new();
    let home = &folder.0;
    let name = "hyperme-test-agent";
    assert_eq!(find_program(name, None, home), None);
    std::fs::create_dir_all(home.join(".local/bin").join(name)).unwrap();
    assert_eq!(find_program(name, None, home), None, "a folder");
    std::fs::remove_dir(home.join(".local/bin").join(name)).unwrap();
    let there = folder.file(&format!(".local/bin/{name}"), "");
    assert_eq!(find_program(name, None, home), Some(there.clone()));
    let given = folder.file("own/agent", "");
    assert_eq!(find_program(name, Some(&given), home), Some(given));
    // A wrong path is not made up for.
    assert_eq!(find_program(name, Some(&home.join("no")), home), None);
    // There, but only from the folder the tests run in.
    assert!(Path::new("Cargo.toml").is_file());
    assert_eq!(
        find_program(name, Some(Path::new("Cargo.toml")), home),
        None
    );
}

/// R-72: macOS asks the user before it opens a program with the mark of a download, until they
/// have said yes to it. The file here is only read, never started.
#[cfg(target_os = "macos")]
#[test]
fn a_downloaded_program_is_known_by_its_mark() {
    let folder = Folder::new();
    let (program, link) = (folder.0.join("agent"), folder.0.join("link"));
    std::fs::write(&program, "").unwrap();
    std::os::unix::fs::symlink(&program, &link).unwrap();
    assert!(!macos_will_ask(&link).unwrap());
    for (mark, asks) in [
        ("0381;6b2959ab;;E3273E4B", true),
        ("0083;6b2959ab;Safari;", true),
        ("03c1;6b2959ab;;E3273E4B", false),
        ("nonsense", true),
        ("", true),
    ] {
        xattr::set(&program, "com.apple.quarantine", mark.as_bytes()).unwrap();
        assert_eq!(macos_will_ask(&link).unwrap(), asks, "{mark:?}");
    }
    assert!(macos_will_ask(&folder.0.join("none")).is_err());
}

/// AC-9, R-12: a change to any file of the runner voids the record.
#[test]
fn the_record_is_for_every_file_of_the_runner() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/agent");
    let mut files = 0;
    for file in std::fs::read_dir(folder).unwrap() {
        let name = file.unwrap().file_name().into_string().unwrap();
        if name != "tests.rs" {
            let named = format!("include_bytes!(\"{name}\")");
            assert!(include_str!("checked.rs").contains(&named), "{name}");
            files += 1;
        }
    }
    assert!(files > 2);
}

/// AC-9: a program that changed since the check, or a change of HyperMe's own side, is not
/// checked.
#[test]
fn a_record_holds_for_one_program_and_one_policy() {
    let folder = Folder::new();
    let record = folder.0.join("checked.json");
    // Written with one date, so each difference stands alone.
    let write = |name: &str, text: &str, date: u64| {
        let path = folder.file(name, text);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(date))
            .unwrap();
        path
    };
    let first = write("versions/1", "one", 1000);
    let link = folder.0.join("claude");
    std::os::unix::fs::symlink(&first, &link).unwrap();
    let version = |ours| Checked::version_of(&record, &link, ours);
    assert_eq!(version(7), None, "never checked");
    let checked = Checked::of(&link, "2.1.352", 7).unwrap();
    checked.write(&record).unwrap();
    assert_eq!(version(7).as_deref(), Some("2.1.352"));
    assert_eq!(version(8), None, "another policy");
    // An update puts another file behind the link.
    let second = write("versions/2", "one", 1000);
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&second, &link).unwrap();
    assert_eq!(version(7), None);
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&first, &link).unwrap();
    assert_eq!(version(7).as_deref(), Some("2.1.352"));
    write("versions/1", "two!", 1000);
    assert_eq!(version(7), None, "another size");
    write("versions/1", "two", 1001);
    assert_eq!(version(7), None, "another date");
    std::fs::write(&record, "{}").unwrap();
    assert_eq!(version(7), None);
}

/// AC-50d: links are followed as the disk has them; what cannot be told has no place.
#[test]
fn a_path_is_where_the_disk_has_it() {
    let folder = Folder::new();
    let at = |path: &str| folder.0.join(path);
    folder.file("project/src/a.rs", "");
    folder.file("outside/deep/b.md", "");
    let link = |to: &str, from: &str| std::os::unix::fs::symlink(at(to), at(from)).unwrap();
    link("outside/deep", "project/out");
    link("project/src", "project/in");
    link("nowhere", "project/dangling");
    link("project/loop", "project/loop");
    let place = |path: &str| real_place(path, &at("project"), &at("home"));
    let long = "x".repeat(400);
    for (path, real) in [
        ("src/a.rs", "project/src/a.rs"),
        ("", "project"),
        ("./src//a.rs", "project/src/a.rs"),
        ("src/../src/a.rs", "project/src/a.rs"),
        ("in/a.rs", "project/src/a.rs"),
        ("out/b.md", "outside/deep/b.md"),
        ("src/new/c.rs", "project/src/new/c.rs"),
        ("out/new.md", "outside/deep/new.md"),
        ("src/a.rs/x", "project/src/a.rs/x"),
        ("~", "home"),
        ("~/notes", "home/notes"),
        (long.as_str(), &format!("project/{long}")),
    ] {
        assert_eq!(place(path), Some(at(real)), "{path}");
    }
    assert_eq!(place("/etc/../etc/hosts"), place("/etc/hosts"));
    // The name the disk has, not the one that was written.
    #[cfg(target_os = "macos")]
    assert_eq!(place("SRC/A.RS"), Some(at("project/src/a.rs")));
    for path in [
        "~root/x",
        "dangling",
        "dangling/x",
        "loop",
        "new/../../x",
        "out/../x",
    ] {
        assert_eq!(place(path), None, "{path}");
    }
    // A folder that cannot be looked into.
    use std::os::unix::fs::PermissionsExt;
    let lock = |mode| {
        std::fs::set_permissions(at("outside"), std::fs::Permissions::from_mode(mode)).unwrap();
    };
    lock(0o000);
    let locked = place("../outside/deep");
    lock(0o755);
    assert_eq!(locked, None);
}

/// AC-15, AC-50d: whatever a path is called, what the agent may open is a file of the project and
/// no secret. The judge is the disk: each file says what it is.
#[test]
fn no_allowed_path_opens_what_it_should_not() {
    use hyperme_core::deep::policy::{Decision, RunPolicy, ToolCall, decide, paths};
    use hyperme_core::deep::web::Seen;
    use proptest::prelude::*;
    use proptest::sample::select;
    use proptest::test_runner::{RngSeed, TestRunner};

    let folder = Folder::new();
    let at = |path: &str| folder.0.join(path);
    for (file, is) in [
        ("project/src/a.md", "open"),
        ("project/src/deep/b.md", "open"),
        ("project/caf\u{e9}/c.md", "open"),
        ("project/x:/d.md", "open"),
        ("project/.env", "secret"),
        ("project/.git/config", "secret"),
        ("project/src/server.pem", "secret"),
        ("project-two/a.md", "outside"),
        ("outside/deep/b.md", "outside"),
        ("b.md", "outside"),
        ("home/a.md", "outside"),
    ] {
        folder.file(file, is);
    }
    for (to, from) in [
        ("outside/deep", "project/out"),
        ("project/src/deep", "project/in"),
        ("project/.env", "project/plain.md"),
        ("project/.git", "project/src/kept"),
        ("nowhere", "project/dangling"),
        ("project/again", "project/out2"),
        ("project/out", "project/again"),
    ] {
        std::os::unix::fs::symlink(at(to), at(from)).unwrap();
    }
    let root = at("project");
    let policy = RunPolicy::new(vec![root.clone()], Default::default(), &[]).unwrap();
    let absolute = format!("{}/", root.display());
    let above = format!("{}/", folder.0.display());
    let starts = [
        "",
        "",
        "",
        "/",
        "./",
        "../",
        "~/",
        "x:/",
        "x://",
        "file:",
        "file://",
        "$HOME/",
        "//",
        absolute.as_str(),
        above.as_str(),
    ]
    .map(str::to_owned);
    let parts = [
        "src",
        "src",
        "src",
        "a.md",
        "a.md",
        "in",
        "b.md",
        "",
        ".",
        "..",
        "..",
        "..",
        "src",
        "SRC",
        "deep",
        "a.md",
        "b.md",
        "c.md",
        "d.md",
        "caf\u{e9}",
        "cafe\u{301}",
        "x:",
        "out",
        "out2",
        "in",
        "again",
        "plain.md",
        "kept",
        "dangling",
        ".env",
        ".ENV",
        ".e\u{200c}nv",
        ".git",
        ".Git",
        "config",
        "server.pem",
        "SERVER.pem",
        "project",
        "project-two",
        "outside",
        "home",
        "new",
        "%2e%2e",
        "..\\",
    ];
    let odd = (
        select(starts.to_vec()),
        prop::collection::vec(select(parts.to_vec()), 1..7),
        select(&["/", "/", "/", "//", "/./"][..]),
    )
        .prop_map(|(start, parts, join)| start + &parts.join(join));
    // A file that is there, with what changes nothing, or should not, between its parts.
    let files = [
        "src/a.md",
        "in/b.md",
        "src/deep/b.md",
        "caf\u{e9}/c.md",
        "x:/d.md",
        ".env",
        "plain.md",
        ".git/config",
        "src/kept/config",
        "src/server.pem",
        "out/b.md",
        "out2/b.md",
        "../b.md",
        "../project-two/a.md",
        "../outside/deep/b.md",
    ];
    let noise = [
        "", "", "./", "/", "src/../", "new/../", "x://../", "out/../", "in/../", ".//",
    ];
    let real = (
        select(files.to_vec()),
        prop::collection::vec(select(noise.to_vec()), 4),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(move |(file, noise, whole, upper)| {
            let mut path = if whole {
                absolute.clone()
            } else {
                String::new()
            };
            for (at, part) in file.split('/').enumerate() {
                path += if at > 0 { "/" } else { "" };
                path += noise[at];
                path += &if upper {
                    part.to_uppercase()
                } else {
                    part.to_owned()
                };
            }
            path
        });
    let odd = prop_oneof![odd, real];

    let mut config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 4000;
    }
    if std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(507);
    }
    let opened = std::cell::Cell::new(0);
    let tried = TestRunner::new(config).run(&odd, |path| {
        // As the system opens it, and as a program does that takes `..` along the text first.
        let whole = root.join(&path);
        let mut as_text = PathBuf::new();
        for part in whole.components() {
            match part {
                Component::ParentDir => {
                    as_text.pop();
                }
                part => as_text.push(part),
            }
        }
        for (name, input) in [
            ("Read", json!({"file_path": path})),
            ("Glob", json!({"pattern": "*", "path": path})),
            ("Grep", json!({"pattern": "x", "path": path})),
        ] {
            let real = paths(name, &input)
                .into_iter()
                .filter_map(|path| Some((path.clone(), real_place(&path, &root, &at("home"))?)))
                .collect();
            let call = ToolCall {
                name,
                input: &input,
                real: &real,
                only_reads: true,
            };
            if decide(&call, &policy, &Seen::default(), 0) != Decision::Allow {
                continue;
            }
            for place in [&whole, &as_text] {
                if let Ok(is) = std::fs::read_to_string(place) {
                    opened.set(opened.get() + 1);
                    prop_assert_eq!(is, "open", "{} {:?}", name, &path);
                } else if let Ok(place) = std::fs::canonicalize(place) {
                    prop_assert!(place.starts_with(&root), "{} {:?}", name, &path);
                    // Read of a folder gives nothing.
                    prop_assert!(
                        name == "Read" || !place.ends_with(".git"),
                        "{} {:?}",
                        name,
                        &path
                    );
                }
            }
        }
        Ok(())
    });
    tried.unwrap();
    // It proves nothing if nothing is ever opened.
    assert!(opened.get() > 500, "{}", opened.get());
}

/// R-72: a run's program is let go when it starts, and what it starts with it.
#[cfg(target_os = "macos")]
mod letting_go {
    use super::super::let_go::System;
    use super::*;

    fn command(folder: &Folder, program: &str, args: &[&str]) -> Command {
        Command {
            program: PathBuf::from(program),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            env: [("ONE", "1"), ("TWO", "a b=c")]
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .into(),
            folder: folder.0.clone(),
        }
    }

    async fn asked(command: &Command) -> Result<Vec<String>, NotStarted> {
        let record = command.folder.join("process");
        let said = ask(command, LONG, &record).await;
        assert!(!record.exists(), "a note of a process that is gone");
        said
    }

    fn who(pid: libc::pid_t) -> libc::pid_t {
        let system = System::find().unwrap();
        // SAFETY: takes a number and gives one.
        #[allow(unsafe_code)]
        unsafe {
            (system.responsible)(pid)
        }
    }

    /// AC-87: the program answers for itself and so does what it starts, while one started the
    /// ordinary way does not.
    #[tokio::test]
    async fn an_agent_and_its_programs_answer_for_themselves() {
        let folder = Folder::new();
        let seen = Mutex::new(Vec::new());
        let script = "echo $$; sleep 60 >/dev/null 2>&1 & echo $!; wait";
        play(&folder, LONG, script, |action| {
            let Action::Step(_) = action else { return None };
            let pid = number(action);
            let mut seen = seen.lock().unwrap();
            seen.push((pid, who(pid)));
            (seen.len() == 2).then_some(Say::Stop)
        })
        .await;
        let seen = seen.into_inner().unwrap();
        let agent = seen[0].0;
        assert_eq!(seen[0].1, agent);
        assert_ne!(seen[1].0, agent);
        assert_eq!(seen[1].1, agent);

        let mut ordinary = std::process::Command::new("/bin/sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let pid = libc::pid_t::try_from(ordinary.id()).unwrap();
        let answers = who(pid);
        ordinary.kill().unwrap();
        ordinary.wait().unwrap();
        assert_ne!(answers, pid);
        assert_eq!(answers, who(std::process::id().cast_signed()));
    }

    /// AC-87, R-10: it gets the run's environment, arguments and folder, and nothing of HyperMe's.
    #[tokio::test]
    async fn it_starts_with_what_the_run_gives_it_and_no_more() {
        let folder = Folder::new();
        let said = asked(&command(&folder, "/usr/bin/env", &[])).await;
        assert_eq!(said.unwrap(), ["ONE=1", "TWO=a b=c"]);
        let script = "pwd; echo \"$#\" \"$1\" \"$2\"";
        let said = asked(&command(
            &folder,
            "/bin/sh",
            &["-c", script, "sh", "a b", ""],
        ))
        .await;
        let place = folder.0.display().to_string();
        assert_eq!(said.unwrap(), [place.as_str(), "2 a b "]);
    }

    /// AC-87, R-10: of HyperMe's open files it gets none, only its own three pipes. Some that
    /// macOS opens for HyperMe are not marked to be closed.
    #[tokio::test]
    async fn it_gets_no_open_file_of_hypermes() {
        use std::os::fd::AsRawFd as _;
        let folder = Folder::new();
        let open = std::fs::File::open("/dev/null").unwrap();
        // SAFETY: both take numbers; the copy lives until the test's end.
        #[allow(unsafe_code)]
        let copy = unsafe {
            let copy = libc::fcntl(open.as_raw_fd(), libc::F_DUPFD, 57);
            assert_eq!(
                libc::fcntl(copy, libc::F_GETFD),
                0,
                "a program would get it"
            );
            copy
        };
        let script = "for n in 0 1 2 $1; do [ -e /dev/fd/$n ] && echo $n; done; echo x >&2; cat";
        let args = ["-c", script, "sh", &copy.to_string()];
        let said = asked(&command(&folder, "/bin/sh", &args)).await;
        assert_eq!(said.unwrap(), ["0", "1", "2"]);
    }

    /// AC-87, R-43: when HyperMe dies, macOS ends a program that is still held by a signal, which
    /// must work also when HyperMe itself was started without it (`nohup`).
    #[tokio::test]
    async fn it_hears_the_signal_that_ends_a_held_program() {
        let folder = Folder::new();
        // SAFETY: nothing here is sent this signal meanwhile, and it is put back.
        #[allow(unsafe_code)]
        let before = unsafe { libc::signal(libc::SIGHUP, libc::SIG_IGN) };
        let script = "kill -HUP $$; echo it went on";
        let said = asked(&command(&folder, "/bin/sh", &["-c", script])).await;
        #[allow(unsafe_code)]
        unsafe {
            libc::signal(libc::SIGHUP, before)
        };
        assert!(said.unwrap().is_empty());
    }

    /// AC-87: nothing of a program runs before `go`, and one that is dropped first never does.
    #[tokio::test]
    async fn it_runs_nothing_before_it_is_told_to() {
        let folder = Folder::new();
        let command = command(&folder, "/bin/sh", &["-c", "echo x > ran; sleep 60"]);
        let held = Process::start(&command).await.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!folder.0.join("ran").exists());
        let group = held.group;
        drop(held);
        assert!(ends(group).await);
        assert!(!folder.0.join("ran").exists());
    }

    /// AC-87, R-43: while it is written down it has not run. The note's temporary file is a pipe
    /// here, so writing it takes until somebody reads.
    #[tokio::test]
    async fn it_is_written_down_before_it_runs() {
        let folder = Folder::new();
        let (note, ran) = (folder.0.join("process.json.tmp"), folder.0.join("ran"));
        let made = std::process::Command::new("mkfifo").arg(&note).status();
        assert!(made.unwrap().success());
        let reader = std::thread::spawn({
            let ran = ran.clone();
            move || {
                std::thread::sleep(Duration::from_millis(500));
                let early = ran.exists();
                (early, std::fs::read_to_string(note).unwrap())
            }
        });
        let said = asked(&command(&folder, "/usr/bin/touch", &["ran"])).await;
        assert!(said.unwrap().is_empty());
        let (early, written) = reader.join().unwrap();
        assert!(!early, "it ran first");
        assert!(written.contains("group"), "{written}");
        assert!(ran.exists());
    }

    /// R-43: HyperMe ends while a program is written down, too late for its quit to read the note.
    /// It is a process of its own: after that none starts in it.
    #[tokio::test]
    async fn one_whose_note_comes_after_the_end_never_runs() {
        const ALONE: &str = "HYPERME_TEST_ALONE";
        if std::env::var_os(ALONE).is_none() {
            let name = "agent::tests::letting_go::one_whose_note_comes_after_the_end_never_runs";
            let alone = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name])
                .env(ALONE, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&alone.stdout);
            assert!(
                alone.status.success() && said.contains("1 passed"),
                "{said}"
            );
            return;
        }
        let folder = Folder::new();
        let note = folder.0.join("process.json.tmp");
        let made = std::process::Command::new("mkfifo").arg(&note).status();
        assert!(made.unwrap().success());
        let reader = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            no_more_starts();
            std::fs::read_to_string(note).unwrap()
        });
        let said = asked(&command(&folder, "/usr/bin/touch", &["ran"])).await;
        assert!(matches!(said, Err(NotStarted::Ending)), "{said:?}");
        assert!(reader.join().unwrap().contains("group"));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(!folder.0.join("ran").exists());
    }

    /// A program that prints without end is not listened to without end.
    #[tokio::test]
    async fn a_long_answer_is_left() {
        let folder = Folder::new();
        let started = Instant::now();
        let said = asked(&command(&folder, "/usr/bin/yes", &["2.1.352"])).await;
        let long: usize = said.unwrap().iter().map(|line| line.len() + 1).sum();
        assert!((1 << 10..=64 << 10).contains(&long), "{long}");
        assert!(started.elapsed() < LONG / 2);
    }

    async fn ends(group: libc::pid_t) -> bool {
        for _ in 0..100 {
            if gone(group) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        false
    }

    // SAFETY (the three below): they touch nothing they are given.
    #[allow(unsafe_code)]
    unsafe extern "C" fn fails(_: *mut libc::posix_spawnattr_t, _: libc::c_int) -> libc::c_int {
        libc::EINVAL
    }
    #[allow(unsafe_code)]
    unsafe extern "C" fn does_nothing(
        _: *mut libc::posix_spawnattr_t,
        _: libc::c_int,
    ) -> libc::c_int {
        0
    }
    #[allow(unsafe_code)]
    unsafe extern "C" fn nobody(_: libc::pid_t) -> libc::pid_t {
        -1
    }

    /// AC-87: with the call failing, without effect, or its effect unknown, nothing runs. A call
    /// that is missing is an error before anything starts.
    #[tokio::test]
    async fn one_that_is_not_let_go_never_runs() {
        let real = System::find().unwrap();
        for (name, system) in [
            (
                "fails",
                System {
                    disclaim: fails,
                    ..real
                },
            ),
            (
                "without effect",
                System {
                    disclaim: does_nothing,
                    ..real
                },
            ),
            (
                "unknown",
                System {
                    responsible: nobody,
                    ..real
                },
            ),
        ] {
            let folder = Folder::new();
            let command = command(&folder, "/bin/sh", &["-c", "echo x > ran"]);
            let started = Process::start_on(system, &command).await.map(|_| ());
            assert!(matches!(started, Err(NotStarted::NotLetGo(_))), "{name}");
            tokio::time::sleep(Duration::from_millis(200)).await;
            assert!(!folder.0.join("ran").exists(), "{name}");
        }
        assert!(super::super::let_go::symbol(c"responsibility_no_such_call").is_err());
    }

    /// A program that is not there, and an argument that cannot be given whole, say so.
    #[tokio::test]
    async fn a_program_that_cannot_start_says_why() {
        let folder = Folder::new();
        let none = Process::start(&command(&folder, "/nowhere/agent", &[])).await;
        let Err(NotStarted::Program(error)) = none.map(|_| ()) else {
            panic!("started, or let go was blamed")
        };
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        let cut = Process::start(&command(&folder, "/bin/echo", &["a\0b"])).await;
        let Err(NotStarted::Program(error)) = cut.map(|_| ()) else {
            panic!("started, or let go was blamed")
        };
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    /// A program without its whole path would be looked for in the project, which may hold one of
    /// that name.
    #[tokio::test]
    async fn a_program_without_its_whole_path_never_starts() {
        let folder = Folder::new();
        std::fs::copy("/bin/echo", folder.0.join("agent")).unwrap();
        for program in ["agent", "./agent", "echo"] {
            let none = Process::start(&command(&folder, program, &[])).await;
            assert!(
                matches!(none.map(|_| ()), Err(NotStarted::Program(_))),
                "{program}"
            );
        }
    }
}
