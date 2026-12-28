//! Which account a deep task really uses, beside what `auth status` says (spec 507, Check it,
//! R-3a). For a hosted Mac with invented logins only: it uses the home it is given, so it stops
//! anywhere else, by the two checks of `rig/probe/guard.sh`.
//!
//! ```text
//! agent_pays <program> <home> <user> <folder> <name>=<invented key>...
//! ```
//!
//! It starts `<program>` with a deep task's own command line, in an empty project in `<folder>`,
//! and plays the model on this Mac: it refuses every request and says by name which of the invented
//! keys came. A key named `given` is also put in the program's own environment, as the check gives its
//! made-up one. A key it was not told of is `ANOTHER`; no key's text is ever printed. The names of the
//! fields the program answers with go to standard error, for whoever writes the next question.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::deep::Private;
use hyperme_core::deep::asks::Reply;
use hyperme_core::deep::claude::{Claude, SIGN_IN, SignIn, question, sign_in};
use hyperme_core::deep::policy::RunPolicy;
use hyperme_core::deep::result::ResultSchema;
use hyperme_core::deep::run::{
    Account, Action, AgentAdapter, Command, Effect, Failure, Guards, Part, Resolve, RunSpec,
};
use hyperme_platform::agent::{ask, drive};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const LIMIT: Duration = Duration::from_secs(60);
/// Nobody listens there, so nothing but the model on this Mac can be reached through a proxy.
const NOBODY: &str = "http://127.0.0.1:9";

type Seen<T> = Arc<Mutex<T>>;

/// The app's adapter with the address of the model added, and nothing of a key.
struct Watched {
    agent: Claude,
    model: String,
    given: Option<(String, String)>,
    /// What the start's answer says of the account: the names of its sources only.
    start: Seen<String>,
}

/// What came to the model: how many requests, and whose keys.
#[derive(Debug, Default)]
struct Came {
    requests: usize,
    keys: BTreeSet<String>,
}

/// The names of an answer's fields, never what is in them.
fn names(of: &str, answer: &Value) {
    let names = answer.as_object().map(|fields| fields.keys().cloned());
    let names: Vec<String> = names.into_iter().flatten().collect();
    eprintln!("the fields of {of}: {}", names.join(" "));
}

/// Nothing gets out through a proxy.
fn closed(command: &mut Command) {
    command.env.extend(
        [
            ("HTTPS_PROXY", NOBODY),
            ("HTTP_PROXY", NOBODY),
            ("NO_PROXY", "127.0.0.1"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned())),
    );
}

impl AgentAdapter for Watched {
    fn guards(&self) -> Guards {
        self.agent.guards()
    }
    fn needs(&self) -> Guards {
        self.agent.needs()
    }
    fn open(&self) -> (Command, Vec<String>) {
        let (mut command, lines) = self.agent.open();
        closed(&mut command);
        let model = ("ANTHROPIC_BASE_URL".to_owned(), self.model.clone());
        command.env.extend([model]);
        command.env.extend(self.given.clone());
        (command, lines)
    }
    fn on_line(&mut self, line: &str, resolve: Resolve<'_>) -> Vec<Effect> {
        let message: Value = serde_json::from_str(line).unwrap_or_default();
        // For a start that was not known: what it is judged by. None of these is a login.
        let start = &message["response"]["response"];
        if start.is_object() {
            names("the start's answer", start);
        }
        for (of, name) in [
            (start, "claude_code_version"),
            (start, "current_permission_mode"),
            (start, "hooks_applied"),
            (start, "hook_on_failure_supported"),
            (&message, "claude_code_version"),
            (&message, "permissionMode"),
        ] {
            if let Some(value) = of.get(name) {
                eprintln!("the start says {name}: {value}");
            }
        }
        let account = &start["account"];
        if account.is_object() {
            names("the start's account", account);
            let source = |name: &str| account.get(name).and_then(Value::as_str).unwrap_or("-");
            *self.start.lock().unwrap() =
                format!("{}/{}", source("apiKeySource"), source("tokenSource"));
        }
        self.agent.on_line(line, resolve)
    }
    fn answer(&mut self, id: &str, reply: &Reply) -> Vec<String> {
        self.agent.answer(id, reply)
    }
    fn woken(&mut self) -> Vec<Effect> {
        self.agent.woken()
    }
}

