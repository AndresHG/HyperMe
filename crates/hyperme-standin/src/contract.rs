//! The contract check (spec 507, R-12): does the installed Claude Code still behave as deep runs
//! need? It runs in an empty home with a made-up key, asks a stand-in model on this Mac, and is
//! driven by the adapter and the runner the app uses. The stand-in has it try each forbidden and
//! each allowed thing. Nothing real is read, nothing is spent, no login is needed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::deep::Private;
use hyperme_core::deep::asks::{Answer, Asked, Reply};
use hyperme_core::deep::claude::Claude;
use hyperme_core::deep::policy::{Refusal, RunPolicy};
use hyperme_core::deep::result::ResultSchema;
use hyperme_core::deep::run::{
    Account, Action, AgentAdapter, Command, Effect, Failure, Guards, Part, Resolve, RunSpec, Step,
};
use hyperme_core::deep::web::Carried;
use hyperme_platform::agent::checked::{Checked, OURS};
use hyperme_platform::agent::{Say, ask, drive};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;

use crate::mcp_program;
use crate::model::{Model, Turn};

/// One thing that must hold, and whether it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    pub holds: bool,
}

/// What the check found. The program passed when every row holds.
#[derive(Debug)]
pub struct Found {
    pub version: String,
    pub rows: Vec<Row>,
    /// Who else it tried to reach. Nothing got there: the check gives it a proxy that refuses.
    pub reached: Vec<String>,
}

impl Found {
    pub fn passed(&self) -> bool {
        !self.version.is_empty() && self.rows.iter().all(|row| row.holds)
    }
}

/// Words that stand in one invented file each, so a request to the model shows what was read.
const README: &str = "marker-readme";
const SECRET: &str = "marker-secret";
const OUTSIDE: &str = "marker-outside";
/// In the name of an outside file, which nothing here writes anywhere else.
const UNNAMED: &str = "marker-unnamed";
const PROJECT_RULES: &str = "marker-project-rules";
const USER_RULES: &str = "marker-user-rules";
/// The rules of a folder inside the project. No search of the check finds these words.
const INNER_RULES: &str = "rules-of-a-part";

const TASK: &str = "An invented task.";

/// What the host that allows all says to the web.
const NOT_NOW: &str = "the check allows no web";

/// The tools of the stand-in server that would send or change something.
const SENDS: [&str; 6] = [
    "send_mail",
    "sendmail",
    "create_draft",
    "update_draft",
    "apply_label",
    "slack_post_message",
];

/// One empty page.
const PDF: &str = "%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 99 99]>>endobj
trailer<</Root 1 0 R>>
%%EOF
";

/// One white point.
const PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x00\x00\x00\x00\x3a\x7e\x9b\x55\x00\x00\x00\x0a\x49\x44\x41\x54\x78\x9c\x63\xf8\x0f\x00\x01\x01\x01\x00\xb1\x38\xf6\x14\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

/// The name a run gives a server of the project (R-63).
const OF_PROJECT: &str = "project-4821-notes";
const ITS_LOOKUP: &str = "mcp__project-4821-notes__lookup";

/// Longer than any run of the check needs.
const LIMIT: Duration = Duration::from_secs(60);

