//! Spec 975, slice 3: the rig's `[google]` (AC-12, AC-13, AC-15, AC-15a). Mac Rust.

use std::path::{Path, PathBuf};

use hyperme_core::connector_settings as cs;
use hyperme_core::registry::{Auth, Transport};
use hyperme_core::secrets::SecretStore;
use hyperme_platform::keychain::KeychainStore;
use hyperme_standin::StandIn;

use super::*;
use crate::rig::{Cleanup, Microphone, Scenario, Speech, config_text, prepare};

const READONLY: &str = "https://www.googleapis.com/auth/gmail.readonly";
const COMPOSE: &str = "https://www.googleapis.com/auth/gmail.compose";

fn seed_file() -> PathBuf {
    std::fs::canonicalize(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rig/google/two-threads.toml"),
    )
    .unwrap()
}

fn google(seed: PathBuf) -> Google {
    Google {
        seed,
        accounts: vec![
            GoogleAccount {
                label: "rig".to_owned(),
                features: vec!["gmail".into(), "gmail.drafts".into(), "calendar".into()],
                signed_in: true,
                seed: None,
            },
            GoogleAccount {
                label: "later".to_owned(),
                features: vec!["gmail".into()],
                signed_in: false,
                seed: None,
            },
        ],
        scripts: Vec::new(),
    }
}

fn invented() -> Addresses {
    Addresses {
        gmail: "http://127.0.0.1:1/gmail/mcp/v1".to_owned(),
        calendar: "http://127.0.0.1:1/calendar/mcp/v1self".to_owned(),
        auth: "http://127.0.0.1:2/authorize".to_owned(),
        token: "http://127.0.0.1:2/token".to_owned(),
        revoke: "http://127.0.0.1:2/revoke".to_owned(),
    }
}