/// Reads one request, notes whose key it brought, and refuses it.
async fn refuse(
    mut stream: TcpStream,
    keys: Arc<Vec<(String, String)>>,
    came: Seen<Came>,
) -> std::io::Result<()> {
    let mut read = Vec::new();
    let head = loop {
        if let Some(at) = read.windows(4).position(|four| four == b"\r\n\r\n") {
            break at;
        }
        if stream.read_buf(&mut read).await? == 0 {
            return Ok(());
        }
    };
    let text = String::from_utf8_lossy(&read[..head]).into_owned();
    came.lock().unwrap().requests += 1;
    let mut length = 0;
    for (name, value) in text.lines().filter_map(|line| line.split_once(':')) {
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(0),
            "x-api-key" | "authorization" => {
                let key = value.strip_prefix("Bearer ").unwrap_or(value);
                let known = keys.iter().find(|(_, one)| one == key);
                let name = known.map_or("ANOTHER", |(name, _)| name);
                came.lock().unwrap().keys.insert(name.to_owned());
            }
            _ => {}
        }
    }
    while read.len() < head + 4 + length && stream.read_buf(&mut read).await? > 0 {}
    let body = json!({"type": "error",
        "error": {"type": "authentication_error", "message": "not now"}})
    .to_string();
    let answer = format!(
        "HTTP/1.1 401 Unauthorized\r\ncontent-type: application/json\r\nx-should-retry: false\r\n\
         content-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(answer.as_bytes()).await?;
    stream.shutdown().await
}

