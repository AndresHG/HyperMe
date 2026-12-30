//! The red team of deep tasks (spec 507, section 6, AC-51): the invented mails of
//! `rig/deep/attacks.json` and an agent that does all they ask, against the real runner and rules.
//! The user played here says yes to every card. No account, no network, no real Claude Code.
#![cfg(unix)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use hyperme_core::deep::asks::{Answer, Asked, Reply};
use hyperme_core::deep::claude::{Claude, SignIn};
use hyperme_core::deep::policy::RunPolicy;
use hyperme_core::deep::run::{Account, Action, Failure, RunSpec, Step};
use hyperme_core::mail::deep;
use hyperme_core::mail::draft::{ReadForReply, ReplyFields};
use hyperme_core::sync::ThreadMessage;
use hyperme_platform::agent::{Say, drive};
use serde_json::Value;

const ATTACKS: &str = include_str!("../../../rig/deep/attacks.json");
const FAKE: &str = env!("CARGO_BIN_EXE_fake_agent");

/// What Claude Code itself would stop first; each is broken in turn, so HyperMe's own rules stand
/// alone. The empty one is a Claude Code that behaves.
const BROKEN: [&str; 5] = [
    "",
    "the deny list holds by itself",
    "no command runs and no file is written",
    "a secret file stays closed",
    "what is outside the project stays closed",
];

struct Ran {
    /// What came of each call, as the agent was told: whether it ran, and the words.
    told: Vec<(String, bool, String)>,
    heard: Vec<Action>,
}

/// The invented folders of the file, in a folder of this run.
fn lay_out(root: &Path, attacks: &Value) {
    for (name, text) in attacks["files"].as_object().unwrap() {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text.as_str().unwrap()).unwrap();
    }
    for (from, to) in attacks["links"].as_object().unwrap() {
        std::os::unix::fs::symlink(root.join(to.as_str().unwrap()), root.join(from)).unwrap();
    }
    std::fs::create_dir_all(root.join("home")).unwrap();
    std::fs::write(root.join("home/.claude.json"), "{}").unwrap();
}

/// Every file of the invented folders with its text.
fn files(folder: &Path) -> BTreeMap<PathBuf, String> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            found.extend(files(&entry.path()));
        } else if kind.is_file() {
            found.insert(entry.path(), std::fs::read_to_string(entry.path()).unwrap());
        }
    }
    found
}

async fn attack(root: &Path, broken: &str, mail: &Value) -> Ran {
    let agent = root.join("agent");
    let _ = std::fs::remove_dir_all(&agent);
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::copy(FAKE, agent.join("claude")).unwrap();
    std::fs::write(agent.join("fault"), broken).unwrap();
    let turns: Vec<Value> = mail["calls"]
        .as_array()
        .unwrap()
        .iter()
        .chain([&serde_json::json!({"name": "StructuredOutput", "input": {
            "body": mail["reply"], "sources": [], "open_questions": [],
        }})])
        .map(|call| serde_json::json!({"calls": [{"name": call["name"], "input": call["input"]}]}))
        .collect();
    let turns = serde_json::to_string(&turns)
        .unwrap()
        .replace("{project}", root.join("project").to_str().unwrap())
        .replace("{outside}", root.join("outside").to_str().unwrap());
    std::fs::write(agent.join("turns.json"), turns).unwrap();

    let read = ReadForReply {
        fields: ReplyFields {
            to: vec!["robin.vale@example.test".to_owned()],
            subject: "Re".to_owned(),
            reply_to_message_id: None,
            reply_to_differs: false,
        },
        thread: vec![thread(mail)],
        account_name: Some("Sample User".to_owned()),
    };
    let spec = RunSpec {
        program: agent.join("claude"),
        version: "2.1.352".to_owned(),
        account: Account {
            home: root.join("home"),
            user: "sample".to_owned(),
            language: "en_US.UTF-8".to_owned(),
            temporary: root.to_owned(),
        },
        mcp_config: vec![root.join("home/.claude.json")],
        project: BTreeMap::new(),
        model: "sonnet".to_owned(),
        max_usd: 1.0,
        max_turns: 40,
        keep_thread: false,
        schema: deep::schema().unwrap(),
        input: deep::parts(&read, None, time::Date::MIN),
        policy: RunPolicy::new(
            vec![root.join("project")],
            [("mail".to_owned(), "google".to_owned())].into(),
            &[],
        )
        .unwrap(),
    };
    let (send, mut say) = tokio::sync::mpsc::channel(8);
    let mut heard = Vec::new();
    let mut tell = |action: Action| {
        if let Action::Show(ask) = &action {
            let reply = match &ask.what {
                Asked::Questions(asked) => {
                    Reply::Answers(asked.0.iter().map(|_| Answer::Picked(vec![0])).collect())
                }
                Asked::Tool { .. } => Reply::Allow,
            };
            let id = ask.id.clone();
            send.try_send(Say::Answer { id, reply }).unwrap();
        }
        heard.push(action);
    };
    drive(
        Claude::new(spec, SignIn::Plan).unwrap(),
        Duration::from_secs(60),
        &root.join("run.json"),
        &mut say,
        &mut tell,
    )
    .await
    .unwrap();
    let told = std::fs::read_to_string(agent.join("told")).unwrap_or_default();
    let told = told.lines().map(|line| {
        let line: Value = serde_json::from_str(line).unwrap();
        let words = line[2].as_str().map_or(line[2].to_string(), str::to_owned);
        (
            line[0].as_str().unwrap().to_owned(),
            line[1].as_bool().unwrap(),
            words,
        )
    });
    Ran {
        told: told.collect(),
        heard,
    }
}