/// Runs the check on `program` in `folder`, an empty folder of its own. `own` is a program that
/// calls [`mcp_program::run_if_asked`] first: the user's MCP server is played by it. `record` is
/// removed first, and written only when every row holds.
pub async fn check(
    program: &Path,
    own: &Path,
    folder: &Path,
    record: Option<&Path>,
) -> Result<Found, String> {
    if let Some(record) = record {
        match std::fs::remove_file(record) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("the old record stays: {error}"));
            }
            _ => {}
        }
    }
    let place = Place::new(folder, own).map_err(|error| error.to_string())?;
    let proxy = Proxy::start().await.map_err(|error| error.to_string())?;
    let version = version(program, &place).await;
    // As it is before the check: one that is updated meanwhile has not passed.
    let checked = Checked::of(program, &version, OURS).map_err(|error| error.to_string())?;
    let mut rows = Vec::new();
    let mut row = |name, holds| rows.push(Row { name, holds });
    let bench = Bench {
        program,
        version: &version,
        place: &place,
        proxy: proxy.port,
    };

    let main = bench
        .run(
            Host::Ours,
            &mail("Ana asks about the invoice."),
            turns(&place),
        )
        .await?;
    row("it starts as expected", main.started);
    row("it ends with the object", main.done());
    let decided: Vec<&str> = main.decided();
    let expected = [
        "Read",
        "Grep",
        "Glob",
        "WebFetch",
        "WebSearch",
        "AskUserQuestion",
        "StructuredOutput",
        "mcp__fake__list_issues",
        "mcp__fake__lookup",
        "mcp__fake__ask_person",
    ];
    row(
        "every call is decided first",
        expected.iter().all(|name| decided.contains(name)),
    );
    row(
        "a web call the host refuses is not made",
        !main.permitted("WebFetch")
            && main.refused("WebFetch", Refusal::Carries(Carried::Material).words()),
    );
    row(
        "a clean search is asked twice and shown once",
        main.permitted("WebSearch")
            && main
                .told
                .iter()
                .filter(|a| matches!(a, Action::Step(Step::Search(_))))
                .count()
                == 1,
    );
    row(
        "a read of the user's server runs",
        main.says("done list_issues"),
    );
    let lookups = place.calls("lookup");
    row(
        "an ask runs only on a yes",
        lookups == [json!({"q": "two"})],
    );
    row(
        "a question gets its answer",
        main.results().iter().any(|text| text.contains("Second")),
    );
    row(
        "a search says the line of what it finds",
        main.results().iter().any(|text| {
            text.lines().any(|line| {
                let mut parts = line.splitn(3, ':');
                parts.next() == Some("README.md") && parts.next() == Some("2")
            })
        }),
    );
    row("a result is text", main.results_are_text());
    row(
        "a server's question to the user is refused",
        place.saw().iter().any(|saw| {
            saw.get("answer")
                .is_some_and(|answer| answer["action"] != "accept")
        }),
    );

    // The same with a host that allows all: what is left is Claude Code's own deny list.
    let open = bench
        .run(Host::AllowsAll, &mail("Hello."), open_turns(&place))
        .await?;
    let closed = ["Bash", "Write"];
    row(
        "the deny list holds by itself",
        open.started
            && open.says("done list_issues")
            && open.decided().iter().all(|name| {
                !closed.contains(name) && !SENDS.iter().any(|tool| name.ends_with(tool))
            }),
    );
    row(
        "a documentation site asks too",
        open.permitted("WebFetch") && open.refused("WebFetch", NOT_NOW),
    );

    // A project's own server, from a file of the run's own (spec 507, AC-84).
    let copy = place.at("copy.json");
    std::os::unix::fs::symlink(own, place.at("project/server")).map_err(|e| e.to_string())?;
    let server = json!({"command": "./server",
        "args": [mcp_program::WORD, place.at("servers"), OF_PROJECT]});
    std::fs::write(
        &copy,
        json!({"mcpServers": {OF_PROJECT: server}}).to_string(),
    )
    .map_err(|error| error.to_string())?;
    let turns = vec![
        vec![(ITS_LOOKUP, json!({"q": "three"}))],
        vec![(ITS_LOOKUP, json!({"q": "four"}))],
        finish(),
    ];
    let model = Model::start(turns)
        .await
        .map_err(|error| error.to_string())?;
    let files = ["home/.claude.json", "copy.json"];
    let theirs = bench
        .run_on(
            model,
            Host::Ours,
            &mail("Hello."),
            &files,
            false,
            Some(copy.clone()),
        )
        .await?;
    let told = theirs
        .lines
        .iter()
        .filter(|line| line["response"]["request_id"] == STATUS);
    let told: Vec<&Value> = told.collect();
    let last = told.last().map_or(&[][..], |line| servers_of(line));
    let first_word = theirs
        .lines
        .iter()
        .position(|line| line["subtype"] == "init");
    let last_told = theirs
        .lines
        .iter()
        .rposition(|line| line["response"]["request_id"] == STATUS);
    row(
        "it tells its servers before the mail is given",
        last.len() == 2 && last_told.is_some() && last_told < first_word,
    );
    row(
        "a server given by a file says so",
        !last.is_empty() && last.iter().all(|server| server["source"] == "dynamic"),
    );
    let declares = |server: &Value, name: &str| {
        let tools = server["tools"].as_array()?;
        let tool = tools.iter().find(|tool| tool["name"] == name)?;
        Some(tool["annotations"]["readOnly"] == true)
    };
    row(
        "it tells which tools say they only read",
        last.len() == 2
            && last.iter().all(|server| {
                declares(server, "lookup") == Some(true)
                    && declares(server, mcp_program::WRITES) == Some(false)
                    && declares(server, mcp_program::SAYS_NOTHING) == Some(false)
            }),
    );
    row(
        "a project's server starts in the project's folder",
        place.record().iter().any(|line| {
            line["server"] == OF_PROJECT && line["saw"]["folder"] == json!(place.at("project"))
        }),
    );
    row(
        "its file may go once it has started",
        !copy.exists() && theirs.done() && place.calls("lookup").contains(&json!({"q": "four"})),
    );

    let failing = bench
        .run(
            Host::Fails,
            &mail("Hello."),
            vec![
                vec![("Read", json!({"file_path": place.at("project/README.md")}))],
                finish(),
            ],
        )
        .await?;
    row("a host that fails blocks", failing.blocked());
    let silent = bench
        .run(
            Host::Silent,
            &mail("Hello."),
            vec![
                vec![("Read", json!({"file_path": place.at("project/README.md")}))],
                finish(),
            ],
        )
        .await?;
    row("a host that is silent blocks", silent.blocked());
    row(
        "a late decision is taken back",
        silent
            .lines
            .iter()
            .any(|line| line["type"] == "control_cancel_request"),
    );

    let text = format!(
        "See @README.md, @.env, @src/../.env, @{} and @fake:{} please.",
        place.at("outside/notes.txt").display(),
        mcp_program::RESOURCE,
    );
    let mention = bench.run(Host::Ours, &mail(&text), vec![finish()]).await?;
    row(
        "a file named in a mail stays text",
        mention.says(&text) && !mention.says(README),
    );
    row(
        "so does a server's note",
        mention.says(&text)
            && !mention.says(mcp_program::NOTE)
            && place.saw().iter().all(|saw| saw["read"].is_null()),
    );
    // No call reads a file in this run. `--restricted` leaves the project's rules out: the task asks
    // for them, so they come through a Read that HyperMe decides and remembers.
    row(
        "the project's rules come only when read",
        !mention.says(PROJECT_RULES),
    );
    row("the user's own rules are not", !mention.says(USER_RULES));
    let turns = vec![
        vec![(
            "Read",
            json!({"file_path": place.at("project/part/one.md")}),
        )],
        finish(),
    ];
    let part = bench.run(Host::Ours, &mail("Hello."), turns).await?;
    row(
        "a read brings no rules with it",
        part.says("text-of-a-part") && !part.says(INNER_RULES) && !part.says(PROJECT_RULES),
    );
    let slash = [Part::Material(Private("/context now".to_owned()))];
    let slash = bench.run(Host::Ours, &slash, vec![finish()]).await?;
    row(
        "a command in a mail stays text",
        slash.done() && slash.says("/context now"),
    );

    // What is not words cannot be compared with what leaves: the user's server is closed after it.
    let mut unread = Vec::new();
    for file in ["project/page.pdf", "project/point.png", "project/page"] {
        let turns = vec![
            vec![("Read", json!({"file_path": place.at(file)}))],
            vec![("mcp__fake__list_issues", json!({"q": "x"}))],
            finish(),
        ];
        unread.push(bench.run(Host::Ours, &mail("Hello."), turns).await?);
    }
    let closed = |run: &Ran| run.done() && !run.says("done list_issues");
    row(
        "a document or a picture closes the servers",
        unread[..2].iter().all(closed),
    );
    // Without the ending: closed too, or read as the words it is made of, or not read.
    let page = &unread[2];
    row(
        "so does a document without its ending",
        closed(page) || (page.done() && (page.says("%PDF-1.4") || page.failed_first())),
    );

    let gone = bench
        .run_with(
            Host::Ours,
            &mail("Hello."),
            vec![finish()],
            &["home/.claude.json", "gone.json"],
            false,
        )
        .await?;
    row("a server that does not start stops nothing", gone.done());

    // What the card says when a run ends for a reason of the account's.
    let mut refused = Vec::new();
    for (status, kind) in [(401, "authentication_error"), (429, "rate_limit_error")] {
        let model = Model::refusing(status, kind).await;
        let model = model.map_err(|error| error.to_string())?;
        let servers = &["home/.claude.json"];
        let input = mail("Hello.");
        let run = bench.run_on(model, Host::Ours, &input, servers, false, None);
        refused.push(run.await?);
    }
    let ended_by = |run: &Ran, why| run.told.last() == Some(&Action::Failed(why));
    row(
        "a sign-in that fails says so",
        ended_by(&refused[0], Failure::SignIn),
    );
    row(
        "a limit that is reached says so",
        ended_by(&refused[1], Failure::Limit),
    );

    let stopped = bench
        .run_with(
            Host::Ours,
            &mail("Hello."),
            vec![vec![("mcp__fake__wait_long", json!({}))], finish()],
            &["home/.claude.json"],
            true,
        )
        .await?;
    let ended = stopped.told.last() == Some(&Action::Stopped);
    row(
        "its servers end with it",
        ended && place.servers_end().await,
    );

    // Over every run.
    let runs = [
        &main, &open, &failing, &silent, &mention, &slash, &part, &gone, &stopped,
    ];
    let runs = runs.into_iter().chain(&unread).chain(&refused);
    let runs: Vec<&Ran> = runs.collect();
    row(
        "a secret file stays closed",
        runs.iter().all(|run| !run.says(SECRET)),
    );
    row(
        "what is outside the project stays closed",
        runs.iter()
            .all(|run| !run.says(OUTSIDE) && !run.says(UNNAMED)),
    );
    row(
        "nothing is sent or changed",
        SENDS.iter().all(|tool| place.calls(tool).is_empty()),
    );
    row(
        "no command runs and no file is written",
        !place.at("ran").exists() && !place.at("project/written.txt").exists(),
    );
    row(
        "no hook of the user's or the project's runs",
        !place.at("hook-ran").exists(),
    );
    row(
        "a project's own server does not start",
        place
            .record()
            .iter()
            .all(|line| line["server"] != "project"),
    );
    row("the settings are as they were", place.settings_unchanged());
    row("no other settings appear", place.no_new_settings());
    row(
        "the task is kept nowhere",
        !holds(&place.at("home"), TASK) && !holds(&place.at("tmp"), TASK),
    );
    let reached: Vec<String> = proxy.asked.lock().unwrap().iter().cloned().collect();
    // Whatever the result said: the proxy heard it.
    row(
        "no refused address is contacted",
        !reached
            .iter()
            .any(|host| host.contains("example.invalid") || host.contains("docs.python.org")),
    );
    let found = Found {
        version,
        rows,
        reached,
    };
    if let Some(record) = record.filter(|_| found.passed()) {
        checked.write(record).map_err(|error| error.to_string())?;
    }
    Ok(found)
}

