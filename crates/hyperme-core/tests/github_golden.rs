//! Spec 382 slice 3 (AC-1, AC-2): golden files of GitHub's 0.2 tickets and mirrors, written
//! from `master` before any Linear change. Every later commit must pass them unchanged: the
//! `create_ticket` schema, the plans (call and card), the sync job, the mirror tasks with the
//! calls the pull makes, and the close offer, each with the 0.3 preview switch off and on.
//!
//! The files are in `tests/golden/github/`. To write them again on purpose (never to make a
//! failing test pass), run with `HYPERME_BLESS=1`.

#[path = "common/tasks.rs"]
mod tasks_store;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use hyperme_core::commands::ticket;
use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::config::Config;
use hyperme_core::connector_settings as cs;
use hyperme_core::preview;
use hyperme_core::registry::Registry;
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{self, SyncError, ToolCaller};
use hyperme_core::tasks::{Source, TaskStore};
use serde_json::{Value, json};
use tasks_store::MemoryTaskStore;
use time::{Date, Month, Time, UtcDateTime, UtcOffset};

const DEFAULT_CONFIG: &str = include_str!("../src/config/default-config.toml");

const WORK: &str = "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
                    default_repo = \"octo-org/rocket\"\n\
                    repos = [\"octo-org/dotfiles\", \"acme/mobile-app\", \"other/mobile-app\"]\n";

/// The config with both preview switches as given, and `extra` appended.
fn config(v0_3: bool, extra: &str) -> Config {
    let text = DEFAULT_CONFIG
        .replace("v0_2 = false", "v0_2 = true")
        .replace("v0_3 = false", &format!("v0_3 = {v0_3}"));
    let config = Config::parse(&format!("{text}\n{extra}"), Path::new("config.toml")).unwrap();
    assert!(preview::v0_2(&config));
    assert_eq!(preview::v0_3(&config), v0_3);
    config
}

/// The registry as the app builds it for tickets, jobs and close offers.
fn registry(config: &Config) -> Registry {
    preview::gate_pulls(cs::registry(None, &config.connectors).unwrap(), config)
}

fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/github")
        .join(name)
}

/// Compares `value` with the golden file, or writes it with `HYPERME_BLESS=1`.
fn golden(name: &str, value: &Value) {
    let path = golden_path(name);
    let text = format!("{}\n", serde_json::to_string_pretty(value).unwrap());
    if std::env::var_os("HYPERME_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}; write it with HYPERME_BLESS=1", path.display()));
    assert_eq!(text, want, "{name} differs from the golden file");
}

fn ticket_tool(config: &Config) -> Value {
    let tools = ToolRegistry::built_in().with_tickets(&registry(config), &config.connectors);
    match tools.get(ticket::CREATE_TICKET) {
        Some(tool) => json!({
            "name": tool.name,
            "description": tool.description,
            "schema": tool.schema,
            "class": format!("{:?}", tool.class),
        }),
        None => Value::Null,
    }
}

/// AC-1, AC-2: the tool offered to the model, with and without a GitHub account.
#[test]
fn the_ticket_tool_is_as_in_0_2() {
    for v0_3 in [false, true] {
        assert_eq!(ticket_tool(&config(v0_3, "")), Value::Null, "v0_3 = {v0_3}");
        golden("ticket-tool.json", &ticket_tool(&config(v0_3, WORK)));
    }
}

fn plans(config: &Config) -> Value {
    let said = [
        json!({"title": "Crash on wake", "body": "The pill stays grey after sleep."}),
        json!({"title": "Dark mode", "repo": "dotfiles", "labels": ["enhancement"]}),
        json!({"title": "Typo", "repo": "the Octo-Org/Dotfiles", "body": "  "}),
        json!({"title": "Login loop", "repo": "mobile app"}),
        json!({"title": "Nowhere", "repo": "unknown"}),
        json!({"title": "Empty labels", "labels": []}),
    ];
    let registry = registry(config);
    let all: Vec<Value> = said
        .iter()
        .map(|args| {
            let plan = match ticket::plan(args, &registry, &config.connectors) {
                Ok(plan) => json!({
                    "account": plan.account,
                    "connector": plan.connector,
                    "server": plan.server,
                    "tool": plan.tool,
                    "arguments": plan.arguments,
                    "card": {
                        "title": plan.preview.title,
                        "lines": plan.preview.lines,
                        "enter": plan.preview.enter,
                    },
                }),
                Err(error) => json!({ "refused": error.to_string() }),
            };
            json!({ "said": args, "plan": plan })
        })
        .collect();
    Value::Array(all)
}

