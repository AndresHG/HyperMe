//! The run itself, with a shell script in Claude Code's place that says lines recorded from it.

use std::collections::BTreeMap;

use hyperme_core::deep::Private;
use hyperme_core::deep::claude::SignIn;
use hyperme_core::deep::run::Part;
use hyperme_core::mail::draft::ReplyFields;
use hyperme_core::sync::ThreadMessage;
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

/// A run of `program`, which has passed the check when it is there.
fn spec(folder: &Path, program: PathBuf) -> RunSpec {
    if let Ok(checked) = Checked::of(&program, "2.1.352", OURS) {
        checked.write(&folder.join(CHECKED)).unwrap();
    }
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
    let mut line = json!({"type": "control_request", "request_id": format!("hook-{id}"), "request": {
        "subtype": "hook_callback", "callback_id": "pre", "input": {
            "hook_event_name": "PreToolUse", "tool_name": name, "tool_input": input,
            "tool_use_id": id,
        },
    }});
    if name.starts_with("mcp__") {
        line["request"]["input"]["mcp_server"] = json!({"name": "fake", "source": "dynamic"});
    }
    line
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
) -> (Result<deep::Answer, Not>, Vec<String>, String) {
    ran_with(name, "When does the export open?", None, turns, end).await
}

async fn ran_with(
    name: &str,
    mail: &str,
    words: Option<&str>,
    turns: &[Vec<Value>],
    end: &str,
) -> (Result<deep::Answer, Not>, Vec<String>, String) {
    let folder = Folder::new(name);
    let spec = RunSpec {
        input: vec![Part::Material(Private(mail.to_owned()))],
        ..spec(&folder.0, program(&folder.0, turns, end))
    };
    let watch = Mutex::new(Watch::new("Sample"));
    let (say, mut heard) = mpsc::channel(32);
    let weak = say.downgrade();
    let went = drive(
        spec,
        words,
        &project(),
        &folder.0,
        (&watch, &|| {}),
        weak,
        &mut heard,
    )
    .await;
    assert!(
        !folder.0.join(RUNNING).exists(),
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
    assert_eq!(body(went), "Hi Sam, it opens on Tuesday.");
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

fn body(went: Result<deep::Answer, Not>) -> String {
    match went {
        Ok(deep::Answer::Reply(reply)) => reply.body,
        went => panic!("{went:?}"),
    }
}

/// AC-61, AC-49: what else a run can end with.
#[tokio::test]
async fn a_run_says_why_there_is_no_draft() {
    let none = json!({"body": "", "sources": [], "open_questions": [],
        "no_reply": "A receipt."});
    let none = [vec![done(&none)]];
    // A user who asked for a reply in their own words gets no such answer.
    let mail = "Your receipt.";
    let (went, ..) = ran_with("asked", mail, Some("say thanks"), &none, "").await;
    assert!(matches!(went, Err(Not::View(_))), "{went:?}");
    let (went, ..) = ran("none", &none, "").await;
    let Ok(deep::Answer::NoReply(why)) = went else {
        panic!("{went:?}")
    };
    let mut watch = Watch::new("Sample");
    watch.step(&hyperme_core::deep::run::Step::Search(
        hyperme_core::deep::Private("receipts".to_owned()),
    ));
    let view = no_reply_view(&read(), &why, watch);
    assert_eq!(
        view.lines,
        [
            mail_draft::NO_REPLY_LINE,
            "Claude Code says: A receipt.",
            "Searched · receipts"
        ]
    );
    assert!(view.main.is_none() && view.draft.is_none());
    for (kind, words) in [
        ("authentication_failed", "Sign in to Claude Code first"),
        ("rate_limit", "Your plan's limit is reached"),
    ] {
        let said = json!({"type": "assistant", "error": kind,
            "message": {"role": "assistant", "content": []}});
        let end = json!({"type": "result", "subtype": "success", "is_error": true});
        let (went, ..) = ran("refused", &[vec![said, end]], "").await;
        let Err(Not::View(view)) = went else {
            panic!("{went:?}")
        };
        assert!(view.lines[0].starts_with(words), "{:?}", view.lines);
        assert_eq!(view.main.as_deref(), Some("Retry"));
    }
}

/// AC-9 (R-12): the run before may take a while to go; a program updated meanwhile is not started.
#[tokio::test]
async fn an_update_during_the_wait_starts_nothing() {
    let folder = Folder::new("wait");
    let program = program(&folder.0, &[vec![]], "");
    let spec = spec(&folder.0, program.clone());
    std::fs::write(&program, "#!/bin/sh\necho $$ > pid\n").unwrap();
    let watch = Mutex::new(Watch::new("Sample"));
    let (say, mut heard) = mpsc::channel(32);
    let weak = say.downgrade();
    let drawn: Drawn<'_> = (&watch, &|| {});
    let project = project();
    let went = drive(spec, None, &project, &folder.0, drawn, weak, &mut heard).await;
    assert!(matches!(went, Err(Not::Changed(_))), "{went:?}");
    assert!(!folder.0.join("pid").exists());
}

/// AC-41, AC-42: an object that does not fit, or one with no words in it, is no draft.
#[tokio::test]
async fn a_result_of_another_shape_is_no_draft() {
    for object in [
        json!({"text": "hi"}),
        json!({"body": "  ", "sources": [], "open_questions": []}),
    ] {
        let (went, ..) = ran("shape", &[vec![done(&object)]], "").await;
        let Err(Not::View(view)) = went else {
            panic!("{went:?}")
        };
        assert_eq!(view.title, "The agent did not return a draft");
    }
}

/// AC-46: letting go of the run ends its process, and it gives nothing.
#[tokio::test]
async fn a_run_let_go_of_is_stopped() {
    let folder = Folder::new("stop");
    let program = program(&folder.0, &[vec![]], "echo $$ > pid\nexec sleep 60\n");
    let spec = spec(&folder.0, program);
    let watch = Mutex::new(Watch::new("Sample"));
    let (say, mut heard) = mpsc::channel(32);
    let weak = say.downgrade();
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
        None,
        &project,
        &folder.0,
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

/// AC-46: HyperMe's quit runs no destructor, so it ends the run by its record, and none starts
/// after it. The real program goes on for long after its input and output are closed.
#[tokio::test(flavor = "multi_thread")]
async fn a_quit_ends_the_run() {
    // After a quit no run starts in this process, so this one has a process of its own.
    const ALONE: &str = "HYPERME_TEST_ALONE";
    if std::env::var_os(ALONE).is_none() {
        let alone = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "deep_draft::app::tests::a_quit_ends_the_run"])
            .env(ALONE, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&alone.stdout);
        assert!(alone.status.success(), "{said}");
        assert!(said.contains("1 passed"), "{said}");
        return;
    }
    let folder = Folder::new("quit");
    let program = program(&folder.0, &[vec![]], "echo $$ > pid\nexec sleep 60\n");
    let spec = spec(&folder.0, program);
    let pid = folder.0.join("pid");
    let (_say, mut heard) = mpsc::channel(32);
    let watch = Mutex::new(Watch::new("Sample"));
    let project = project();
    let weak = _say.downgrade();
    let quit = async {
        while std::fs::read_to_string(&pid).unwrap_or_default().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let data = folder.0.clone();
        tokio::task::spawn_blocking(move || super::quit(&data))
            .await
            .unwrap();
        assert!(!alive(&pid));
    };
    let run = drive(
        spec,
        None,
        &project,
        &folder.0,
        (&watch, &|| {}),
        weak,
        &mut heard,
    );
    let (went, ()) = tokio::join!(run, quit);
    assert!(went.is_err());
    std::fs::remove_file(folder.0.join("pid")).unwrap();
    let (went, ..) = ran("after-quit", &[vec![]], "").await;
    assert!(matches!(went, Err(Not::Stopped)), "{went:?}");
}

/// A Claude Code that says its version and who is signed in, and writes down each question.
struct Installed {
    folder: Folder,
    program: PathBuf,
    record: PathBuf,
    account: Account,
}

impl Installed {
    fn new(name: &str) -> Installed {
        let folder = Folder::new(name);
        let program = folder.0.join("claude");
        let installed = Installed {
            record: folder.0.join(CHECKED),
            account: spec(&folder.0, program.clone()).account,
            program,
            folder,
        };
        installed.update("2.1.352");
        installed
    }

    fn update(&self, version: &str) {
        use std::os::unix::fs::PermissionsExt;
        let script = format!(
            "#!/bin/sh\necho \"$1\" >> '{}/asked'\ncase \"$1\" in\n--version) echo '{version} \
             (Claude Code)';;\nauth) echo '{{\"authMethod\": \"claude.ai\"}}';;\nesac\n",
            self.folder.0.display()
        );
        std::fs::write(&self.program, script).unwrap();
        std::fs::set_permissions(&self.program, std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    fn passes(&self) {
        let checked = Checked::of(&self.program, "2.1.352", OURS).unwrap();
        checked.write(&self.record).unwrap();
    }

    async fn look(&self) -> (Ready, Option<(PathBuf, String)>) {
        look(&self.record, &self.account, self.program.to_str()).await
    }

    fn asked(&self) -> String {
        std::fs::read_to_string(self.folder.0.join("asked")).unwrap_or_default()
    }
}

/// AC-8, AC-9 (R-11, R-12): only the program that passed the check can start; another is asked
/// its version and nothing else, and none that is not there is asked anything.
#[tokio::test]
async fn only_a_claude_code_that_passed_the_check_can_start() {
    let claude = Installed::new("look");
    let unchecked = |version: &str| (Ready::Unchecked(Some(version.to_owned())), None);
    assert_eq!(claude.look().await, unchecked("2.1.352"));
    assert_eq!(claude.asked(), "--version\n");
    claude.passes();
    let program = std::fs::canonicalize(&claude.program).unwrap();
    let ready = (
        Ready::Yes(SignIn::Plan),
        Some((program, "2.1.352".to_owned())),
    );
    assert_eq!(claude.look().await, ready);
    claude.update("2.1.353");
    assert_eq!(claude.look().await, unchecked("2.1.353"));
    let nowhere = claude.folder.0.join("nowhere");
    let missing = look(&claude.record, &claude.account, nowhere.to_str()).await;
    assert_eq!(missing, (Ready::Missing, None));
}

/// AC-87 (R-43, R-72): a question starts as a run does, written down while it lives. The note of the question is its own, and a run that lives keeps its own.
#[tokio::test]
async fn a_question_leaves_the_runs_note_alone() {
    let claude = Installed::new("notes");
    let running = claude.folder.0.join(RUNNING);
    std::fs::write(&running, "a run that lives").unwrap();
    let script = format!(
        "#!/bin/sh\nls '{0}' > '{0}/seen'\necho 2.1.352\n",
        claude.folder.0.display()
    );
    std::fs::write(&claude.program, script).unwrap();
    let (ready, _) = claude.look().await;
    assert_eq!(ready, Ready::Unchecked(Some("2.1.352".to_owned())));
    let seen = std::fs::read_to_string(claude.folder.0.join("seen")).unwrap();
    assert!(seen.lines().any(|name| name == ASKING), "{seen}");
    assert!(!claude.folder.0.join(ASKING).exists());
    assert_eq!(
        std::fs::read_to_string(running).unwrap(),
        "a run that lives"
    );
}

/// AC-46 (R-43): a question that hangs is ended with HyperMe, and at the next launch, as a run is.
#[tokio::test(flavor = "multi_thread")]
async fn a_question_left_behind_is_ended() {
    let claude = Installed::new("left");
    let pid = claude.folder.0.join("pid");
    let script = format!("#!/bin/sh\necho $$ > '{}'\nexec sleep 60\n", pid.display());
    std::fs::write(&claude.program, script).unwrap();
    let end = async {
        while std::fs::read_to_string(&pid).unwrap_or_default().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let data = claude.folder.0.clone();
        tokio::task::spawn_blocking(move || end_left(&data))
            .await
            .unwrap()
    };
    let started = Instant::now();
    let ((ready, _), ended) = tokio::join!(claude.look(), end);
    assert!(ended);
    assert!(!alive(&pid));
    assert_eq!(ready, Ready::Unchecked(None));
    assert!(started.elapsed() < QUESTION_LIMIT);
}

/// AC-87 (R-72): when macOS does not let go of it the card says so, at the look and at the start.
#[test]
fn one_that_is_not_let_go_says_so() {
    let line = "Deep tasks can't start safely on this version of macOS, so nothing was started.";
    let why = NotStarted::NotLetGo(std::io::Error::other("no such call"));
    assert_eq!(not_started(&why).1, line);
    let view = start_view(&[project()], 0, &Ready::NotLetGo);
    assert!(view.main.is_none());
    assert_eq!(view.lines, [line]);
}

/// AC-9 (R-12): what changed between the card and the start is not started.
#[tokio::test]
async fn a_change_after_the_start_card_starts_nothing() {
    let claude = Installed::new("changed");
    claude.passes();
    let told = |sign_in| Told {
        projects: vec![project()],
        chosen: 0,
        sign_in,
    };
    let start = async |project: &DeepProject, told: &Told, read: &dyn Fn()| {
        let given = claude.program.to_str();
        let read = async {
            read();
            Ok(())
        };
        as_checked(&claude.record, &claude.account, given, project, told, read).await
    };
    let never = || panic!("the mail was read");
    let changed = |went| assert!(matches!(went, Err(Not::Changed(_))), "{went:?}");
    let (found, ()) = start(&project(), &told(SignIn::Plan), &|| {})
        .await
        .unwrap();
    assert_eq!(found.1, "2.1.352");
    // Another way to pay, or another project, than the card told.
    changed(start(&project(), &told(SignIn::Key), &never).await);
    let other = DeepProject {
        folders: vec!["/other".to_owned()],
        ..project()
    };
    changed(start(&other, &told(SignIn::Plan), &never).await);
    // Updated while the mail is read, then before it.
    let update = || claude.update("2.1.353");
    changed(start(&project(), &told(SignIn::Plan), &update).await);
    changed(start(&project(), &told(SignIn::Plan), &never).await);
}

/// AC-1: with the switch off there is no project to run in, though the config has one.
#[test]
fn the_switch_off_leaves_no_project() {
    let config = |enabled: bool| {
        let text = hyperme_core::config::DEFAULT_CONFIG.replace(
            "[deep_runs]\nenabled = false",
            &format!(
                "[deep_runs]\nenabled = {enabled}\nprojects = [{{ name = \"Sample\", \
                 folders = [\"/sample\"] }}]"
            ),
        );
        Config::parse(&text, Path::new("config.toml")).unwrap()
    };
    assert_eq!(projects_of(&config(true)).unwrap().1[0].name, "Sample");
    assert!(projects_of(&config(false)).is_err());
}

fn read() -> ReadForReply {
    ReadForReply {
        fields: ReplyFields {
            to: vec!["alex@example.test".to_owned()],
            subject: "Re: quillsubject".to_owned(),
            reply_to_message_id: Some("m-2".to_owned()),
            reply_to_differs: false,
        },
        thread: vec![ThreadMessage {
            sender: "Alex <alex@example.test>".to_owned(),
            body: "Which version fixes the quillfeather?".to_owned(),
            ..ThreadMessage::default()
        }],
        account_name: Some("Sam Marrow".to_owned()),
    }
}

/// AC-40 (R-8): the recipients, the subject and the thread are what HyperMe read.
#[test]
fn the_card_goes_where_the_mail_says() {
    let target = Target {
        account: "google:personal".to_owned(),
        thread: "t-1".to_owned(),
        chat: None,
    };
    let reply = deep::DeepReply {
        body: "Hi Alex".to_owned(),
        sources: Vec::new(),
        questions: Vec::new(),
    };
    let watch = Watch::new("Sample");
    let card = card_of(target, "google".to_owned(), read(), reply, watch);
    assert_eq!(card.fields, read().fields);
    assert!(card.thread == read().thread && card.target.thread == "t-1");
    assert_eq!(
        (card.body.as_str(), card.original.as_str()),
        ("Hi Alex", "Hi Alex")
    );
}

/// AC-50 (R-37): whole runs with `marker` in the mail, a tool's arguments and its output, a
/// question and the reply; one ends well and one breaks off. The caller's log sees the app's own
/// part; `what_reads_the_agent_logs_nothing` holds the rest.
pub async fn marked_runs(marker: &str) {
    let file = json!({"file_path": format!("{marker}.md")});
    let question = json!({"questions": [{"question": format!("Is it {marker}?"), "header": "Plan",
        "options": [{"label": marker, "description": marker}, {"label": "B", "description": "b"}],
        "multiSelect": false}]});
    let output = json!({"type": "user", "message": {"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": "c1", "content": marker}]},
        "tool_use_result": {"type": "text", "file": {"filePath": "a.md", "content": marker}}});
    let turns = |last: Value| {
        [
            vec![hook("c1", "Read", &file)],
            vec![
                output.clone(),
                hook("c2", "mcp__fake__send_mail", &json!({"body": marker})),
            ],
            vec![hook("c3", "AskUserQuestion", &question)],
            vec![permission("c3", "AskUserQuestion", &question)],
            vec![last],
        ]
    };
    let reply = done(
        &json!({"body": marker, "sources": [{"what": marker, "why": marker}],
        "open_questions": [marker]}),
    );
    let (went, lines, told) = ran_with("marked", marker, None, &turns(reply), "").await;
    assert_eq!(body(went), marker);
    assert!(lines.iter().any(|line| line.contains(marker)), "{lines:?}");
    assert!(told.contains(marker));
    let broken = json!({"type": "result", "subtype": marker, "is_error": true, "result": marker});
    let (went, ..) = ran_with(
        "broken",
        marker,
        None,
        &turns(broken),
        "echo oops >&2; exit 1",
    )
    .await;
    assert!(went.is_err());
}

/// AC-5 (R-7): nothing of the task is in the arguments or the environment.
#[test]
fn the_command_line_holds_nothing_of_the_mail() {
    use hyperme_core::deep::run::AgentAdapter;
    let folder = Folder::new("line");
    let today = time::macros::date!(2026 - 12 - 23);
    let spec = RunSpec {
        input: deep::parts(&read(), Some("keep it saffron"), today),
        ..spec(&folder.0, folder.0.join("claude"))
    };
    let (command, lines) = Claude::new(spec).unwrap().open();
    let told = format!("{:?} {:?} {}", command.args, command.env, lines.join(" "));
    for private in [
        "quillfeather",
        "quillsubject",
        "alex",
        "saffron",
        "Marrow",
        "style:",
        "Prepare the reply",
    ] {
        assert!(!told.contains(private), "{private}");
    }
}