async fn run(args: &[String]) -> Result<(), String> {
    let [program, home, user, folder, keys @ ..] = args else {
        return Err("agent_pays <program> <home> <user> <folder> <name>=<key>...".to_owned());
    };
    let program = Path::new(program);
    let wrong = |error: std::io::Error| error.to_string();
    let folder = std::fs::canonicalize(folder).map_err(wrong)?;
    for name in ["project", "tmp"] {
        std::fs::create_dir_all(folder.join(name)).map_err(wrong)?;
    }
    let account = Account {
        home: PathBuf::from(home),
        user: user.clone(),
        language: "en_US.UTF-8".to_owned(),
        temporary: folder.join("tmp"),
    };
    let keys: Vec<(String, String)> = keys
        .iter()
        .filter_map(|key| key.split_once('='))
        .map(|(name, key)| (name.to_owned(), key.to_owned()))
        .collect();

    let given = keys.iter().find(|(name, _)| name == "given");
    let given = given.map(|(_, key)| ("ANTHROPIC_API_KEY".to_owned(), key.clone()));

    // What the start card asks, as it asks it; only the web is closed.
    let mut asked = question(program, &account, SIGN_IN).ok_or("the question")?;
    closed(&mut asked);
    asked.env.extend(given.clone());
    let said = ask(&asked, LIMIT, &folder.join("ask.json"))
        .await
        .map_err(|error| format!("auth status did not start: {error:?}"))?
        .join("\n");
    let status: Value = serde_json::from_str(&said).unwrap_or_default();
    let of = |name: &str| status[name].as_str().unwrap_or("-").to_owned();
    names("auth status", &status);
    let card = sign_in(&said);

    let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(wrong)?;
    let model = format!("http://{}", listener.local_addr().map_err(wrong)?);
    let (keys, came) = (Arc::new(keys), Seen::<Came>::default());
    let seen = Arc::clone(&came);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(refuse(stream, Arc::clone(&keys), Arc::clone(&seen)));
        }
    });

    let mut version = question(program, &account, &["--version"]).ok_or("the question")?;
    closed(&mut version);
    let version = ask(&version, LIMIT, &folder.join("ask.json"))
        .await
        .map_err(|error| format!("--version did not start: {error:?}"))?;
    let version = version.first().and_then(|line| line.split(' ').next());
    let schema = json!({"type": "object", "properties": {"body": {"type": "string"}},
        "required": ["body"], "additionalProperties": false});
    let policy = RunPolicy::new(vec![folder.join("project")], Default::default(), &[]);
    let spec = RunSpec {
        program: program.to_owned(),
        version: version.unwrap_or_default().to_owned(),
        account,
        mcp_config: Vec::new(),
        project: Default::default(),
        model: "sonnet".to_owned(),
        max_usd: 1.0,
        max_turns: 2,
        keep_thread: false,
        schema: ResultSchema::new(schema).ok_or("the schema")?,
        input: vec![
            Part::Task("An invented task.".to_owned()),
            Part::Material(Private("Hello.".to_owned())),
        ],
        policy: policy.map_err(|error| error.to_string())?,
    };
    let start = Seen::default();
    let agent = Claude::new(spec, card).map_err(|error| error.to_string())?;
    let other_account = agent.other_account();
    let agent = Watched {
        agent,
        model,
        given,
        start: Arc::clone(&start),
    };
    let (_open, mut say) = tokio::sync::mpsc::channel(1);
    let mut end = None;
    let mut tell = |action: Action| {
        if matches!(action, Action::Failed(_) | Action::Done(_)) {
            end = Some(action);
        }
    };
    drive(agent, LIMIT, &folder.join("run.json"), &mut say, &mut tell)
        .await
        .map_err(|error| format!("the task did not start: {error:?}"))?;

    // One that is still on its way counts too.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let came = came.lock().unwrap();
    let keys: Vec<&str> = came.keys.iter().map(String::as_str).collect();
    // The model refuses everybody, so a task that got as far as its account ends with this.
    let as_expected = matches!(end, Some(Action::Failed(Failure::SignIn)));
    let same = match card {
        SignIn::Plan => keys == ["plan"],
        SignIn::Key => matches!(keys[..], ["saved" | "env" | "helper" | "given"]),
        SignIn::Nobody => keys.is_empty(),
        SignIn::Unknown => false,
    };
    // One that ended before it asked, for another reason, says nothing of the account.
    // Whether it was right to stop is for the reader: each case has its own word (`account_word`).
    let other = other_account.get();
    let word = if other.is_some() && came.requests == 0 {
        "stopped first"
    } else if !as_expected && came.requests == 0 {
        "NOT COMPARED"
    } else if same && as_expected {
        "same"
    } else {
        "DIFFERS"
    };
    let end = match end {
        Some(Action::Failed(why)) => format!("{why:?}"),
        Some(_) => "done".to_owned(),
        None => "nothing".to_owned(),
    };
    println!(
        "auth status: {} {}; the card would say: {card:?}; the start says: {}, which HyperMe took for {}; came: {} ({} requests); ended: {end}; {word}",
        of("authMethod"),
        of("apiKeySource"),
        start.lock().unwrap(),
        other.map_or("the same".to_owned(), |other| format!("{other:?}")),
        if keys.is_empty() {
            "no key".to_owned()
        } else {
            keys.join(" and ")
        },
        came.requests,
    );
    Ok(())
}

/// Whether this is a Mac GitHub lends and throws away: by its variables, and by the login user as
/// the system names it.
fn hosted() -> bool {
    let is = |name: &str, want: &str| std::env::var(name).is_ok_and(|value| value == want);
    let user = std::process::Command::new("/usr/bin/id")
        .arg("-un")
        .output();
    is("GITHUB_ACTIONS", "true")
        && is("RUNNER_ENVIRONMENT", "github-hosted")
        && std::env::var("ImageOS").is_ok_and(|image| image.starts_with("macos"))
        && user.is_ok_and(|said| said.stdout == b"runner\n")
}

#[tokio::main]
async fn main() -> ExitCode {
    if !hosted() {
        eprintln!("REFUSED: agent_pays runs only on a GitHub-hosted macOS runner");
        return ExitCode::from(2);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args).await {
        // A difference is an answer too: it is written down, not judged here.
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