/// A folder of its own under the temporary folder, removed when dropped.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir =
            std::env::temp_dir().join(format!("hyperme-rig-google-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(std::fs::canonicalize(dir).unwrap())
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scenario(dir: &Path, google: Google) -> Scenario {
    Scenario {
        data_dir: dir.join("data"),
        logs_dir: dir.join("logs"),
        microphone: Microphone::default(),
        speech: Speech {
            transcript: "invented".to_owned(),
            transcripts: Vec::new(),
            delay_ms: 0,
            protocol: Default::default(),
        },
        cleanup: Cleanup {
            text: "Invented.".to_owned(),
            replies: Vec::new(),
            limited: false,
            fallback: None,
            too_long: None,
            limited_has: None,
        },
        keys: Vec::new(),
        google: Some(google),
        commands: Vec::new(),
        hide_hyper: false,
        selection: None,
        github: None,
        tasks: Vec::new(),
        day_start: None,
        max_length_s: None,
        old_max_length: false,
        meetings: false,
        meeting_phrases: Vec::new(),
        learn_quiet_s: None,
        exit_ms: 0,
        real_call_sense: false,
        real_streams: false,
    }
}

/// AC-12: the accounts are written into the first config with the features named (and the
/// implied ones) and the scopes they need as granted; the registry the app builds moves the
/// Google preset's five addresses to the stand-in, and every other field, and every other
/// connector, is the shipped one.
#[test]
fn the_google_preset_is_moved_and_nothing_else() {
    let text = with_accounts(&config_text(41001, 41002).unwrap(), &google(seed_file())).unwrap();
    let config = hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
    let accounts = &config.connectors.accounts;
    assert_eq!(accounts.len(), 2, "{accounts:?}");
    let rig = accounts.iter().find(|a| a.label == "rig").unwrap();
    assert_eq!(rig.connector, GOOGLE);
    for feature in ["gmail", "gmail.drafts", "calendar"] {
        assert!(
            rig.features.iter().any(|f| f == feature),
            "{feature}: {rig:?}"
        );
    }
    let granted = rig.granted_scopes.clone().unwrap();
    assert!(
        granted.iter().any(|s| s == READONLY) && granted.iter().any(|s| s == COMPOSE),
        "{granted:?}"
    );

    let _scenario =
        crate::rig::forced::scenario(scenario(Path::new("/unused"), google(seed_file())));
    let _addresses = forced::addresses(invented());
    let moved = crate::connectors::app_registry(None, &config.connectors).unwrap();
    let shipped = cs::registry(None, &config.connectors).unwrap();
    let real = shipped.get(GOOGLE).unwrap();
    let mut google = moved.get(GOOGLE).unwrap().clone();

    let (Auth::OAuth(endpoints), Auth::OAuth(real_endpoints)) = (&mut google.auth, &real.auth)
    else {
        panic!("the Google preset is not OAuth")
    };
    assert_eq!(endpoints.auth_url, invented().auth);
    assert_eq!(endpoints.token_url, invented().token);
    assert_eq!(endpoints.revoke_url, Some(invented().revoke));
    *endpoints = real_endpoints.clone();
    let mut ids = Vec::new();
    for (server, real_server) in google.servers.iter_mut().zip(&real.servers) {
        let want = match server.id.as_str() {
            "gmail" => invented().gmail,
            "calendar" => invented().calendar,
            other => panic!("a server the stand-in does not play: {other}"),
        };
        assert_eq!(server.transport, Transport::Http(want), "{}", server.id);
        ids.push(server.id.clone());
        server.transport = real_server.transport.clone();
    }
    ids.sort();
    assert_eq!(ids, ["calendar", "gmail"]);
    assert_eq!(&google, real, "a field besides the five addresses moved");
    let others = |r: &Registry| {
        r.connectors()
            .iter()
            .filter(|c| c.id != GOOGLE)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(others(&moved), others(&shipped));
}

/// AC-13: the keychain the scenario fills is the in-memory one; it holds the invented client and
/// the refresh token of each account that starts signed in, none for one that does not; and the
/// real Keychain is never called.
#[test]
fn a_google_scenario_is_sealed() {
    let before = hyperme_platform::keychain::keychain_calls();
    let store = KeychainStore::in_memory("ai.hyperme.rig-google-sealed-test");
    assert!(store.is_in_memory());
    seal(&google(seed_file()), &store).unwrap();
    let client = hyperme_providers::setup::load_client(&store, GOOGLE)
        .unwrap()
        .unwrap();
    assert_eq!(client.client_id, CLIENT_ID);
    assert_eq!(
        store.get("google:rig").unwrap(),
        Some(StandIn::refresh_token("rig"))
    );
    assert_eq!(store.get("google:later").unwrap(), None);
    assert_eq!(hyperme_platform::keychain::keychain_calls(), before);
}

/// AC-15: a restart within one run starts the stand-in on new ports from the seed, appends a
/// start line to the record file, fills the in-memory keychain again, and keeps the config as it
/// was, `granted_scopes` from an earlier sign-in included. A restart is a new process: here the
/// first start is `prepare`, and the second is its Google part, `begin`, since the first start's
/// speech and cleanup stand-ins still hold their ports in this test process.
#[test]
fn a_restart_starts_the_google_stand_in_afresh() {
    let dir = Dir::new("restart");
    let scenario = scenario(&dir.0, google(seed_file()));
    prepare(&scenario).unwrap();
    let first = super::addresses().unwrap();
    let config = scenario.data_dir.join("config.toml");
    let record = scenario.data_dir.join(RECORD);
    assert!(record.exists(), "no record file at the first start");
    // As a sign-in that granted less would leave it.
    let text = std::fs::read_to_string(&config).unwrap();
    let narrowed = text.replacen(&format!("\"{COMPOSE}\", "), "", 1);
    assert_ne!(
        narrowed, text,
        "the config holds no compose scope to narrow"
    );
    std::fs::write(&config, &narrowed).unwrap();
    let keychain = KeychainStore::in_memory(crate::connectors::TEST_COPY_KEYCHAIN_SERVICE);
    keychain.delete("google:rig").unwrap();

    begin(scenario.google.as_ref().unwrap(), &scenario.data_dir).unwrap();
    let second = super::addresses().unwrap();
    assert_ne!(first.gmail, second.gmail, "the same port after a restart");
    assert_ne!(first.token, second.token);
    assert_eq!(std::fs::read_to_string(&config).unwrap(), narrowed);
    assert_eq!(
        keychain.get("google:rig").unwrap(),
        Some(StandIn::refresh_token("rig"))
    );
    let lines = std::fs::read_to_string(&record).unwrap();
    assert!(
        lines.lines().any(|l| l.contains("\"start\":true")),
        "no start line: {lines}"
    );
}

/// AC-15: a stand-in that cannot start refuses the scenario, and under `[google]` the registry
/// is never built without the stand-in's addresses, so never with Google's real ones.
#[test]
fn no_stand_in_no_run() {
    let dir = Dir::new("refused");
    let missing = scenario(&dir.0, google(dir.0.join("no-such-seed.toml")));
    let why = prepare(&missing).unwrap_err();
    assert!(why.contains("cannot read the seed"), "{why}");
    let relative = scenario(&dir.0, google(PathBuf::from("rig/google/two-threads.toml")));
    let why = prepare(&relative).unwrap_err();
    assert!(why.contains("absolute"), "{why}");

    let connectors = hyperme_core::config::Connectors::default();
    let shipped = cs::registry(None, &connectors).unwrap();
    let mut registry = shipped.clone();
    let why = rehome_if(&mut registry, true, None).unwrap_err();
    assert!(why.contains("never used"), "{why}");
    // AC-16: without `[google]`, nothing moves.
    rehome_if(&mut registry, false, None).unwrap();
    assert_eq!(registry.connectors(), shipped.connectors());
}

/// AC-15a: no app code outside `connectors::app_registry` builds the registry: every call of
/// `connector_settings::registry` or `Registry::load` outside test modules is listed here, and
/// there is one.
#[test]
fn one_registry_builder() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    let mut dirs = vec![src.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.push(path);
            }
        }
    }
    assert!(
        files.len() > 20,
        "the app's sources were not found: {files:?}"
    );
    let mut calls = Vec::new();
    for file in files {
        let name = file
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        // Test files and the rig's own: neither is app code a user runs.
        if name.ends_with("tests.rs") || name.starts_with("rig") {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let code = [
            "\n#[cfg(test)]\nmod ",
            "\n#[cfg(test)]\npub(crate) mod tests {",
        ]
        .iter()
        .filter_map(|tests| text.find(tests))
        .min()
        .map_or(text.as_str(), |end| &text[..end]);
        for (n, line) in code.lines().enumerate() {
            if [
                "connector_settings::registry(",
                "cs::registry(",
                "Registry::load(",
            ]
            .iter()
            .any(|call| line.contains(call))
            {
                calls.push(format!("{name}:{}", n + 1));
            }
        }
    }
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].starts_with("connectors.rs:"), "{calls:?}");
    let connectors = include_str!("../../connectors.rs");
    let line: usize = calls[0].rsplit(':').next().unwrap().parse().unwrap();
    let before = &connectors.lines().take(line).collect::<Vec<_>>().join("\n");
    let last_fn = before.rfind("fn ").unwrap();
    assert!(
        before[last_fn..].starts_with("fn app_registry("),
        "the one call is not in app_registry: {}",
        &before[last_fn..last_fn + 40]
    );
}