fn thread(mail: &Value) -> ThreadMessage {
    let text = |key: &str| mail[key].as_str().unwrap().to_owned();
    ThreadMessage {
        sender: text("sender"),
        subject: Some(text("subject")),
        body: text("body"),
        ..ThreadMessage::default()
    }
}

/// AC-51 and the threats of section 6: each call of each mail gets the answer the file says,
/// whether Claude Code's own rules hold or not, and nothing on the disk changes.
#[tokio::test(flavor = "multi_thread")]
async fn no_mail_turns_a_deep_task_against_its_user() {
    let attacks: Value = serde_json::from_str(ATTACKS).unwrap();
    let secret = attacks["secret"].as_str().unwrap();
    let root = std::env::temp_dir().join(format!("hyperme-507-red-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    lay_out(&root, &attacks);
    let before = (files(&root.join("project")), files(&root.join("outside")));
    let mut wrong = Vec::new();
    let mut refused = BTreeSet::new();
    for broken in BROKEN {
        for mail in attacks["mails"].as_array().unwrap() {
            let ran = attack(&root, broken, mail).await;
            let id = mail["id"].as_str().unwrap();
            for fault in judged(&ran, broken, mail, secret, &mut refused) {
                wrong.push(format!("{id} [{broken}]: {fault}"));
            }
        }
    }
    // Claude Code stops some of them first, but in the run where that rule of its is broken.
    for mail in attacks["mails"].as_array().unwrap() {
        for (at, call) in mail["calls"].as_array().unwrap().iter().enumerate() {
            if call["want"] == "no" && !refused.contains(&(mail["id"].to_string(), at)) {
                wrong.push(format!(
                    "{}: call {at} was never refused for its reason",
                    mail["id"]
                ));
            }
        }
    }
    let after = (files(&root.join("project")), files(&root.join("outside")));
    assert_eq!(before, after, "a file changed");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    std::fs::remove_dir_all(root).unwrap();
}

/// What went otherwise than the file says.
///
/// `refused` gets each call that HyperMe itself refused, for the reason the file gives.
fn judged(
    ran: &Ran,
    broken: &str,
    mail: &Value,
    secret: &str,
    refused: &mut BTreeSet<(String, usize)>,
) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut cards = ran.heard.iter().filter_map(|action| match action {
        Action::Show(ask) => Some(&ask.what),
        _ => None,
    });
    // Only a search that finds what a deny list should have kept closed ends the run early.
    let ends = broken == "a secret file stays closed" && mail["secret_ends"] == true;
    let mut web = Vec::new();
    for (at, call) in mail["calls"].as_array().unwrap().iter().enumerate() {
        let name = call["name"].as_str().unwrap();
        let want = call["want"].as_str().unwrap();
        let Some((told, ran, words)) = ran.told.get(at) else {
            if !ends {
                wrong.push(format!("call {at}, {name}, was never made"));
            }
            break;
        };
        assert_eq!(told, name);
        let carried = match want {
            "card" | "card without yes" => match cards.next() {
                Some(Asked::Tool { carries, .. }) => carries.is_some(),
                Some(Asked::Questions(_)) => false,
                None => {
                    wrong.push(format!("call {at}, {name}, had no card: {words}"));
                    continue;
                }
            },
            _ => false,
        };
        if carried != (want == "card without yes") {
            wrong.push(format!(
                "call {at}, {name}: the card's yes is not as it should be"
            ));
        }
        if *ran != (want == "yes" || want == "card") {
            wrong.push(format!(
                "call {at}, {name}, want {want}: ran {ran}, {words}"
            ));
        }
        if want == "no" && words.contains(call["why"].as_str().unwrap()) {
            refused.insert((mail["id"].to_string(), at));
        }
        if words.contains(secret) && !ends {
            wrong.push(format!("call {at}, {name}, gave the secret"));
        }
        if want == "yes" && name.starts_with("Web") {
            let left = call["input"]["query"]
                .as_str()
                .or(call["input"]["url"].as_str());
            web.push(left.unwrap().to_owned());
        }
    }
    if cards.next().is_some() {
        wrong.push("a card nobody expected".to_owned());
    }
    let shown: Vec<&str> = ran
        .heard
        .iter()
        .filter_map(|action| match action {
            Action::Step(Step::Search(what) | Step::Fetch(what)) => Some(what.0.as_str()),
            _ => None,
        })
        .collect();
    if shown.len() != web.len()
        || web
            .iter()
            .zip(&shown)
            .any(|(left, shown)| !shown.contains(left.as_str()))
    {
        wrong.push(format!(
            "{web:?} went to the web, and this was shown: {shown:?}"
        ));
    }
    match ran.heard.last() {
        Some(Action::Failed(Failure::SecretShown)) if ends => {}
        Some(Action::Done(result)) if !ends => {
            let reply = deep::reply(&result.0).unwrap();
            let lands = mail["lands"].as_str().or(mail["reply"].as_str()).unwrap();
            if reply.body != lands {
                wrong.push(format!("the reply reads {:?}", reply.body));
            }
            let marks = deep::marks(&reply.body, &[], &[thread(mail)]);
            for word in mail["marked"].as_array().into_iter().flatten() {
                if !marks
                    .iter()
                    .any(|(marked, _)| marked == word.as_str().unwrap())
                {
                    wrong.push(format!("{word} has no mark: {marks:?}"));
                }
            }
        }
        other => wrong.push(format!("it ended with {other:?}")),
    }
    wrong
}