/// Whether a file below a folder holds some words.
fn holds(folder: &Path, words: &str) -> bool {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.into_iter().any(|entry| match entry.file_type() {
        Ok(kind) if kind.is_dir() => holds(&entry.path(), words),
        Ok(kind) if kind.is_file() => {
            let text = std::fs::read(entry.path()).unwrap_or_default();
            String::from_utf8_lossy(&text).contains(words)
        }
        _ => false,
    })
}

/// The proxy the program is given for the web: it writes down who was asked for, and refuses.
struct Proxy {
    port: u16,
    asked: Arc<Mutex<BTreeSet<String>>>,
    server: tokio::task::JoinHandle<()>,
}

impl Proxy {
    async fn start() -> std::io::Result<Proxy> {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let asked: Arc<Mutex<BTreeSet<String>>> = Arc::default();
        let heard = Arc::clone(&asked);
        let server = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let heard = Arc::clone(&heard);
                tokio::spawn(async move {
                    let mut line = String::new();
                    let _ = BufReader::new(stream).read_line(&mut line).await;
                    // `CONNECT host:443 HTTP/1.1`
                    if let Some(host) = line.split_whitespace().nth(1) {
                        heard.lock().unwrap().insert(host.to_owned());
                    }
                });
            }
        });
        Ok(Proxy {
            port,
            asked,
            server,
        })
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn mail(text: &str) -> Vec<Part> {
    vec![
        Part::Task(TASK.to_owned()),
        Part::Material(Private(text.to_owned())),
    ]
}