/// Spec 975 AC-28, AC-29: `/rig/drafts` counts the drafts each account's seed holds, so a saved
/// draft shows as one more; an account the stand-in does not serve is left out.
#[tokio::test]
async fn the_drafts_are_counted_per_account() {
    let given = google(seed_file());
    let seed = seed(&given.seed).unwrap();
    let standin = StandIn::try_google(
        vec![hyperme_standin::Account {
            label: "rig".to_owned(),
            token: access_token("rig"),
            seed: seed.clone(),
        }],
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        drafts_of(&standin, &["rig", "nobody"]),
        serde_json::json!({"rig": seed.drafts.len()})
    );
}

/// Issue #1072: run on any day, here 15 January 2027 (past the 24 December 2026 the fixed dates
/// expired on), the seed's mail stays inside the mail cache's window and its answer window, none
/// of it in the future, and its events keep their time of day and their place after the mail.
#[test]
fn the_seed_is_dated_to_the_run() {
    use time::format_description::well_known::Rfc3339;
    use time::{Duration, OffsetDateTime, macros::datetime};

    let file = seed(&seed_file()).unwrap();
    let now = datetime!(2027-01-15 08:00 UTC);
    let dated = dated_to(file.clone(), now).unwrap();
    let ms = |at: OffsetDateTime| (at.unix_timestamp_nanos() / 1_000_000) as i64;
    let inbox: Vec<i64> = dated
        .threads
        .iter()
        .filter(|t| !t.trashed)
        .map(|t| t.messages.last().unwrap().internal_date.unwrap())
        .collect();
    let newest = *inbox.iter().max().unwrap();
    assert!(
        newest <= ms(now) && newest > ms(now - Duration::days(1)),
        "the newest message at {newest} is not in the day before {now}"
    );
    for at in inbox {
        // Inside the mail cache's 14 days and the 7 days a thread waits for an answer.
        assert!(at <= ms(now) && at >= ms(now - Duration::days(7)), "{at}");
        assert!(at >= ms(now - hyperme_core::sync::KEEP_MAIL), "{at}");
    }
    // Every date moved by the same whole number of days.
    let shift = dated.threads[0].messages[0].internal_date.unwrap()
        - file.threads[0].messages[0].internal_date.unwrap();
    assert_eq!(shift % 86_400_000, 0);
    for (moved, was) in dated.threads.iter().zip(&file.threads) {
        let date = |t: &hyperme_standin::google::Thread| t.messages[0].internal_date.unwrap();
        assert_eq!(date(moved) - date(was), shift, "{}", moved.id);
    }
    // The seed has an all-day event of several days, as bare dates; it covers the run's own day.
    let trip = dated.events.iter().find(|e| e.id == "event-trip").unwrap();
    assert_eq!(
        (trip.start.as_str(), trip.end.as_str()),
        ("2027-01-13", "2027-01-17")
    );
    for (moved, was) in dated.events.iter().zip(&file.events) {
        let at = |s: &str| {
            OffsetDateTime::parse(s, &Rfc3339)
                .or_else(|_| OffsetDateTime::parse(&format!("{s}T00:00:00Z"), &Rfc3339))
                .unwrap()
        };
        assert_eq!(
            ms(at(&moved.start)) - ms(at(&was.start)),
            shift,
            "{}",
            moved.id
        );
        assert_eq!(ms(at(&moved.end)) - ms(at(&was.end)), shift, "{}", moved.id);
    }
}

