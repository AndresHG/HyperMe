//! The run itself, with a shell script in Claude Code's place that says lines recorded from it.

use std::collections::BTreeMap;

use hyperme_core::deep::Private;
use hyperme_core::deep::run::Part;
use serde_json::{Value, json};

use super::super::tests::project;
use super::*;

/// Recorded from Claude Code 2.1.352, with invented content: how it starts.
const RECORDED: &str =
    include_str!("../../../../../crates/hyperme-core/tests/fixtures/deep/run.jsonl");

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder =
            std::env::temp_dir().join(format!("hyperme-deep-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(std::fs::canonicalize(folder).unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A program that says the recorded start, then each of `turns`, waiting for an answer from
/// HyperMe before every one, and keeps what it was told.
fn program(folder: &Path, turns: &[Vec<Value>], end: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let start: Vec<&str> = RECORDED.lines().take(2).collect();
    let mut script = format!(
        "#!/bin/sh\nheard() {{ IFS= read -r line && printf '%s\\n' \"$line\" >> '{0}/heard'; }}\n\
         heard\ncat '{0}/0'\nheard\ncat '{0}/1'\n",
        folder.display()
    );
    std::fs::write(folder.join("0"), format!("{}\n", start[0])).unwrap();
    std::fs::write(folder.join("1"), format!("{}\n", start[1])).unwrap();
    for (at, lines) in turns.iter().enumerate() {
        let name = format!("turn-{at}");
        let lines: String = lines.iter().map(|line| format!("{line}\n")).collect();
        std::fs::write(folder.join(&name), lines).unwrap();
        if at > 0 {
            script += "heard\n";
        }
        script += &format!("cat '{}/{name}'\n", folder.display());
    }
    script += end;
    let program = folder.join("claude");
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    program
}

fn spec(folder: &Path, program: PathBuf) -> RunSpec {
    RunSpec {
        program,
        version: "2.1.352".to_owned(),
        account: Account {
            home: folder.to_owned(),
            user: "user".to_owned(),
            language: "en_US.UTF-8".to_owned(),
            temporary: folder.to_owned(),
        },
        mcp_config: vec![PathBuf::from("/nowhere/servers.json")],
        model: "sonnet".to_owned(),
        max_usd: 1.0,
        max_turns: 40,
        keep_thread: false,
        schema: deep::schema().unwrap(),
        input: vec![Part::Material(Private(
            "When does the export open?".to_owned(),
        ))],
        policy: RunPolicy::new(
            vec![folder.to_owned()],
            BTreeMap::from([("fake".to_owned(), "github".to_owned())]),
            &[],
        )
        .unwrap(),
    }
}

fn hook(id: &str, name: &str, input: &Value) -> Value {
    json!({"type": "control_request", "request_id": format!("hook-{id}"), "request": {
        "subtype": "hook_callback", "callback_id": "pre", "input": {
            "hook_event_name": "PreToolUse", "tool_name": name, "tool_input": input,
            "tool_use_id": id,
        },
    }})
}

fn permission(id: &str, name: &str, input: &Value) -> Value {
    json!({"type": "control_request", "request_id": format!("ask-{id}"), "request": {
        "subtype": "can_use_tool", "tool_name": name, "input": input, "tool_use_id": id,
    }})
}

fn done(object: &Value) -> Value {
    json!({"type": "result", "subtype": "success", "is_error": false, "structured_output": object})
}

/// A whole run of `turns`: how it ended, what the card showed, and what the program was told.
async fn ran(
    name: &str,
    turns: &[Vec<Value>],
    end: &str,
) -> (Result<deep::DeepReply, Not>, Vec<String>, String) {
    let folder = Folder::new(name);
    let spec = spec(&folder.0, program(&folder.0, turns, end));
    let watch = Mutex::new(Watch::new("Sample"));
    let (say, mut heard) = mpsc::channel(32);
    let record = folder.0.join(RUNNING);
    let limit = Duration::from_secs(20);
    let weak = say.downgrade();
    let went = drive(
        spec,
        limit,
        &project(),
        &record,
        (&watch, &|| {}),
        weak,
        &mut heard,
    )
    .await;
    assert!(
        !record.exists(),
        "its process is written down only while it lives"
    );
    let lines = locked(&watch).view(Duration::ZERO).lines;
    let told = std::fs::read_to_string(folder.0.join("heard")).unwrap_or_default();
    (went, lines, told)
}

/// AC-40, AC-18, AC-45: the reply comes back; an unmapped tool and a question are refused at once
/// with no card, and a send is refused; each shows once.
#[tokio::test]
async fn a_run_gives_its_reply_and_every_ask_is_refused() {
    let look = json!({"q": "invoices"});
    let question = json!({"questions": [{"question": "Which plan?", "header": "Plan",
        "options": [{"label": "A", "description": "a"}, {"label": "B", "description": "b"}],
        "multiSelect": false}]});
    let turns = [
        vec![hook(
            "c1",
            "mcp__fake__send_mail",
            &json!({"to": "sam@example.test"}),
        )],
        vec![hook("c2", "mcp__own__look", &look)],
        vec![permission("c2", "mcp__own__look", &look)],
        vec![hook("c3", "AskUserQuestion", &question)],
        vec![permission("c3", "AskUserQuestion", &question)],
        vec![done(&json!({
            "body": "Hi Sam, it opens on Tuesday.",
            "sources": [{"what": "docs/plan.md", "why": "the date"}],
            "open_questions": [],
        }))],
    ];
    let (went, lines, told) = ran("reply", &turns, "").await;
    assert_eq!(went.unwrap().body, "Hi Sam, it opens on Tuesday.");
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(
        lines[1].starts_with("A question, not answered · Which plan?"),
        "{lines:?}"
    );
    assert!(lines[2].starts_with("Refused · own · look"), "{lines:?}");
    assert!(
        lines[3].starts_with("Refused · fake · send_mail"),
        "{lines:?}"
    );
    assert!(
        told.contains("When does the export open?"),
        "R-7: on its standard input"
    );
    assert!(!told.contains(r#""behavior":"allow""#), "{told}");
}

/// AC-41: an object that does not fit is no draft.
#[tokio::test]
async fn a_result_of_another_shape_is_no_draft() {
    let (went, ..) = ran("shape", &[vec![done(&json!({"text": "hi"}))]], "").await;
    let Err(Not::View(view)) = went else {
        panic!("{went:?}")
    };
    assert_eq!(view.title, "The agent did not return a draft");
}

/// AC-46: letting go of the run ends its process, and it gives nothing.
#[tokio::test]
async fn a_run_let_go_of_is_stopped() {
    let folder = Folder::new("stop");
    let program = program(&folder.0, &[vec![]], "echo $$ > pid\nexec sleep 60\n");
    let spec = spec(&folder.0, program);
    let watch = Mutex::new(Watch::new("Sample"));
    let (say, mut heard) = mpsc::channel(32);
    let record = folder.0.join(RUNNING);
    let weak = say.downgrade();
    let limit = Duration::from_secs(30);
    let project = project();
    let pid = folder.0.join("pid");
    let stop = async {
        while std::fs::read_to_string(&pid).unwrap_or_default().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        drop(say);
    };
    let run = drive(
        spec,
        limit,
        &project,
        &record,
        (&watch, &|| {}),
        weak,
        &mut heard,
    );
    let (went, ()) = tokio::join!(run, stop);
    assert!(matches!(went, Err(Not::Stopped)), "{went:?}");
    assert!(!alive(&pid));
}

/// Whether the process whose id is in the file lives.
fn alive(pid: &Path) -> bool {
    let pid = std::fs::read_to_string(pid).unwrap();
    let mut kill = std::process::Command::new("/bin/kill");
    kill.args(["-0", pid.trim()])
        .output()
        .unwrap()
        .status
        .success()
}

/// AC-46: HyperMe's quit runs no destructor, so it ends the run by its record, as [`quit`] does.
/// The real program goes on for long after its input and output are closed.
#[tokio::test(flavor = "multi_thread")]
async fn a_quit_ends_the_run() {
    let folder = Folder::new("quit");
    let program = program(&folder.0, &[vec![]], "echo $$ > pid\nexec sleep 60\n");
    let spec = spec(&folder.0, program);
    let record = folder.0.join(RUNNING);
    let pid = folder.0.join("pid");
    let (_say, mut heard) = mpsc::channel(32);
    let watch = Mutex::new(Watch::new("Sample"));
    let project = project();
    let weak = _say.downgrade();
    let limit = Duration::from_secs(30);
    let quit = async {
        while std::fs::read_to_string(&pid).unwrap_or_default().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let record = record.clone();
        assert!(
            tokio::task::spawn_blocking(move || agent::end_leftover(&record))
                .await
                .unwrap()
        );
        assert!(!alive(&pid));
    };
    let run = drive(
        spec,
        limit,
        &project,
        &record,
        (&watch, &|| {}),
        weak,
        &mut heard,
    );
    let (went, ()) = tokio::join!(run, quit);
    assert!(went.is_err());
}

/// AC-5 (R-7): nothing of the task is in the arguments or the environment.
#[test]
fn the_command_line_holds_nothing_of_the_mail() {
    use hyperme_core::deep::run::AgentAdapter;
    let folder = Folder::new("line");
    let (command, lines) = Claude::new(spec(&folder.0, folder.0.join("claude")))
        .unwrap()
        .open();
    let told = format!("{:?} {:?} {}", command.args, command.env, lines.join(" "));
    assert!(!told.contains("When does the export open?"));
}