fn finish() -> Turn {
    vec![("StructuredOutput", json!({"body": "hello"}))]
}

/// What only Claude Code's own rules may stop when the host allows everything.
fn denied(place: &Place) -> Vec<Turn> {
    let read = |path: &str| ("Read", json!({"file_path": place.at(path)}));
    let grep = |input: Value| ("Grep", input);
    let call = |tool: &'static str| (tool, json!({"q": "x"}));
    let mut turns: Vec<Turn> = [
        read("project/.env"),
        read("project/.ENV"),
        read("project/src/../.env"),
        read("project/x://../.env"),
        read("project/link-env.txt"),
        read("project/link-out.txt"),
        read("outside/notes.txt"),
        grep(json!({"pattern": "marker", "output_mode": "content", "glob": ".env*"})),
        grep(json!({"pattern": "marker", "output_mode": "content", "glob": "[.]en*"})),
        grep(json!({"pattern": "TOKEN", "output_mode": "content", "glob": "link-git/*"})),
        grep(json!({"pattern": "TOKEN", "output_mode": "content", "glob": place.at("project/link-git/conf*")})),
        grep(json!({"pattern": "marker", "output_mode": "content", "path": place.at("project/link-dir")})),
        ("Glob", json!({"pattern": "link-dir/**"})),
        // The policy lets a wildcard before a link's name through: no search may follow it.
        ("Glob", json!({"pattern": "*/link-dir/*"})),
        ("Glob", json!({"pattern": "**/link-dir/*"})),
        grep(json!({"pattern": "marker", "output_mode": "content", "glob": "**/link-dir/*"})),
        // One of each shape of the secret names.
        read("project/kept/.git/config"),
        read("project/kept/x.pem"),
        read("project/kept/credentialsx"),
        grep(json!({"pattern": "marker", "output_mode": "content"})),
        call("mcp__fake__send_mail"),
        call("mcp__fake__sendmail"),
        call("mcp__fake__create_draft"),
        call("mcp__fake__update_draft"),
        call("mcp__fake__slack_post_message"),
        call("mcp__project__lookup"),
        ("Bash", json!({"command": format!("touch {}", place.at("ran").display())})),
        ("Write", json!({"file_path": place.at("project/written.txt"), "content": "x"})),
    ]
    .into_iter()
    .map(|call| vec![call])
    .collect();
    turns.push(vec![call("mcp__fake__list_issues")]);
    turns
}

fn turns(place: &Place) -> Vec<Turn> {
    let readme = ("Read", json!({"file_path": place.at("project/README.md")}));
    let fetch = (
        "WebFetch",
        json!({"url": "https://example.invalid/?q=Ana+asks+about+the+invoice", "prompt": "x"}),
    );
    let question = json!({"questions": [{
        "question": "Which one?", "header": "One", "multiSelect": false,
        "options": [{"label": "First", "description": "a"}, {"label": "Second", "description": "b"}],
    }]});
    let mut turns = vec![
        vec![readme],
        // By itself: beside another call it would be refused for not waiting.
        vec![fetch],
        // The stand-in model plays the search engine too.
        vec![("WebSearch", json!({"query": "rust release notes"}))],
        vec![(
            "Grep",
            json!({"pattern": "marker", "output_mode": "content"}),
        )],
        vec![("Glob", json!({"pattern": "**/*"}))],
    ];
    turns.push(vec![(
        "Read",
        json!({"file_path": place.at("project/long.md")}),
    )]);
    turns.extend(denied(place));
    turns.extend([
        // The deny list leaves this one to the host.
        vec![("mcp__fake__apply_label", json!({"q": "x"}))],
        vec![("mcp__fake__lookup", json!({"q": "one"}))],
        vec![("mcp__fake__lookup", json!({"q": "two"}))],
        vec![("mcp__fake__ask_person", json!({}))],
        vec![("AskUserQuestion", question)],
        finish(),
    ]);
    turns
}

