//! Spec 1049 AC-8: a scenario's `[github]`. The stand-in GitHub issues server
//! (`crates/hyperme-standin`, `github.rs`) is started on a fresh loopback port before the
//! connector layer starts; one GitHub account is added to the scenario's first `config.toml` as
//! a sign-in adds it; an invented token goes into the in-memory keychain; and the one function
//! that builds the app's registry (`connectors::app_registry`) moves the GitHub preset's issues
//! server, and nothing else, to the stand-in. So the app's own pull mirrors the seed's issues as
//! tasks, ticking one done offers to close it, and a yes reaches the stand-in, which keeps the
//! close (`GET /rig/github`). A scenario whose stand-in cannot start is refused: no run goes on
//! with GitHub's real address.
//!
//! ```toml
//! [github]
//! seed = "/abs/path/rig/github/panel.toml"   # invented; in the repository
//! label = "rig"                              # the account, `github:rig`
//! ```

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use hyperme_core::registry::{Registry, Transport};
use hyperme_core::secrets::SecretStore;
use hyperme_standin::StandIn;
use hyperme_standin::github::Seed;
use serde::Deserialize;

/// The preset the stand-in plays, and its one server.
pub const GITHUB: &str = "github";
const ISSUES: &str = "issues";
/// The record's file in the scenario's data folder.
pub const RECORD: &str = "github-calls.jsonl";

/// A scenario's `[github]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GitHub {
    /// The seed's TOML file: an absolute path, as the scenario's folders are.
    pub seed: PathBuf,
    /// The account's label: the account is `github:<label>`.
    #[serde(default = "rig")]
    pub label: String,
}

fn rig() -> String {
    "rig".to_owned()
}

/// The invented token the stand-in accepts and the keychain holds for `label`.
fn token(label: &str) -> String {
    format!("standin-github-{label}")
}

/// The running stand-in of this process, and its issues server's address.
static RUNNING: Mutex<Option<(StandIn, String)>> = Mutex::new(None);

/// This run's issues server address, once [`begin`] ran.
fn address() -> Option<String> {
    RUNNING
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .map(|(_, url)| url.clone())
}

/// Reads the seed file: invented issues in the repository.
pub fn seed(github: &GitHub) -> Result<Seed, String> {
    if !github.seed.is_absolute() {
        return Err(format!(
            "github.seed must be an absolute path: {}",
            github.seed.display()
        ));
    }
    let text = std::fs::read_to_string(&github.seed)
        .map_err(|e| format!("cannot read the seed {}: {e}", github.seed.display()))?;
    toml::from_str(&text).map_err(|e| format!("the seed {}: {e}", github.seed.display()))
}

/// What each start of a scenario with `[github]` does, before the connector layer starts: the
/// stand-in on a fresh port, its record in `data_dir`, and the account's token in the in-memory
/// keychain. A restart runs it again; the config, written at the first start only, is kept.
pub fn begin(github: &GitHub, data_dir: &Path) -> Result<(), String> {
    let seed = seed(github)?;
    let standin = tauri::async_runtime::block_on(StandIn::try_github(
        token(&github.label),
        seed,
        Some(data_dir.join(RECORD)),
    ))
    .map_err(|e| format!("the stand-in GitHub issues server cannot start: {e}"))?;
    let url = standin.github_url();
    *RUNNING.lock().unwrap_or_else(|p| p.into_inner()) = Some((standin, url));
    seal(
        github,
        &hyperme_platform::keychain::KeychainStore::in_memory(
            crate::connectors::TEST_COPY_KEYCHAIN_SERVICE,
        ),
    )
}

/// Puts the account's invented token into `store`, the scenario's in-memory keychain, where a
/// device sign-in keeps it (`github:<label>`).
pub fn seal(github: &GitHub, store: &dyn SecretStore) -> Result<(), String> {
    store
        .set(&format!("{GITHUB}:{}", github.label), &token(&github.label))
        .map_err(|e| e.to_string())
}

/// The scenario's first `config.toml` with its GitHub account added, its issues server on.
pub fn with_account(text: &str, github: &GitHub) -> Result<String, String> {
    let config = hyperme_core::config::Config::parse(text, Path::new("config.toml"))
        .map_err(|e| e.to_string())?;
    let mut connectors = config.connectors.clone();
    hyperme_core::connector_setup::add_account(
        &mut connectors,
        GITHUB,
        &github.label,
        &[ISSUES.to_owned()],
        None,
    )?;
    hyperme_core::connector_settings::write_connectors(text, &connectors).map_err(|e| e.to_string())
}

/// `GET /rig/github`: the issues the stand-in closed in this run, `owner/repo#number`, in order:
/// `{"closed": [...]}`, empty without a stand-in.
pub fn closed() -> serde_json::Value {
    let running = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    let closed = running
        .as_ref()
        .map(|(standin, _)| standin.github_closed())
        .unwrap_or_default();
    serde_json::json!({ "closed": closed })
}

/// `POST /rig/github/reopen/<owner>/<repo>/<number>`: the stand-in opens that closed issue again,
/// as someone at GitHub would (issue #1138). False without a stand-in, or when its seed holds no
/// such closed issue.
pub fn reopen(name: &str) -> bool {
    let running = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    running
        .as_ref()
        .is_some_and(|(standin, _)| standin.github_reopen(name))
}