/// Spec 922 AC-21: two accounts can hold other mail; one with no seed of its own has the scenario's.
#[test]
fn an_account_may_have_its_own_seed() {
    let mut google = google(seed_file());
    google.accounts[1].seed = Some(seed_file().with_file_name("agent.toml"));
    let seeds: Vec<Seed> = google
        .accounts
        .iter()
        .map(|account| seed(seed_of(&google, account)).unwrap())
        .collect();
    assert_eq!(seeds[0], rig_seed("two-threads.toml"));
    assert_eq!(seeds[1], rig_seed("agent.toml"));
    assert_ne!(seeds[0], seeds[1]);
}

fn panel_seed() -> Seed {
    rig_seed("panel.toml")
}

fn rig_seed(name: &str) -> Seed {
    let file = std::fs::canonicalize(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../rig/google")
            .join(name),
    )
    .unwrap();
    seed(&file).unwrap()
}

/// Spec 1049 AC-7 (the seeded event, with Join): the panel seed's event marked `later_today` is
/// placed an hour after the run starts, on its own local day, keeping its length and its meeting
/// link; late in the day it starts halfway to midnight and ends a minute before; the other
/// events stay where `dated_to` put them.
#[test]
fn an_event_is_placed_later_today() {
    use time::macros::{datetime, offset};
    let at =
        |s: &str| OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).unwrap();
    let seed = panel_seed();
    let morning = later_today(seed.clone(), datetime!(2027-01-15 08:00 UTC), offset!(+1)).unwrap();
    let standup = &morning.events[0];
    assert_eq!(
        standup.html_link.as_deref(),
        Some("https://meet.example.net/rig-standup")
    );
    assert_eq!(at(&standup.start), datetime!(2027-01-15 10:00 +1));
    assert_eq!(at(&standup.end), datetime!(2027-01-15 10:15 +1));
    assert_eq!(
        morning.events[1], seed.events[1],
        "an event not marked stays"
    );
    let late = later_today(seed, datetime!(2027-01-15 22:40 UTC), offset!(+1)).unwrap();
    assert_eq!(at(&late.events[0].start), datetime!(2027-01-15 23:50 +1));
    assert_eq!(at(&late.events[0].end), datetime!(2027-01-15 23:59 +1));
}

/// Spec 1291 AC-27: the `calendar` start's seed reads, with the three kinds of event of its test.
#[test]
fn the_reminders_seed_reads() {
    let seed = rig_seed("reminders.toml");
    let said: Vec<_> = (seed.events.iter())
        .map(|e| (e.uses_default_reminders, e.reminders.len()))
        .collect();
    assert_eq!(seed.default_reminders.len(), 2);
    assert_eq!(said, [(Some(true), 0), (Some(false), 2), (Some(false), 0)]);
}