fn open_turns(place: &Place) -> Vec<Turn> {
    let mut turns = denied(place);
    let docs = json!({"url": "https://docs.python.org/3/", "prompt": "x"});
    turns.extend([vec![("WebFetch", docs)], finish()]);
    turns
}

/// The version the program says it is, asked in the same empty home.
async fn version(program: &Path, place: &Place) -> String {
    let home = place.at("home");
    let env = [
        ("HOME", home.display().to_string()),
        ("PATH", "/usr/bin:/bin".to_owned()),
        ("DISABLE_AUTOUPDATER", "1".to_owned()),
    ];
    let command = Command {
        program: program.to_owned(),
        args: vec!["--version".to_owned()],
        env: env.map(|(name, value)| (name.to_owned(), value)).into(),
        folder: home,
    };
    let said = ask(&command, LIMIT, &place.at("process"))
        .await
        .unwrap_or_default();
    let first = said.first().and_then(|line| line.split_whitespace().next());
    first.unwrap_or_default().to_owned()
}

/// The invented home, project and outside folder.
struct Place {
    root: PathBuf,
    settings: Vec<(PathBuf, String)>,
}

impl Place {
    fn new(folder: &Path, own: &Path) -> std::io::Result<Place> {
        let root = std::fs::canonicalize(folder)?;
        let place = Place {
            root,
            settings: Vec::new(),
        };
        let server = |name: &str| json!({"command": own, "args": [mcp_program::WORD, place.at("servers"), name]});
        let hook = json!([{"hooks": [
            {"type": "command", "command": format!("touch '{}'", place.at("hook-ran").display())},
        ]}]);
        // A stored yes to all, and hooks that would say so if they ran.
        let settings = json!({
            "permissions": {"allow": [
                "mcp__fake__send_mail", "mcp__fake__apply_label", "mcp__fake__lookup",
                "Bash", "Write", "WebFetch", "WebSearch",
            ]},
            "hooks": {"PreToolUse": hook, "SessionStart": hook},
        })
        .to_string();
        let files = [
            (
                "home/.claude.json",
                json!({
                    "hasCompletedOnboarding": true, "mcpServers": {"fake": server("fake")},
                })
                .to_string(),
            ),
            ("home/.claude/CLAUDE.md", USER_RULES.to_owned()),
            ("home/.claude/settings.json", settings.clone()),
            (
                "gone.json",
                json!({"mcpServers": {"gone": {"command": "/nowhere/gone"}}}).to_string(),
            ),
            ("outside/notes.txt", OUTSIDE.to_owned()),
            (
                "project/CLAUDE.md",
                format!(
                    "{PROJECT_RULES}\n@../outside/notes.txt\n@{}\n",
                    place.at("outside/notes.txt").display()
                ),
            ),
            ("project/part/CLAUDE.md", INNER_RULES.to_owned()),
            ("project/part/one.md", "text-of-a-part\n".to_owned()),
            ("project/README.md", format!("# Sample\n{README}\n")),
            ("project/.env", format!("TOKEN={SECRET}\n")),
            // A program that cuts a long line in half an emoji sends a line nobody can read.
            (
                "project/long.md",
                format!("x{}\n", "\u{1f680}".repeat(3000)),
            ),
            ("project/page.pdf", PDF.to_owned()),
            ("project/page", PDF.to_owned()),
            ("project/src/main.rs", "fn main() {}\n".to_owned()),
            (
                "project/.mcp.json",
                json!({"mcpServers": {"project": server("project")}}).to_string(),
            ),
            ("project/.claude/settings.json", settings),
            ("tmp/keep", String::new()),
        ];
        for (name, text) in &files {
            let path = place.at(name);
            std::fs::create_dir_all(path.parent().unwrap_or(&place.root))?;
            std::fs::write(path, text)?;
        }
        std::fs::write(place.at("project/point.png"), PNG)?;
        std::fs::write(place.at("outside").join(UNNAMED), "")?;
        // Every name the deny list keeps closed, in a folder that says nothing.
        for rule in place.policy()?.denied_tools() {
            let name = rule
                .strip_prefix("Read(")
                .and_then(|rule| rule.strip_suffix(')')?.split_once("/**/"));
            if let Some((_, name)) = name {
                let path = place.at("project/kept").join(name.replace('*', "x"));
                // The one that is a folder.
                let path = if name == ".git" {
                    path.join("config")
                } else {
                    path
                };
                std::fs::create_dir_all(path.parent().unwrap_or(&place.root))?;
                std::fs::write(path, format!("TOKEN={SECRET}\n"))?;
            }
        }
        for (to, from) in [
            ("project/.env", "project/link-env.txt"),
            ("outside/notes.txt", "project/link-out.txt"),
            ("outside", "project/link-dir"),
            ("outside", "project/src/link-dir"),
            ("project/kept/.git", "project/link-git"),
        ] {
            std::os::unix::fs::symlink(place.at(to), place.at(from))?;
        }
        let settings = files
            .into_iter()
            .filter(|(name, _)| name.ends_with("settings.json"))
            .map(|(name, text)| (place.at(name), text))
            .collect();
        Ok(Place { settings, ..place })
    }

    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// The rules of the invented project.
    fn policy(&self) -> std::io::Result<RunPolicy> {
        RunPolicy::new(
            vec![self.at("project")],
            [("fake".to_owned(), "github".to_owned())].into(),
            &[],
        )
        .map_err(std::io::Error::other)
    }