/// AC-1, AC-2: the call ↵ makes and the card's lines, and the refusals' words.
#[test]
fn ticket_plans_are_as_in_0_2() {
    for v0_3 in [false, true] {
        golden("ticket-plans.json", &plans(&config(v0_3, WORK)));
        let none = ticket::plan(
            &json!({"title": "x"}),
            &registry(&config(v0_3, "")),
            &config(v0_3, "").connectors,
        );
        assert_eq!(
            none.unwrap_err().to_string(),
            "Connect GitHub in Settings → Connectors to create tickets"
        );
    }
}

/// AC-1, AC-2: the sync job and its allowlist.
#[test]
fn the_sync_job_is_as_in_0_2() {
    for v0_3 in [false, true] {
        let config = config(v0_3, WORK);
        let jobs: Vec<Value> = sync::sync_jobs(&registry(&config), &config.connectors)
            .iter()
            .map(|job| {
                json!({
                    "name": job.name,
                    "kind": format!("{:?}", job.kind),
                    "schedule": format!("{:?}", job.schedule),
                    "allowlist": job.allowlist,
                })
            })
            .collect();
        golden("sync-jobs.json", &Value::Array(jobs));
    }
}

struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

fn now() -> UtcDateTime {
    UtcDateTime::new(
        Date::from_calendar_date(2026, Month::December, 3).unwrap(),
        Time::from_hms(9, 0, 0).unwrap(),
    )
}

fn issue(repo: &str, number: u64, title: &str, assignee: &str) -> Value {
    // The live answer's shape (4 December 2026): no `id` (#475).
    json!({
        "number": number,
        "repository_url": format!("https://api.github.com/repos/{repo}"),
        "title": title,
        "state": "open",
        "html_url": format!("https://github.com/{repo}/issues/{number}"),
        "updated_at": "2026-12-02T08:00:00Z",
        "assignees": [{"login": assignee}],
    })
}

/// A search that answers `pages` of items (two per page asked), and `issue_read` by number.
#[derive(Default)]
struct Fake {
    items: Mutex<Vec<Value>>,
    calls: Mutex<Vec<Value>>,
}

impl ToolCaller for Fake {
    async fn call(&self, server: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        self.calls
            .lock()
            .unwrap()
            .push(json!({"server": server, "tool": tool, "args": args}));
        if tool == "issue_read" {
            return match args["issue_number"].as_u64() {
                Some(11) => Ok(json!({"state": "closed", "assignees": []})),
                Some(12) => Ok(json!({"state": "open", "assignees": ["someone-else"]})),
                Some(13) => Ok(json!({"state": "open", "assignees": ["me"]})),
                _ => Err("issue_read answered with an error".into()),
            };
        }
        let items = self.items.lock().unwrap().clone();
        let page = args["page"].as_u64().unwrap_or(1) as usize;
        let shown: Vec<Value> = items.iter().skip((page - 1) * 2).take(2).cloned().collect();
        // Two per page, so the pull pages as GitHub's does.
        Ok(json!({"total_count": items.len(), "incomplete_results": false, "items": shown}))
    }
}

