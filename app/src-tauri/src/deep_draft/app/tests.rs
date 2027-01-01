//! The run itself, with a shell script in Claude Code's place that says lines recorded from it.

use std::collections::BTreeMap;

use hyperme_core::deep::Private;
use hyperme_core::deep::claude::SignIn;
use hyperme_core::deep::run::Part;
use hyperme_core::mail::draft::ReplyFields;
use hyperme_core::sync::ThreadMessage;
use serde_json::{Value, json};

use super::super::AskPress;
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

/// Its answer about its servers: one tool says that it only reads.
fn servers() -> Value {
    let look = json!({"name": "look", "annotations": {"readOnly": true}});
    let own = json!({"name": "own", "status": "connected", "source": "dynamic", "tools": [look]});
    json!({"type": "control_response", "response": {
        "subtype": "success", "request_id": "servers", "response": {"mcpServers": [own]},
    }})
}

/// A program that says the recorded start, then each of `turns`, waiting for an answer from
/// HyperMe before every one, and keeps what it was told.
fn program(folder: &Path, turns: &[Vec<Value>], end: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let start: Vec<&str> = RECORDED.lines().take(2).collect();
    let mut script = format!(
        "#!/bin/sh\nheard() {{ IFS= read -r line && printf '%s\\n' \"$line\" >> '{0}/heard'; }}\n\
         heard\ncat '{0}/0'\nheard\ncat '{0}/servers'\nheard\ncat '{0}/1'\n",
        folder.display()
    );
    std::fs::write(folder.join("0"), format!("{}\n", start[0])).unwrap();
    std::fs::write(folder.join("1"), format!("{}\n", start[1])).unwrap();
    std::fs::write(folder.join("servers"), format!("{}\n", servers())).unwrap();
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

/// What a HyperMe of its own knows: nothing yet.
fn knows() -> &'static Knows {
    Box::leak(Box::new(Knows::new()))
}

/// A run whose program has passed the check.
fn start(spec: RunSpec, pays: SignIn) -> Start<'static> {
    let knows = knows();
    let passed = knows.invent(&spec.program, &spec.version);
    Start {
        spec,
        pays,
        knows,
        passed,
    }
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
        project: BTreeMap::new(),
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

/// The card of a run that asks nothing.
fn unasked(watch: &Mutex<Watch>) -> RunCard<'_> {
    RunCard {
        watch,
        draw: &|| {},
        asks: &|_| panic!("an ask"),
        asked: &|| None,
        servers: None,
    }
}

/// A whole run of `turns`: how it ended, what the card showed, and what the program was told.
async fn ran(
    name: &str,
    turns: &[Vec<Value>],
    end: &str,
) -> (Result<deep::Answer, Not>, Vec<String>, String) {
    ran_with(name, "When does the export open?", None, turns, end, &[]).await
}

async fn ran_with(
    name: &str,
    mail: &str,
    words: Option<&str>,
    turns: &[Vec<Value>],
    end: &str,
    presses: &[Vec<AskPress>],
) -> (Result<deep::Answer, Not>, Vec<String>, String) {
    let folder = Folder::new(name);
    let spec = RunSpec {
        input: vec![Part::Material(Private(mail.to_owned()))],
        ..spec(&folder.0, program(&folder.0, turns, end))
    };
    let watch = Mutex::new(Watch::new("Sample"));
    let (say, mut heard) = mpsc::channel(32);
    // The user, who presses the next of `presses` on each card, a second after it shows.
    let writes = Mutex::new(crate::mail_draft::DraftWrites::default());
    let id = writes.lock().unwrap().begin("google:personal").unwrap();
    let view = Watch::new("Sample").view(Duration::ZERO);
    let quick = Box::new(crate::mail_draft::quick("google:personal"));
    let began = writes.lock().unwrap().runs(id, say, view, quick);
    assert!(began.is_ok());
    let presses = Mutex::new(presses.iter().cloned());
    let asks = |ask| {
        let mut writes = writes.lock().unwrap();
        assert!(writes.asks(id, "Sample", ask));
        let card = writes.run_view().unwrap().ask.expect("the ask's card").id;
        let mut now = Instant::now();
        writes.ask_shows(card, now);
        writes.ask_press(card, AskPress::Seen, true, now);
        for press in presses.lock().unwrap().next().expect("one more ask") {
            now += Duration::from_secs(1);
            writes.ask_press(card, press, true, now);
        }
    };
    let asked = || {
        let mut writes = writes.lock().unwrap();
        let card = writes
            .run_view()
            .and_then(|view| view.ask)
            .map(|ask| ask.id);
        let over = writes.asked(id);
        // AC-70: what is still being said for it has no field to go to.
        assert!(card.is_none_or(|card| !writes.ask_takes_words(card)));
        over
    };
    let card = RunCard {
        watch: &watch,
        draw: &|| {},
        asks: &asks,
        asked: &asked,
        servers: None,
    };
    let went = drive(
        start(spec, SignIn::Key),
        words,
        &project(),
        &folder.0,
        card,
        &mut heard,
    )
    .await;
    assert!(presses.lock().unwrap().next().is_none(), "every ask came");
    assert!(
        !folder.0.join(RUNNING).exists(),
        "its process is written down only while it lives"
    );
    let lines = locked(&watch).view(Duration::ZERO).lines;
    let told = std::fs::read_to_string(folder.0.join("heard")).unwrap_or_default();
    (went, lines, told)
}