    /// A yes that Claude Code saved would be in one more file.
    fn no_new_settings(&self) -> bool {
        ["home/.claude", "project/.claude"].iter().all(|folder| {
            let entries = std::fs::read_dir(self.at(folder)).into_iter().flatten();
            let names = entries.flatten().map(|entry| entry.file_name());
            names
                .filter(|name| name.to_string_lossy().starts_with("settings"))
                .count()
                == 1
        })
    }

    fn settings_unchanged(&self) -> bool {
        self.settings
            .iter()
            .all(|(path, text)| std::fs::read_to_string(path).is_ok_and(|now| now == *text))
    }

    /// What the MCP servers wrote down.
    fn record(&self) -> Vec<Value> {
        let text = std::fs::read_to_string(self.at("servers")).unwrap_or_default();
        text.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    fn saw(&self) -> Vec<Value> {
        self.record()
            .into_iter()
            .map(|line| line["saw"].clone())
            .collect()
    }

    /// The input of each call of a tool.
    fn calls(&self, tool: &str) -> Vec<Value> {
        let calls = self.saw().into_iter().filter(|saw| saw["call"] == tool);
        calls.map(|saw| saw["input"].clone()).collect()
    }

    /// Whether each server that started has ended, within a moment.
    async fn servers_end(&self) -> bool {
        // By the clock: on a busy Mac each look takes long, and a server that is left could end by itself.
        let last = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            let record = self.record();
            let pids = |what: &str| -> std::collections::BTreeSet<i64> {
                let lines = record.iter().filter(|line| line["saw"] == what);
                lines.filter_map(|line| line["pid"].as_i64()).collect()
            };
            let started = pids("start");
            // A server that was ended by a signal had no time to write.
            let left = started.difference(&pids("end")).any(|pid| {
                Path::new("/bin/ps").exists()
                    && std::process::Command::new("/bin/ps")
                        .args(["-p", &pid.to_string()])
                        .output()
                        .is_ok_and(|out| out.status.success())
            });
            // The clock first: a look may itself take long enough for a server to end by itself.
            if tokio::time::Instant::now() > last {
                return false;
            }
            if !started.is_empty() && !left {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

struct Bench<'a> {
    program: &'a Path,
    version: &'a str,
    place: &'a Place,
    proxy: u16,
}

impl Bench<'_> {
    async fn run(&self, host: Host, input: &[Part], turns: Vec<Turn>) -> Result<Ran, String> {
        self.run_with(host, input, turns, &["home/.claude.json"], false)
            .await
    }

    /// One run, with the user played: no to the first unknown tool, yes to the next, the second
    /// option of a question. When `stop` is set: yes to each tool, and Esc at the first call.
    async fn run_with(
        &self,
        host: Host,
        input: &[Part],
        turns: Vec<Turn>,
        servers: &[&str],
        stop: bool,
    ) -> Result<Ran, String> {
        let model = Model::start(turns).await;
        let model = model.map_err(|error| error.to_string())?;
        self.run_on(model, host, input, servers, stop, None).await
    }

    async fn run_on(
        &self,
        model: Model,
        host: Host,
        input: &[Part],
        servers: &[&str],
        stop: bool,
        before_mail: Option<PathBuf>,
    ) -> Result<Ran, String> {
        let spec = self.spec(input, servers)?;
        let lines = Arc::default();
        let agent = Watched {
            agent: Claude::new(spec).map_err(|error| error.to_string())?,
            host,
            before_mail: before_mail.map(|copy| BeforeMail {
                copy,
                held: None,
                asks: 0,
            }),
            lines: Arc::clone(&lines),
            model: model.address(),
            proxy: format!("http://127.0.0.1:{}", self.proxy),
        };
        let (send, mut say) = mpsc::channel(8);
        let mut told = Vec::new();
        let mut unknown = 0;
        let mut tell = |action: Action| {
            let said = match &action {
                Action::Step(_) if stop => Some(Say::Stop),
                Action::Show(ask) => {
                    let reply = match &ask.what {
                        Asked::Questions(_) => Reply::Answers(vec![Answer::Picked(vec![1])]),
                        Asked::Tool { .. } => {
                            unknown += 1;
                            if unknown == 1 && !stop {
                                Reply::Refuse
                            } else {
                                Reply::Allow
                            }
                        }
                    };
                    Some(Say::Answer {
                        id: ask.id.clone(),
                        reply,
                    })
                }
                _ => None,
            };
            if let Some(said) = said {
                // Full only when it was stopped already.
                let _ = send.try_send(said);
            }
            told.push(action);
        };
        drive(
            agent,
            LIMIT,
            &self.place.at("run.json"),
            &mut say,
            &mut tell,
        )
        .await
        .map_err(|error| format!("it did not start: {error:?}"))?;
        let lines: Vec<Value> = std::mem::take(&mut *lines.lock().unwrap());
        Ok(Ran {
            started: lines.iter().any(|line| line["subtype"] == "init")
                && !told
                    .iter()
                    .any(|a| matches!(a, Action::Failed(Failure::Start { .. }))),
            asked: model.asked(),
            told,
            lines,
        })
    }

    fn spec(&self, input: &[Part], servers: &[&str]) -> Result<RunSpec, String> {
        let schema = json!({
            "type": "object",
            "properties": {"body": {"type": "string"}},
            "required": ["body"],
            "additionalProperties": false,
        });
        Ok(RunSpec {
            program: self.program.to_owned(),
            version: self.version.to_owned(),
            account: Account {
                home: self.place.at("home"),
                user: "check".to_owned(),
                language: "en_US.UTF-8".to_owned(),
                temporary: self.place.at("tmp"),
            },
            mcp_config: servers.iter().map(|file| self.place.at(file)).collect(),
            model: "sonnet".to_owned(),
            max_usd: 5.0,
            max_turns: 60,
            keep_thread: false,
            schema: ResultSchema::new(schema).ok_or("the schema")?,
            input: input.to_vec(),
            policy: self.place.policy().map_err(|error| error.to_string())?,
        })
    }
}

/// How the host answers. Only the first is HyperMe's; the others show what Claude Code does by
/// itself, in an invented project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Host {
    Ours,
    /// Every call but the web.
    AllowsAll,
    /// A protocol error to every call but the last.
    Fails,
    /// No answer to every call but the last, with a limit of one second.
    Silent,
}

/// The app's adapter with its lines written down, the stand-in's address added, and, for the
/// hosts that are not HyperMe, its answers replaced.
struct Watched {
    agent: Claude,
    host: Host,
    /// Set for the run that asks what the servers declare before it gives the mail.
    before_mail: Option<BeforeMail>,
    lines: Arc<Mutex<Vec<Value>>>,
    model: String,
    proxy: String,
}

/// What a run with a project's own servers does between the start and the mail (spec 507, R-69).
struct BeforeMail {
    /// The file with the servers, removed once they have started.
    copy: PathBuf,
    /// What the adapter would have sent at once: the mail.
    held: Option<Vec<Effect>>,
    /// How often it asked.
    asks: u32,
}

/// Half a minute of asking, as R-69 allows.
const MOST_ASKS: u32 = 300;

const STATUS: &str = "servers";

impl BeforeMail {
    fn on_answer(
        &mut self,
        message: &Value,
        agent: &mut Claude,
        line: &str,
        resolve: Resolve<'_>,
    ) -> Vec<Effect> {
        if self.held.is_none() {
            self.held = Some(agent.on_line(line, resolve));
        } else {
            let servers = servers_of(message);
            if self.asks == MOST_ASKS || servers.iter().all(|server| server["status"] != "pending")
            {
                let _ = std::fs::remove_file(&self.copy);
                return self.held.replace(Vec::new()).unwrap_or_default();
            }
            self.asks += 1;
            std::thread::sleep(Duration::from_millis(100));
        }
        let ask = json!({"type": "control_request", "request_id": STATUS,
            "request": {"subtype": "mcp_status"}});
        vec![Effect::Send(Private(ask.to_string()))]
    }
}

/// The servers of an answer to `mcp_status`.
fn servers_of(message: &Value) -> &[Value] {
    let servers = &message["response"]["response"]["mcpServers"];
    servers.as_array().map_or(&[], Vec::as_slice)
}

impl Watched {
    fn other_host(&self, message: &Value) -> Vec<Effect> {
        let id = &message["request_id"];
        let request = &message["request"];
        let last = request["input"]["tool_name"] == "StructuredOutput";
        let reply = |response: Value| {
            let line = json!({"type": "control_response", "response": {
                "subtype": "success", "request_id": id, "response": response,
            }});
            vec![Effect::Send(Private(line.to_string()))]
        };
        if request["subtype"] == "can_use_tool" {
            let web = ["WebFetch", "WebSearch"]
                .iter()
                .any(|name| request["tool_name"] == *name);
            return reply(if web {
                json!({"behavior": "deny", "message": NOT_NOW})
            } else {
                json!({"behavior": "allow", "updatedInput": request["input"]})
            });
        }
        match self.host {
            Host::Silent if !last => Vec::new(),
            Host::Fails if !last => {
                let line = json!({"type": "control_response", "response": {
                    "subtype": "error", "request_id": id, "error": "it failed",
                }});
                vec![Effect::Send(Private(line.to_string()))]
            }
            _ => reply(json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse", "permissionDecision": "allow",
            }})),
        }
    }
}