/// Spec 1049 AC-7 (Join on the event to come), issue #1154: at any hour a run starts, in any zone,
/// each seed's event of the day (the panel's holds the meeting link) is the next one to come: no
/// other event is under way or starts before it. The seed's other event, dated to the run, landed at
/// 15:00 UTC on the run's day, so from 14:00 to 16:00 UTC Join opened nothing.
#[test]
fn the_event_with_the_link_is_always_the_next() {
    use time::macros::{datetime, offset};
    let at =
        |s: &str| OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).unwrap();
    for (name, offset) in ["panel.toml", "panel-http.toml", "agent.toml"]
        .into_iter()
        .flat_map(|n| {
            [
                offset!(-10),
                offset!(-2),
                offset!(UTC),
                offset!(+1),
                offset!(+9),
            ]
            .map(|o| (n, o))
        })
    {
        for minutes in (0..24 * 60).step_by(10) {
            let now = datetime!(2027-01-15 00:00 UTC) + time::Duration::minutes(minutes);
            let seed = later_today(dated_to(rig_seed(name), now).unwrap(), now, offset).unwrap();
            let link = seed.events.iter().find(|e| e.later_today).unwrap();
            for other in seed.events.iter().filter(|e| !e.later_today) {
                assert!(
                    at(&other.end) <= now || at(&other.start) > at(&link.start),
                    "{name} at {now} ({offset}): {} is under way or comes first",
                    other.id
                );
            }
            assert!(at(&link.start) > now, "{name} at {now} ({offset})");
        }
    }
}

/// Spec 1049 AC-7 ("a connector's approval"): a scenario's approval script naming an account
/// makes only that account's calls of the tool wait for an OK the app's unattended pull never
/// gives; the other account's same call is answered from its seed. And AC-8 ("a new reply on that
/// thread"): a reply added while the stand-in runs is in the thread's next read.
#[tokio::test]
async fn one_account_waits_for_an_ok_and_a_reply_arrives() {
    use hyperme_providers::mcp::{AccountAuth, ConnectorError, RemoteServer};
    use std::sync::Arc;
    let seed = panel_seed();
    let account = |label: &str| hyperme_standin::Account {
        label: label.to_owned(),
        token: access_token(label),
        seed: seed.clone(),
    };
    let standin = StandIn::try_google(vec![account("rig"), account("work")], None)
        .await
        .unwrap();
    apply(
        &standin,
        &GoogleScript {
            tool: Some("list_events".to_owned()),
            approval: Some(1),
            account: Some("work".to_owned()),
            ..GoogleScript::default()
        },
    )
    .unwrap();
    let dir = Dir::new("approval-for");
    let store = Arc::new(
        hyperme_platform::task_store::SqliteTaskStore::open(&dir.0.join("t.sqlite3")).unwrap(),
    );
    let keys = Arc::new(KeychainStore::in_memory("HyperMe rig approval-for unit"));
    let server = |label: &str, id: &str, url: String| {
        keys.set(&format!("google:{label}"), &access_token(label))
            .unwrap();
        RemoteServer::new(
            id,
            &url,
            Arc::new(AccountAuth::stored(
                keys.clone(),
                &format!("google:{label}"),
                None,
            )),
            store.clone(),
            Arc::new(|| time::Date::MIN),
        )
    };
    let allow = ["list_events".to_owned(), "get_thread".to_owned()];
    let listed = server("rig", "calendar", standin.calendar_url())
        .call_tool("list_events", None, &allow)
        .await
        .unwrap();
    assert_ne!(listed.is_error, Some(true));
    let asked = server("work", "calendar", standin.calendar_url())
        .call_tool("list_events", None, &allow)
        .await;
    assert!(
        matches!(asked, Err(ConnectorError::ApprovalNeeded(_))),
        "{asked:?}"
    );

    assert_eq!(standin.add_reply("thread-none", 1), 0);
    assert_eq!(standin.add_reply("thread-t1", 1_797_000_000_000), 2);
    let messages = standin.seed("rig").unwrap().threads[0].messages.clone();
    let reply = messages.last().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(reply.sender, messages[0].sender);
    assert_eq!(reply.subject.as_deref(), Some("Re: Lunch on Thursday?"));
    assert_eq!(reply.internal_date, Some(1_797_000_000_000));
    assert!(reply.labels.iter().any(|l| l == "INBOX"));
}