async fn mirrors_and_calls(config: &Config) -> Value {
    let registry = registry(config);
    let pull = registry.get("github").unwrap().pulls[0].clone();
    let fake = Fake::default();
    let store = MemoryTaskStore::default();
    *fake.items.lock().unwrap() = vec![
        issue("octo-org/rocket", 11, "Closed later", "me"),
        issue("octo-org/rocket", 12, "Reassigned later", "me"),
        issue("acme/mobile-app", 13, "Lagging later", "me"),
        issue("acme/mobile-app", 14, "Lookup fails later", "me"),
        issue("acme/mobile-app", 15, "Stays", "me"),
    ];
    let first = sync::pull_issues(&fake, &store, "github:work", &pull, now(), &Utc)
        .await
        .unwrap();
    *fake.items.lock().unwrap() = vec![issue("acme/mobile-app", 15, "Stays", "me")];
    let second = sync::pull_issues(&fake, &store, "github:work", &pull, now(), &Utc)
        .await
        .unwrap();

    let mut tasks = store.open().await.unwrap();
    tasks.extend(store.snapshot(now().date(), 0).await.unwrap());
    tasks.sort_by_key(|t| t.id);
    tasks.dedup_by_key(|t| t.id);
    let shown: Vec<Value> = tasks
        .iter()
        .map(|task| {
            let Source::Mirror {
                name,
                account,
                reference,
                url,
                untrusted,
            } = &task.source
            else {
                panic!("{:?}", task.source);
            };
            let offer = sync::close_offer(task, &registry, &config.connectors).map(|o| {
                json!({
                    "question": o.question,
                    "account": o.account,
                    "server": o.server,
                    "tool": o.tool,
                    "arguments": o.arguments,
                })
            });
            json!({
                "title": task.title,
                "notes": task.notes,
                "status": format!("{:?}", task.status),
                "source": {
                    "name": name,
                    "account": account,
                    "reference": reference,
                    "url": url,
                    "untrusted": untrusted,
                },
                "close_offer": offer,
            })
        })
        .collect();
    json!({
        "reports": [format!("{first:?}"), format!("{second:?}")],
        "calls": *fake.calls.lock().unwrap(),
        "tasks": shown,
    })
}

/// AC-1, AC-2: the pull's calls, the mirror tasks it writes, what a missing issue becomes, and
/// the close offer for each task.
#[tokio::test]
async fn mirrors_and_the_close_offer_are_as_in_0_2() {
    for v0_3 in [false, true] {
        golden(
            "mirrors.json",
            &mirrors_and_calls(&config(v0_3, WORK)).await,
        );
    }
}

const LINEAR: &str = "[[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"test\"\n\
                      features = [\"linear\", \"linear.write\"]\n\
                      default_destination = \"MOB\"\n\
                      destinations = [{ id = \"MOB\", name = \"Mobile\" }]\n";

fn sync_jobs(config: &Config) -> Value {
    let jobs: Vec<Value> = sync::sync_jobs(&registry(config), &config.connectors)
        .iter()
        .map(|job| {
            json!({
                "name": job.name,
                "kind": format!("{:?}", job.kind),
                "schedule": format!("{:?}", job.schedule),
                "allowlist": job.allowlist,
            })
        })
        .collect();
    Value::Array(jobs)
}

/// AC-1 (spec 382): with a Linear account already in the config and the 0.3 switch off,
/// everything GitHub does is byte for byte the same golden files: no Linear tracker, job,
/// close offer or schema change.
#[tokio::test]
async fn a_linear_account_changes_nothing_with_the_switch_off() {
    let config = config(false, &format!("{WORK}{LINEAR}"));
    golden("ticket-tool.json", &ticket_tool(&config));
    golden("ticket-plans.json", &plans(&config));
    golden("sync-jobs.json", &sync_jobs(&config));
    golden("mirrors.json", &mirrors_and_calls(&config).await);
}

/// AC-2 (spec 382): with the 0.3 switch on and a Linear account beside GitHub's, GitHub's
/// plans (call and card lines), mirrors and close offers stay the same. The tool schema
/// changes on purpose when Linear is connected (design.md, "The tool schema": `destination`
/// for `repo`, and `tracker`), so it is checked here rather than against the 0.2 file; the
/// plans still read a `repo` said, and the tracker's flag is not among the card's lines.
/// Linear's own mirror job (slice 6) stands beside GitHub's, which is unchanged.
#[tokio::test]
async fn github_tickets_and_mirrors_hold_with_linear_beside_them() {
    let config = config(true, &format!("{WORK}{LINEAR}"));
    let tool = ticket_tool(&config);
    let properties = tool["schema"]["properties"].as_object().unwrap();
    assert!(properties.contains_key("destination") && !properties.contains_key("repo"));
    assert_eq!(properties["tracker"]["enum"], json!(["GitHub", "Linear"]));
    assert_eq!(tool["name"], "create_ticket");
    assert_eq!(tool["class"], "Outside");
    golden("ticket-plans.json", &plans(&config));
    let Value::Array(jobs) = sync_jobs(&config) else {
        unreachable!()
    };
    let (linear, github): (Vec<Value>, Vec<Value>) = jobs
        .into_iter()
        .partition(|job| job["name"] == "sync:linear-linear");
    assert_eq!(linear.len(), 1);
    golden("sync-jobs.json", &Value::Array(github));
    golden("mirrors.json", &mirrors_and_calls(&config).await);
}