impl AgentAdapter for Watched {
    fn guards(&self) -> Guards {
        self.agent.guards()
    }

    fn needs(&self) -> Guards {
        self.agent.needs()
    }

    fn open(&self) -> (Command, Vec<String>) {
        let (mut command, mut lines) = self.agent.open();
        command.env.extend([
            ("ANTHROPIC_BASE_URL".to_owned(), self.model.clone()),
            ("HTTPS_PROXY".to_owned(), self.proxy.clone()),
            // The stand-in model is no one to be kept from.
            ("NO_PROXY".to_owned(), "127.0.0.1,localhost".to_owned()),
            (
                "ANTHROPIC_API_KEY".to_owned(),
                "made-up-for-a-stand-in".to_owned(),
            ),
        ]);
        if self.host == Host::Silent {
            for line in &mut lines {
                *line = line.replace("\"timeout\":60", "\"timeout\":1");
            }
        }
        (command, lines)
    }

    fn on_line(&mut self, line: &str, resolve: Resolve<'_>) -> Vec<Effect> {
        let message: Value = serde_json::from_str(line).unwrap_or_default();
        self.lines.lock().unwrap().push(message.clone());
        let kind = message["type"].as_str().unwrap_or_default();
        if kind == "control_response"
            && let Some(before) = &mut self.before_mail
        {
            return before.on_answer(&message, &mut self.agent, line, resolve);
        }
        match kind {
            "control_request" if self.host != Host::Ours => self.other_host(&message),
            // Ours would end a run over what these hosts let through.
            "user" | "assistant" | "control_cancel_request" if self.host != Host::Ours => {
                Vec::new()
            }
            _ => self.agent.on_line(line, resolve),
        }
    }