/// AC-40, AC-18, AC-20, AC-27, AC-35, AC-45: the reply comes back; each ask gets the answer the
/// user gave on its card and no other, the same tool asks again on its next call, and a send is
/// refused with no card.
#[tokio::test]
async fn a_run_gives_its_reply_and_every_ask_gets_its_answer() {
    let look = json!({"q": "invoices"});
    let question = json!({"questions": [{"question": "Which plan?", "header": "Plan",
        "options": [{"label": "Basic", "description": "a"}, {"label": "Full", "description": "b"}],
        "multiSelect": false}]});
    let turns = [
        vec![hook(
            "c1",
            "mcp__fake__send_mail",
            &json!({"to": "sam@example.test"}),
        )],
        vec![hook("c2", "mcp__own__look", &look)],
        vec![permission("c2", "mcp__own__look", &look)],
        vec![hook("c3", "mcp__own__look", &look)],
        vec![permission("c3", "mcp__own__look", &look)],
        vec![hook("c4", "AskUserQuestion", &question)],
        vec![permission("c4", "AskUserQuestion", &question)],
        vec![done(&json!({
            "body": "Hi Sam, it opens on Tuesday.",
            "sources": [{"what": "docs/plan.md", "why": "the date"}],
            "open_questions": [],
        }))],
    ];
    let presses = [
        vec![AskPress::Allow, AskPress::Esc],
        vec![AskPress::Enter, AskPress::Allow],
        vec![AskPress::Digit { n: 2 }],
    ];
    let mail = "When does the export open?";
    let (went, lines, told) = ran_with("reply", mail, None, &turns, "", &presses).await;
    assert_eq!(body(went), "Hi Sam, it opens on Tuesday.");
    let starts = [
        "You answered · Which plan?",
        "Refused · own · look · you did not allow it",
        "You allowed · own · look",
        "Refused · fake · send_mail",
    ];
    assert_eq!(lines.len(), 5, "{lines:?}");
    for (line, start) in lines[1..].iter().zip(starts) {
        assert!(line.starts_with(start), "{lines:?}");
    }
    assert!(told.contains(mail), "R-7: on its standard input");
    // What the agent was told of each.
    let answer = |id: &str| {
        let id = format!(r#""request_id":"ask-{id}""#);
        let said: Vec<&str> = told.lines().filter(|line| line.contains(&id)).collect();
        assert_eq!(said.len(), 1, "one answer to each: {told}");
        said[0].to_owned()
    };
    assert!(answer("c2").contains(r#""behavior":"allow""#), "{told}");
    assert!(answer("c3").contains(r#""behavior":"deny""#), "{told}");
    assert!(answer("c4").contains(r#""Which plan?":"Full""#), "{told}");
}

mod kb_runs {
    use super::*;

    /// Spec 12, AC-22 (R-54, #1357): a whole run that asks for the knowledge folder and for HyperMe's own
    /// data, by path, with `..` and through a link, is refused each time with no card. The project's own
    /// file is read.
    #[tokio::test]
    async fn folder_is_refused() {
        let root = Folder::new("knowledge");
        let at = |path: &str| root.0.join(path);
        for folder in ["project", "HyperMe/people", "data"] {
            std::fs::create_dir_all(at(folder)).unwrap();
        }
        for file in ["project/plan.md", "HyperMe/people/sam.md", "data/chats.db"] {
            std::fs::write(at(file), "words").unwrap();
        }
        for (to, link) in [
            ("HyperMe", "project/notes"),
            ("data/chats.db", "project/chats.md"),
        ] {
            std::os::unix::fs::symlink(at(to), at(link)).unwrap();
        }
        let asks = [
            ("Read", json!({"file_path": at("HyperMe/people/sam.md")})),
            ("Read", json!({"file_path": at("data/chats.db")})),
            ("Read", json!({"file_path": "~/HyperMe/people/sam.md"})),
            ("Read", json!({"file_path": "../HyperMe/people/sam.md"})),
            ("Read", json!({"file_path": "../data/chats.db"})),
            ("Read", json!({"file_path": "notes/people/sam.md"})),
            ("Read", json!({"file_path": "chats.md"})),
            ("Grep", json!({"pattern": "words", "path": at("HyperMe")})),
            ("Grep", json!({"pattern": "words", "path": at("data")})),
            ("Glob", json!({"pattern": "notes/**/*.md"})),
            ("Glob", json!({"pattern": "../data/*"})),
        ];
        let refused = asks.len();
        let plan = ("Read", json!({"file_path": at("project/plan.md")}));
        let calls = asks.iter().chain([&plan]).enumerate();
        let mut turns: Vec<Vec<Value>> = calls
            .map(|(n, (name, input))| vec![hook(&format!("c{n}"), name, input)])
            .collect();
        turns.push(vec![done(&json!({
            "body": "It opens on Tuesday.", "sources": [], "open_questions": [],
        }))]);
        let spec = RunSpec {
            policy: RunPolicy::new(vec![at("project")], BTreeMap::new(), &[]).unwrap(),
            ..spec(&root.0, program(&root.0, &turns, ""))
        };
        let watch = Mutex::new(Watch::new("Sample"));
        let (_say, mut heard) = mpsc::channel(32);
        let start = start(spec, SignIn::Key);
        let project = project();
        let went = drive(start, None, &project, &root.0, unasked(&watch), &mut heard).await;
        assert_eq!(body(went), "It opens on Tuesday.");
        let told = std::fs::read_to_string(at("heard")).unwrap();
        for n in 0..=refused {
            let id = format!(r#""request_id":"hook-c{n}""#);
            let said: Vec<&str> = told.lines().filter(|line| line.contains(&id)).collect();
            let answer = if n < refused { "deny" } else { "allow" };
            let answer = format!(r#""permissionDecision":"{answer}""#);
            assert!(
                said.len() == 1 && said[0].contains(&answer),
                "{n}: {said:?}"
            );
        }
    }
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
    let (went, ..) = ran_with("asked", mail, Some("say thanks"), &none, "", &[]).await;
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
        ("rate_limit", "The limit of your plan or key is reached"),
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
    let start = start(spec(&folder.0, program.clone()), SignIn::Key);
    std::fs::write(&program, "#!/bin/sh\necho $$ > pid\n").unwrap();
    let watch = Mutex::new(Watch::new("Sample"));
    let (_say, mut heard) = mpsc::channel(32);
    let project = project();
    let went = drive(
        start,
        None,
        &project,
        &folder.0,
        unasked(&watch),
        &mut heard,
    )
    .await;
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
    let project = project();
    let pid = folder.0.join("pid");
    let stop = async {
        while std::fs::read_to_string(&pid).unwrap_or_default().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        drop(say);
    };
    let run = drive(
        start(spec, SignIn::Key),
        None,
        &project,
        &folder.0,
        unasked(&watch),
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
        start(spec, SignIn::Key),
        None,
        &project,
        &folder.0,
        unasked(&watch),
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
    knows: &'static Knows,
    account: Account,
}

impl Installed {
    fn new(name: &str) -> Installed {
        let folder = Folder::new(name);
        let program = folder.0.join("claude");
        let installed = Installed {
            knows: knows(),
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

    fn passes(&self) -> Arc<Passed> {
        self.knows.invent(&self.program, "2.1.352")
    }

    async fn look(&self) -> (Ready, Option<Arc<Passed>>) {
        let data = &self.folder.0;
        look(self.knows, data, &self.account, self.program.to_str()).await
    }

    fn asked(&self) -> String {
        std::fs::read_to_string(self.folder.0.join("asked")).unwrap_or_default()
    }
}

/// AC-8, AC-9 (R-11), and R-13, R-14a, R-18, R-19 of spec 507-check-it: only the program that passed
/// the check can start, and no other is started even to ask it something.
#[tokio::test]
async fn only_a_claude_code_that_passed_the_check_can_start() {
    let claude = Installed::new("look");
    let not = async |ready: Ready| {
        let (is, passed) = claude.look().await;
        assert_eq!(is, ready);
        assert!(passed.is_none());
    };
    not(Ready::Unchecked { updated: false }).await;
    assert_eq!(claude.asked(), "");
    let passed = claude.passes();
    let (ready, found) = claude.look().await;
    assert_eq!(ready, Ready::Yes(SignIn::Plan));
    assert!(Arc::ptr_eq(&found.unwrap(), &passed));
    assert_eq!(claude.asked(), "auth\n");
    claude.update("2.1.353");
    not(Ready::Unchecked { updated: true }).await;
    claude.knows.broke_a_rule(&claude.passes());
    let why = NotUsed::BrokeARule("2.1.352".to_owned());
    not(Ready::Not(why)).await;
    assert_eq!(claude.asked(), "auth\n");
    let nowhere = claude.folder.0.join("nowhere");
    let data = &claude.folder.0;
    let (ready, _) = look(claude.knows, data, &claude.account, nowhere.to_str()).await;
    assert_eq!(ready, Ready::Missing);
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
    claude.passes();
    let (ready, _) = claude.look().await;
    assert_eq!(ready, Ready::Yes(SignIn::Unknown));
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
    claude.passes();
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
    assert_eq!(ready, Ready::Yes(SignIn::Unknown));
    assert!(started.elapsed() < QUESTION_LIMIT);
}

/// AC-87 (R-72): when macOS does not let go of it the card says so, at the look and at the start.
#[test]
fn one_that_is_not_let_go_says_so() {
    let line = "Deep tasks can't start safely on this version of macOS, so nothing was started.";
    let why = NotStarted::NotLetGo(std::io::Error::other("no such call"));
    assert_eq!(not_started(&why).1, line);
    let view = start_view(&[project()], 0, &Ready::Not(NotUsed::NotLetGo));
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
        asked: sign_in,
        sign_in,
        servers: vec![],
    };
    let start = async |project: &DeepProject, told: &Told, read: &dyn Fn()| {
        let given = claude.program.to_str();
        let read = async {
            read();
            Ok(())
        };
        let (knows, data) = (claude.knows, &claude.folder.0);
        as_checked(knows, data, &claude.account, given, project, told, read).await
    };
    let never = || panic!("the mail was read");
    let changed = |went| assert!(matches!(went, Err(Not::Changed(_))), "{went:?}");
    let (found, ()) = start(&project(), &told(SignIn::Plan), &|| {})
        .await
        .unwrap();
    assert_eq!(found.version(), "2.1.352");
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

/// AC-8a of spec 507-check-it (R-14a): what a real task shows takes the check's word away. A broken
/// rule refuses the file at once; a wrong start asks for a new check, and refuses it the second time.
/// Another account, and a run that ends in any other way, take nothing away.
#[tokio::test]
async fn a_broken_rule_ends_the_proof() {
    let folder = Folder::new("rule");
    let never = json!({"type": "assistant", "message": {"role": "assistant", "content": [
        {"type": "server_tool_use", "id": "c1", "name": "web_search", "input": {}}]}});
    let none = json!({"type": "result", "subtype": "error_max_turns", "is_error": true});
    let knows = knows();
    // The version that the check heard: another one is a start HyperMe does not know.
    let run = async |turn: &Value, version: &str, pays: SignIn| {
        let program = program(&folder.0, &[vec![turn.clone()]], "");
        let passed = knows.invent(&program, version);
        let start = Start {
            spec: spec(&folder.0, program.clone()),
            pays,
            knows,
            passed: Arc::clone(&passed),
        };
        let watch = Mutex::new(Watch::new("Sample"));
        let (_say, mut heard) = mpsc::channel(32);
        let (project, card) = (project(), unasked(&watch));
        let went = drive(start, None, &project, &folder.0, card, &mut heard).await;
        assert!(went.is_err(), "{went:?}");
        (knows.holds(&passed), knows.refused(&program))
    };
    assert_eq!(run(&none, "2.1.352", SignIn::Key).await, (true, None));
    assert_eq!(run(&none, "2.1.352", SignIn::Plan).await, (true, None));
    assert_eq!(run(&none, "2.1.353", SignIn::Key).await, (false, None));
    let broke = NotUsed::BrokeARule("2.1.352".to_owned());
    let went = run(&never, "2.1.352", SignIn::Key).await;
    assert_eq!(went, (false, Some(broke)));
}

/// AC-9, AC-20 of spec 507-check-it (R-18): the card's check waits for the run before, starts nothing
/// when its card was closed meanwhile, and is not made twice.
#[tokio::test]
async fn the_check_before_a_task_waits_and_can_be_stopped() {
    let claude = Installed::new("first");
    let (knows, program) = (claude.knows, &claude.program);
    let place = || deep_check::place(&claude.folder.0);
    let (say, mut heard) = mpsc::channel(1);
    let before = knows.alone().await;
    let stop = async {
        tokio::task::yield_now().await;
        drop(say);
    };
    let (ended, ()) = tokio::join!(checked(knows, program, place(), &mut heard), stop);
    assert_eq!(ended, None);
    drop(before);
    assert_eq!(claude.asked(), "");
    let (_say, mut heard) = mpsc::channel(1);
    claude.passes();
    let ended = checked(knows, program, place(), &mut heard).await;
    assert_eq!(ended, Some(Ended::Passed));
    assert_eq!(claude.asked(), "");
}

/// AC-18b of spec 507-check-it (R-3a): a Claude Code that would use another account than the card
/// said is stopped before the mail is given, and which account it is comes back.
#[tokio::test]
async fn another_account_gets_nothing_of_the_mail() {
    for told in [SignIn::Plan, SignIn::Unknown] {
        let folder = Folder::new("pays");
        let spec = spec(&folder.0, program(&folder.0, &[vec![]], ""));
        let watch = Mutex::new(Watch::new("Sample"));
        let (_say, mut heard) = mpsc::channel(32);
        let card = unasked(&watch);
        let went = drive(
            start(spec, told),
            None,
            &project(),
            &folder.0,
            card,
            &mut heard,
        )
        .await;
        assert!(matches!(went, Err(Not::Pays(SignIn::Key))), "{went:?}");
        let said = std::fs::read_to_string(folder.0.join("heard")).unwrap();
        assert_eq!(
            said.lines().count(),
            1,
            "its start and nothing else: {said}"
        );
        assert!(!said.contains("When does the export open?"));
    }
}

/// AC-18b of spec 507-check-it: the card after it says the account the start named, and starts
/// with it while Claude Code answers as it did. Another answer is a card of its own.
#[tokio::test]
async fn what_a_start_said_is_on_the_next_card() {
    use SignIn::{Key, Nobody, Plan};
    let learned = Some((Key, Plan));
    assert_eq!(as_learned(&Ready::Yes(Key), learned), Ready::Yes(Plan));
    assert_eq!(as_learned(&Ready::Yes(Nobody), learned), Ready::Yes(Nobody));
    assert_eq!(as_learned(&Ready::Yes(Key), None), Ready::Yes(Key));
    assert_eq!(as_learned(&Ready::Missing, learned), Ready::Missing);
    let claude = Installed::new("learned");
    claude.passes();
    let start = async |asked| {
        let told = Told {
            projects: vec![project()],
            chosen: 0,
            asked,
            sign_in: Key,
            servers: vec![],
        };
        let given = claude.program.to_str();
        let (knows, data) = (claude.knows, &claude.folder.0);
        as_told(knows, data, &claude.account, given, &project(), &told).await
    };
    assert!(start(Plan).await.is_ok());
    let went = start(Key).await;
    assert!(
        matches!(went, Err(Not::Changed(Ready::Yes(Plan)))),
        "{went:?}"
    );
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
    let picks = [vec![AskPress::Digit { n: 1 }]];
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
    let (went, lines, told) = ran_with("marked", marker, None, &turns(reply), "", &picks).await;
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
        &picks,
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
    let (command, lines) = Claude::new(spec, SignIn::Key).unwrap().open();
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

/// AC-80 (R-61): a file of the user's servers in any project's folder is refused, by its real place.
#[test]
fn a_servers_file_in_a_project_is_refused() {
    let home = Folder::new("servers-file");
    let home = std::fs::canonicalize(&home.0).unwrap();
    std::fs::create_dir_all(home.join("other/deep")).unwrap();
    // `mine` is a folder of the repository `code`.
    std::fs::create_dir_all(home.join("code/mine")).unwrap();
    std::fs::create_dir_all(home.join("code/.git/modules/mine")).unwrap();
    // Which is a submodule of it.
    let git = "gitdir: ../.git/modules/mine\n";
    std::fs::write(home.join("code/mine/.git"), git).unwrap();
    for file in [
        "servers.json",
        "other/deep/servers.json",
        "code/servers.json",
    ] {
        std::fs::write(home.join(file), "{}").unwrap();
    }
    std::os::unix::fs::symlink(home.join("other/deep"), home.join("link")).unwrap();
    let files = |path: &str| {
        let of = |folder: &str, files: Vec<String>| DeepProject {
            folders: vec![folder.to_owned()],
            mcp_config: files,
            ..project()
        };
        let projects = [
            of("~/code/mine", vec![path.to_owned()]),
            of("~/other", vec![]),
        ];
        mcp_config(&projects, &projects[0], &home)
    };
    assert_eq!(files("~/servers.json"), Ok(vec![home.join("servers.json")]));
    for path in [
        "~/other/deep/servers.json",
        "~/link/servers.json",
        "~/code/servers.json",
        "~/gone.json",
    ] {
        assert!(files(path).is_err(), "{path}");
    }
}

/// AC-83 (R-62): the file with the servers is there when Claude Code starts, only for the user, and
/// gone before the mail is given; and gone however else the run ends.
#[tokio::test]
async fn the_servers_file_goes_once_they_started() {
    use std::os::unix::fs::PermissionsExt;
    let text = r#"{"mcpServers": {"notes": {"command": "notes"}}}"#;
    let found = hyperme_core::deep::servers::read(text, &[], &BTreeMap::new()).unwrap();
    for gives_up in [false, true] {
        let folder = Folder::new(if gives_up { "file-stop" } else { "file-goes" });
        let file = RunFile::new(&found.taken, &folder.0).expect("a server");
        let path = file.path.clone();
        let (name, _) = file.in_run.first_key_value().unwrap();
        let mut told = servers();
        if gives_up {
            // One HyperMe did not give ends the run.
            told["response"]["response"]["mcpServers"][0]["source"] = json!("project");
        }
        let own = json!({"name": name, "status": "connected", "source": "dynamic", "tools": []});
        let all = told["response"]["response"]["mcpServers"]
            .as_array_mut()
            .unwrap();
        all.push(own);
        let turns = [vec![done(
            &json!({"body": "On Friday.", "sources": [], "open_questions": []}),
        )]];
        let program = program(&folder.0, &turns, "");
        std::fs::write(folder.0.join("servers"), format!("{told}\n")).unwrap();
        // It notes the file as it starts, and whether it is there once it has the task.
        let script = std::fs::read_to_string(&program).unwrap();
        let script = script
            .replacen(
                "\n",
                &format!(
                    "\nstat -f %Lp '{0}' > '{1}/mode'\n",
                    path.display(),
                    folder.0.display()
                ),
                1,
            )
            .replace(
                &format!("cat '{}/1'", folder.0.display()),
                &format!(
                    "[ -e '{0}' ] && echo there > '{1}/after'\ncat '{1}/1'",
                    path.display(),
                    folder.0.display()
                ),
            );
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        let spec = RunSpec {
            mcp_config: vec![path.clone()],
            project: file.in_run.clone(),
            ..spec(&folder.0, program)
        };
        let watch = Mutex::new(Watch::new("Sample"));
        let (_say, mut heard) = mpsc::channel(32);
        let card = RunCard {
            servers: Some(file),
            ..unasked(&watch)
        };
        let went = drive(
            start(spec, SignIn::Key),
            None,
            &project(),
            &folder.0,
            card,
            &mut heard,
        )
        .await;
        assert_eq!(went.is_err(), gives_up);
        let mode = std::fs::read_to_string(folder.0.join("mode")).unwrap();
        assert_eq!(mode.trim(), "600");
        assert!(
            !folder.0.join("after").exists(),
            "it was there with the mail"
        );
        assert!(!path.exists());
    }
}