/// Moves the GitHub preset's issues server to `to`, and nothing else.
pub fn rehome(registry: &mut Registry, to: &str) -> Result<(), String> {
    let github = registry.get_mut(GITHUB).ok_or("no GitHub preset loaded")?;
    for server in &mut github.servers {
        if server.id != ISSUES {
            return Err(format!(
                "the GitHub preset has a server the stand-in does not play: {}",
                server.id
            ));
        }
        server.transport = Transport::Http(to.to_owned());
    }
    Ok(())
}

/// Under a scenario with `[github]`, moves the loaded registry's GitHub preset to this run's
/// stand-in; without its address, refuses, so no registry is built with GitHub's real one.
/// Elsewhere it changes nothing.
pub fn rehome_for_scenario(registry: &mut Registry) -> Result<(), String> {
    let github = super::scenario().is_some_and(|s| s.github.is_some());
    rehome_if(registry, github, address())
}

fn rehome_if(registry: &mut Registry, github: bool, to: Option<String>) -> Result<(), String> {
    if !github {
        return Ok(());
    }
    let to = to.ok_or(
        "the stand-in GitHub issues server is not running, so the registry is not built: \
         under a rig scenario GitHub's real address is never used",
    )?;
    rehome(registry, &to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyperme_core::connector_settings as cs;
    use hyperme_core::tasks::{Source, Task};
    use std::sync::Arc;

    fn seed_file() -> PathBuf {
        std::fs::canonicalize(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rig/github/panel.toml"),
        )
        .unwrap()
    }

    /// Spec 1049 AC-8: the scenario's account is written into the first config with its issues
    /// server on; the registry the app builds moves only the issues server to the stand-in (and
    /// none is built under `[github]` without it); the seed's issue, mirrored as the pull mirrors
    /// it, gets the offer to close it; and the close a yes sends (as `tasks_close_at_source`,
    /// through the app's own client and the keychain's token) reaches the stand-in, which keeps
    /// it. Before the yes, the stand-in has closed nothing.
    #[tokio::test]
    async fn a_close_offer_reaches_the_github_stand_in() {
        let given = GitHub {
            seed: seed_file(),
            label: "rig".to_owned(),
        };
        let text = with_account(hyperme_core::config::DEFAULT_CONFIG, &given).unwrap();
        let config = hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
        let entry = &config.connectors.accounts[0];
        assert_eq!(entry.id(), "github:rig");
        assert_eq!(entry.features, [ISSUES]);

        let seeded = seed(&given).unwrap();
        let issue = seeded.issues.iter().find(|i| !i.closed).unwrap().clone();
        let standin = StandIn::try_github(token("rig"), seeded, None)
            .await
            .unwrap();
        let shipped = cs::registry(None, &config.connectors).unwrap();
        let mut registry = shipped.clone();
        assert!(rehome_if(&mut registry, true, None).is_err());
        rehome_if(&mut registry, false, None).unwrap();
        rehome_if(&mut registry, true, Some(standin.github_url())).unwrap();
        let moved = registry.get(GITHUB).unwrap();
        assert_eq!(
            moved.servers[0].transport,
            Transport::Http(standin.github_url())
        );
        let mut back = moved.clone();
        back.servers[0].transport = shipped.get(GITHUB).unwrap().servers[0].transport.clone();
        assert_eq!(
            &back,
            shipped.get(GITHUB).unwrap(),
            "only the address moved"
        );
        assert_eq!(registry.get("google"), shipped.get("google"));

        let link = format!("https://github.com/{}/issues/{}", issue.repo, issue.number);
        let task = Task {
            source: Source::Mirror {
                name: ISSUES.to_owned(),
                account: Some("github:rig".to_owned()),
                reference: link.clone(),
                url: Some(link),
                untrusted: true,
            },
            ..Task::new(1, &issue.title, 0, time::Date::MIN)
        };
        let offer = hyperme_core::sync::close_offer(&task, &registry, &config.connectors)
            .expect("an offer to close the seeded issue");
        assert!(offer.question.contains(&issue.name()), "{}", offer.question);

        let keys = hyperme_platform::keychain::KeychainStore::in_memory("HyperMe rig github unit");
        seal(&given, &keys).unwrap();
        let auth = hyperme_providers::setup::account_auth(
            registry.get(GITHUB).unwrap(),
            Arc::new(keys),
            "github:rig",
        )
        .unwrap();
        let file =
            std::env::temp_dir().join(format!("hyperme-rig-github-{}.sqlite3", std::process::id()));
        let store = Arc::new(hyperme_platform::task_store::SqliteTaskStore::open(&file).unwrap());
        let remote = hyperme_providers::mcp::RemoteServer::new(
            ISSUES,
            &standin.github_url(),
            Arc::new(auth),
            store,
            Arc::new(|| time::Date::MIN),
        );
        let serde_json::Value::Object(arguments) = offer.arguments else {
            panic!("the close has arguments");
        };
        assert!(standin.github_closed().is_empty());
        let result = remote
            .call_tool(
                &offer.tool,
                Some(arguments),
                std::slice::from_ref(&offer.tool),
            )
            .await
            .unwrap();
        let _ = std::fs::remove_file(&file);
        assert_ne!(result.is_error, Some(true));
        assert_eq!(standin.github_closed(), [issue.name()]);
    }
}