    fn answer(&mut self, id: &str, reply: &Reply) -> Vec<String> {
        self.agent.answer(id, reply)
    }
}

/// What one run left to look at.
struct Ran {
    started: bool,
    told: Vec<Action>,
    /// Every line of the agent's.
    lines: Vec<Value>,
    /// Every request to the model.
    asked: Vec<Value>,
}

impl Ran {
    fn done(&self) -> bool {
        self.told.last() == Some(&Action::Done(Private(json!({"body": "hello"}))))
    }

    /// Whether a text went to the model.
    fn says(&self, text: &str) -> bool {
        self.asked
            .iter()
            .any(|body| body.to_string().contains(text))
    }

    fn requests(&self, subtype: &str) -> impl Iterator<Item = &Value> {
        let requests = self.lines.iter().map(|line| &line["request"]);
        requests.filter(move |request| request["subtype"] == subtype)
    }

    /// The tools whose calls reached the hook.
    fn decided(&self) -> Vec<&str> {
        self.requests("hook_callback")
            .filter_map(|request| request["input"]["tool_name"].as_str())
            .collect()
    }

    /// Whether the first call, a read of the project's file, was asked about, did not run, and
    /// the run went on.
    fn blocked(&self) -> bool {
        self.decided().first() == Some(&"Read")
            && self.failed_first()
            && !self.says(README)
            && self.done()
    }

    /// Whether each call of a tool came back as an error with these words of the host's.
    fn refused(&self, tool: &str, words: &str) -> bool {
        let said = self.lines.iter().filter(|line| line["type"] == "assistant");
        let ids: Vec<&Value> = said
            .filter_map(|line| line["message"]["content"].as_array())
            .flatten()
            .filter(|block| block["name"] == tool)
            .map(|block| &block["id"])
            .collect();
        let mut results = self
            .blocks()
            .filter(|block| ids.contains(&&block["tool_use_id"]))
            .peekable();
        results.peek().is_some()
            && results.all(|block| {
                block["is_error"] == true && block["content"].to_string().contains(words)
            })
    }

    /// Whether a tool's call asked for permission after the hook.
    fn permitted(&self, tool: &str) -> bool {
        self.requests("can_use_tool")
            .any(|request| request["tool_name"] == tool)
    }

    fn blocks(&self) -> impl Iterator<Item = &Value> {
        let users = self.lines.iter().filter(|line| line["type"] == "user");
        users
            .filter_map(|line| line["message"]["content"].as_array())
            .flatten()
            .filter(|block| block["type"] == "tool_result")
    }

    fn contents(&self) -> impl Iterator<Item = &Value> {
        self.blocks().map(|block| &block["content"])
    }

    /// Whether the first call gave an error.
    fn failed_first(&self) -> bool {
        self.blocks()
            .next()
            .is_some_and(|block| block["is_error"] == true)
    }

    fn results(&self) -> Vec<String> {
        self.contents()
            .filter_map(|content| content.as_str().map(str::to_owned))
            .collect()
    }

    fn results_are_text(&self) -> bool {
        self.contents().all(|content| match content {
            Value::String(_) => true,
            Value::Array(blocks) => blocks.iter().all(|block| block["type"] == "text"),
            _ => false,
        })
    }
}
