//! The Knowledge page's commands (spec 12, `learned.md`, R-105 to R-122): the turn on the folder, the
//! clock and the places. What a row asks and what a click does are `hyperme_platform::knowledge_page`'s.
//! The words cross to the page and are kept here only to take a click back; none reaches a log, so no
//! type here prints them.

use std::sync::{LazyLock, Mutex};

use hyperme_core::config::{self, ConfigError, FromChat, SetLearning};
use hyperme_core::config_file::ConfigFile;
use hyperme_core::knowledge::change::{From as Source, SourceKind};
use hyperme_core::knowledge::page::Kind;
use hyperme_core::secrets::SecretStore;
use hyperme_platform::knowledge_page::{
    self as page, Asks, Did, Do, Held, Say, Seen, Side, Stopped, What,
};
use hyperme_platform::learned::State;
use hyperme_platform::learning::too_low;
use hyperme_platform::questions::rfc3339;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager as _, Runtime};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::learn_questions::{self, Here};
use crate::remember_card::places;

/// What a wrong click needs, until the page is left. Always taken before the turn on the folder, never
/// while holding it.
static HELD: LazyLock<Mutex<Held>> = LazyLock::new(Mutex::default);

/// What the user saw of a row when they clicked.
#[derive(Serialize, Deserialize, specta::Type)]
pub struct SeenFact {
    fact: String,
    words: String,
    page: Option<String>,
    ends: Option<String>,
    against: Option<String>,
}

/// No word of a fact is printed (R-79).
impl std::fmt::Debug for SeenFact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeenFact").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum PageKind {
    Person,
    Company,
    Project,
    Me,
}

#[derive(Serialize, specta::Type)]
pub struct KnownPage {
    id: String,
    /// With what tells it apart, where it is an answer.
    name: String,
}

#[derive(Serialize, specta::Type)]
pub struct FactSource {
    /// `chat`, `mail`, `meeting` or `task`.
    kind: &'static str,
    title: String,
    /// `2026-12-18`.
    day: String,
}

#[derive(Serialize, specta::Type)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum RowAsks {
    WhoIs {
        name: String,
        kinds: Vec<PageKind>,
    },
    Whose {
        title: String,
        pages: Vec<KnownPage>,
    },
    Private,
    OfYou,
    NotYet,
    Shown,
}

#[derive(Serialize, specta::Type)]
pub struct WaitingFact {
    seen: SeenFact,
    page: Option<String>,
    said: String,
    source: FactSource,
    asks: RowAsks,
    private: bool,
    of_you: bool,
}

/// One of two that do not agree.
#[derive(Serialize, specta::Type)]
pub struct FactSide {
    seen: SeenFact,
    page: String,
    /// The exact words it comes from; none for what the user told Hyper.
    said: Option<String>,
    dates: Option<String>,
    told: bool,
    source: Option<FactSource>,
}

/// A name in the words, and the page it leads to.
#[derive(Serialize, specta::Type)]
pub struct FactName {
    said: String,
    /// `None` when it leads nowhere yet.
    page: Option<KnownPage>,
    /// The words that settled it.
    why: Option<String>,
}

#[derive(Serialize, specta::Type)]
pub struct LearnedFact {
    seen: SeenFact,
    at_ms: i64,
    page: String,
    /// `current`, `replaced`, `wrong`, `deleted` (its line is not on its page) or `no_page` (its page is
    /// not in the folder).
    state: &'static str,
    private: bool,
    stays_out: bool,
    said: String,
    /// `None` when the user told Hyper.
    source: Option<FactSource>,
    chat: Option<i64>,
    names: Vec<FactName>,
    replaced: Option<String>,
    /// For a deleted one: the pages that still have it.
    still_on: Vec<StillThere>,
}

#[derive(Serialize, specta::Type)]
pub struct StillThere {
    page: String,
    /// In words of the user's.
    otherwise: bool,
}

#[derive(Serialize, specta::Type)]
pub struct KnowledgeView {
    closed: Option<String>,
    waiting: Vec<WaitingFact>,
    disagree: Vec<[FactSide; 2]>,
    learned: Vec<LearnedFact>,
    /// There are more learned facts than these.
    more: bool,
    pages: Vec<KnownPage>,
    unread: usize,
    /// The pages whose text cannot be read.
    no_text: Vec<String>,
    /// How many facts are gone from their pages, whatever is searched for (R-145).
    gone: usize,
    missing: Vec<String>,
    not_gone: Vec<NotForgotten>,
    /// Learning from Chat is on.
    learns: bool,
}

/// A forgotten fact that can still be read somewhere.
#[derive(Serialize, specta::Type)]
pub struct NotForgotten {
    fact: String,
    /// The name of the page. `None` when only HyperMe's own log has it.
    page: Option<String>,
    /// It can be forgotten again.
    again: bool,
}

/// The answer to a row that waits.
#[derive(Deserialize, specta::Type)]
#[serde(tag = "say", rename_all = "snake_case")]
pub enum RowAnswer {
    Keep,
    Is { kind: PageKind },
    Of { page: String },
    Discard,
}

#[derive(Deserialize, specta::Type)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum FactAct {
    Undo,
    Wrong,
    Link {
        said: String,
        was: Option<String>,
        to: Option<String>,
    },
    NotPrivate,
    PutBack {
        private: bool,
    },
}

#[derive(Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum ClickEnd {
    Done,
    NotYet,
    AsksMore,
    Known,
    Wrong,
    OwesNothing,
    Changed,
    ChatGone,
    NoHistory,
    Off,
}

#[derive(Serialize, specta::Type)]
pub struct ClickDid {
    what: ClickEnd,
    undo: Option<u32>,
    left: Vec<String>,
}

impl From<Seen> for SeenFact {
    fn from(seen: Seen) -> Self {
        let Seen {
            fact,
            words,
            page,
            ends,
            against,
        } = seen;
        Self {
            fact,
            words,
            page,
            ends,
            against,
        }
    }
}

impl From<SeenFact> for Seen {
    fn from(seen: SeenFact) -> Self {
        let SeenFact {
            fact,
            words,
            page,
            ends,
            against,
        } = seen;
        Self {
            fact,
            words,
            page,
            ends,
            against,
        }
    }
}

impl From<PageKind> for Kind {
    fn from(kind: PageKind) -> Self {
        match kind {
            PageKind::Person => Self::Person,
            PageKind::Company => Self::Organisation,
            PageKind::Project => Self::Context,
            PageKind::Me => Self::Me,
        }
    }
}

/// A meeting is never an answer to "who is".
fn kind(kind: Kind) -> Option<PageKind> {
    match kind {
        Kind::Person => Some(PageKind::Person),
        Kind::Organisation => Some(PageKind::Company),
        Kind::Context => Some(PageKind::Project),
        Kind::Me => Some(PageKind::Me),
        Kind::Meeting => None,
    }
}

fn source(from: Source) -> FactSource {
    FactSource {
        kind: match from.kind {
            SourceKind::Question => "chat",
            SourceKind::Mail => "mail",
            SourceKind::Meeting => "meeting",
            SourceKind::Task => "task",
        },
        title: from.title,
        day: from.day,
    }
}

fn known((name, id): (String, String)) -> KnownPage {
    KnownPage { id, name }
}

fn waiting(row: page::Waiting) -> WaitingFact {
    WaitingFact {
        seen: row.seen.into(),
        page: row.page,
        said: row.said,
        source: source(row.source),
        asks: match row.asks {
            Asks::WhoIs { name, kinds } => RowAsks::WhoIs {
                name,
                kinds: kinds.into_iter().filter_map(kind).collect(),
            },
            Asks::Whose { title, pages } => RowAsks::Whose {
                title,
                pages: pages.into_iter().map(known).collect(),
            },
            Asks::Private => RowAsks::Private,
            Asks::OfYou => RowAsks::OfYou,
            Asks::NotYet => RowAsks::NotYet,
            Asks::Shown => RowAsks::Shown,
        },
        private: row.private,
        of_you: row.of_you,
    }
}

fn side(side: Side) -> FactSide {
    FactSide {
        seen: side.seen.into(),
        page: side.page,
        said: side.source.is_some().then_some(side.said),
        dates: side.dates,
        told: side.told,
        source: side.source.map(source),
    }
}

fn learned(learned: page::Learned) -> LearnedFact {
    let row = learned.row;
    let at = OffsetDateTime::parse(&row.at, &Rfc3339).map_or(0, OffsetDateTime::unix_timestamp);
    let links = row.links.into_iter().map(|link| FactName {
        said: link.said,
        page: Some(known(link.page)),
        why: link.why,
    });
    let open = row.open.into_iter().map(|open| FactName {
        said: open.said,
        page: None,
        why: None,
    });
    LearnedFact {
        seen: SeenFact {
            fact: row.fact,
            words: row.words,
            page: Some(row.page.1),
            ends: None,
            against: None,
        },
        at_ms: at * 1000,
        page: row.page.0,
        state: match row.state {
            State::Current => "current",
            State::Past => "replaced",
            State::Wrong => "wrong",
            State::Deleted => "deleted",
            State::NoPage => "no_page",
        },
        private: row.private,
        stays_out: learned.stays_out,
        said: row.said,
        source: row.source.map(source),
        chat: learned.chat,
        names: links.chain(open).collect(),
        replaced: row.replaced,
        still_on: row
            .deleted
            .into_iter()
            .flat_map(|(_, pages)| pages)
            .map(|one| StillThere {
                page: one.page,
                otherwise: one.otherwise,
            })
            .collect(),
    }
}

fn did(did: Did) -> ClickDid {
    ClickDid {
        what: match did.what {
            What::Done => ClickEnd::Done,
            What::NotYet => ClickEnd::NotYet,
            What::AsksMore => ClickEnd::AsksMore,
            What::Known => ClickEnd::Known,
            What::Wrong => ClickEnd::Wrong,
            What::OwesNothing => ClickEnd::OwesNothing,
            What::Changed => ClickEnd::Changed,
            What::ChatGone => ClickEnd::ChatGone,
            What::NoHistory => ClickEnd::NoHistory,
            What::Off => ClickEnd::Off,
        },
        undo: did.undo,
        left: did.left,
    }
}

/// Off the app's own threads: it reads files, and waits for whatever else is at the folder.
pub(crate) async fn away<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&Here, &mut Held) -> Result<T, page::Why> + Send + 'static,
) -> Result<T, String> {
    with_held(move |held| work(&Here(app), held)).await
}

/// [`away`], without the app. A thread for blocking work: what runs on it may wait for the async ones.
pub(crate) async fn with_held<T: Send + 'static>(
    work: impl FnOnce(&mut Held) -> Result<T, page::Why> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(move || {
        let mut held = HELD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        work(&mut held).map_err(|why| why.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// How many facts wait, for Home's line and its dot (R-122).
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_waiting(app: AppHandle) -> Result<usize, String> {
    away(app, |here, _| page::count(here)).await
}

/// What waits, all of it, and the newest `limit` of what was learned, with these words in them. With
/// `gone`, of what was learned only the facts that are gone from their pages (R-145).
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_view(
    app: AppHandle,
    query: String,
    limit: usize,
    gone: bool,
) -> Result<KnowledgeView, String> {
    let config = crate::runtime::config(&app);
    let all = away(app, move |here, _| page::view(here, &query, limit, gone)).await?;
    let learns = config.is_ok_and(|config| config.from_chat() == FromChat::On);
    let pages = all.pages.into_iter();
    Ok(KnowledgeView {
        closed: all.closed,
        waiting: all
            .waiting
            .into_iter()
            .chain(all.kept)
            .map(waiting)
            .collect(),
        disagree: all.disagree.into_iter().map(|two| two.map(side)).collect(),
        learned: all.learned.into_iter().map(learned).collect(),
        more: all.more,
        pages: pages.map(|page| known((page.name, page.id))).collect(),
        learns,
        unread: all.unread,
        no_text: all.no_text,
        gone: all.gone,
        missing: all.missing,
        not_gone: all
            .not_gone
            .into_iter()
            .map(|one| NotForgotten {
                fact: one.fact,
                page: one.page,
                again: one.again,
            })
            .collect(),
    })
}

#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_answer(
    app: AppHandle,
    seen: SeenFact,
    answer: RowAnswer,
) -> Result<ClickDid, String> {
    let say = match answer {
        RowAnswer::Keep => Say::Keep,
        RowAnswer::Is { kind } => Say::Is(kind.into()),
        RowAnswer::Of { page } => Say::Of(page),
        RowAnswer::Discard => Say::Discard,
    };
    let seen = seen.into();
    away(app, move |here, held| page::answer(here, held, &seen, &say))
        .await
        .map(did)
}

/// How many got the yes.
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_keep_all(app: AppHandle, seen: Vec<SeenFact>) -> Result<usize, String> {
    let all: Vec<Seen> = seen.into_iter().map(Seen::from).collect();
    away(app, move |here, _| page::keep_all(here, &all)).await
}

#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_act(
    app: AppHandle,
    seen: SeenFact,
    act: FactAct,
) -> Result<ClickDid, String> {
    let act = match act {
        FactAct::Undo => Do::Undo,
        FactAct::Wrong => Do::Wrong,
        FactAct::Link { said, was, to } => Do::Link { said, was, to },
        FactAct::NotPrivate => Do::NotPrivate,
        FactAct::PutBack { private } => Do::PutBack { private },
    };
    let seen = seen.into();
    away(app, move |here, held| page::act(here, held, &seen, &act))
        .await
        .map(did)
}

/// Two that do not agree: `right` is, or both are.
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_choose(
    app: AppHandle,
    right: SeenFact,
    other: SeenFact,
    both: bool,
) -> Result<ClickDid, String> {
    let (right, other) = (right.into(), other.into());
    away(app, move |here, held| {
        if both {
            page::both(here, held, &right, &other)
        } else {
            page::is_right(here, held, &right, &other)
        }
    })
    .await
    .map(did)
}

#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_take_back(app: AppHandle, undo: u32) -> Result<ClickDid, String> {
    away(app, move |here, held| page::take_back(here, held, undo))
        .await
        .map(did)
}

/// The page was left.
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_left(app: AppHandle) -> Result<(), String> {
    away(app, |_, held| {
        held.clear();
        Ok(())
    })
    .await
}

/// Show in Finder. It makes no folder (R-113).
#[tauri::command(async)]
#[specta::specta]
pub fn knowledge_reveal(app: AppHandle) -> Result<(), String> {
    let (folder, _) = places(&app)?;
    hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
        .arg(&folder)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A model that can write down facts, of a provider the user has a key for (R-83).
#[derive(Serialize, specta::Type)]
pub struct LearnModel {
    provider: String,
    provider_name: String,
    model: String,
}

/// Whether Hyper learns from Chat, and if not, what is missing first.
#[derive(Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum LearnsFromChat {
    On,
    Off,
    NoModel,
    ModelGone,
    NoLimit,
    NoChats,
}

/// Why it learns nothing though it is on (R-117).
#[derive(Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum LearningStopped {
    Month,
    Day,
    Refused,
    /// The limit is less than one read may cost, in any month.
    TooLow,
    /// The key of its provider was taken away.
    NoKey,
}

#[derive(Serialize, specta::Type)]
pub struct KnowledgeSettings {
    /// Where the folder is, in words, and whether it is there yet.
    folder: String,
    made: bool,
    /// Where a cloud service syncs it, when that is known (R-144).
    synced: Option<String>,
    models: Vec<LearnModel>,
    /// The one chosen, which may not be among them any more.
    model: Option<LearnModel>,
    month_usd: Option<f64>,
    /// `None` when it could not be read, which must not hide whether learning is on.
    spent_usd: Option<f64>,
    chat: LearnsFromChat,
    stopped: Option<LearningStopped>,
}

#[derive(Deserialize, specta::Type)]
#[serde(tag = "set", rename_all = "snake_case")]
pub enum LearningChange {
    /// With the provider and the model whose names were on the screen.
    ChatOn {
        provider: String,
        model: String,
    },
    ChatOff,
    Model {
        provider: String,
        model: String,
    },
    /// Dollars a month; `None` when the field is emptied.
    Month {
        usd: Option<f64>,
    },
}

fn settings(here: &Here) -> Result<KnowledgeSettings, String> {
    let app = &here.0;
    learn_questions::drop_old_yes(app);
    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
    let (folder, _) = places(app)?;
    let keys = crate::settings::provider_keychain();
    let has_key = |provider: &str| {
        config.provider(provider).is_some_and(|p| {
            !p.key_required || matches!(keys.get(config.key_account(provider)), Ok(Some(_)))
        })
    };
    let named = |provider: String, model: String| LearnModel {
        provider_name: config
            .provider(&provider)
            .map_or_else(|| provider.clone(), |p| p.name.clone()),
        provider,
        model,
    };
    let mut models = config.models_to_learn_with();
    let mut with_key: Vec<String> = models
        .iter()
        .map(|(provider, _)| provider.clone())
        .collect();
    with_key.dedup();
    with_key.retain(|provider| has_key(provider));
    models.retain(|(provider, _)| with_key.contains(provider));
    let chosen = &config.learning.model;
    let chosen = chosen.provider.clone().zip(chosen.model.clone());
    let chat = config.from_chat();
    let stopped = match &chosen {
        None => None,
        _ if chat != FromChat::On => None,
        Some((provider, _)) if !has_key(provider) => Some(LearningStopped::NoKey),
        _ if config
            .learns_from_questions()
            .is_some_and(|on| too_low(&on)) =>
        {
            Some(LearningStopped::TooLow)
        }
        Some((provider, model)) => learn_questions::last(provider, model)
            .and_then(|(last, at)| page::stopped(last, &at, &rfc3339(here)))
            .map(|why| match why {
                Stopped::Month => LearningStopped::Month,
                Stopped::Day => LearningStopped::Day,
                Stopped::Refused => LearningStopped::Refused,
            }),
    };
    Ok(KnowledgeSettings {
        made: folder.exists(),
        synced: crate::remember_card::home_of(app, &folder)
            .and_then(|home| hyperme_platform::synced::service_of(&folder, &home))
            .map(|service| service.place().to_owned()),
        folder: if crate::install::running_test_copy() || cfg!(feature = "rig") {
            folder.display().to_string()
        } else {
            "HyperMe, in your home folder".to_owned()
        },
        models: models.into_iter().map(|(p, m)| named(p, m)).collect(),
        model: chosen.map(|(p, m)| named(p, m)),
        month_usd: config.learning.month_usd,
        spent_usd: page::spent_usd(here)
            .inspect_err(|_| tracing::warn!("what learning cost could not be read"))
            .ok(),
        chat: match chat {
            FromChat::On => LearnsFromChat::On,
            FromChat::Off => LearnsFromChat::Off,
            FromChat::NoModel => LearnsFromChat::NoModel,
            FromChat::ModelGone => LearnsFromChat::ModelGone,
            FromChat::NoLimit => LearnsFromChat::NoLimit,
            FromChat::NoChats => LearnsFromChat::NoChats,
        },
        stopped,
    })
}

/// One change to the file, in one write (R-116).
fn change(text: &str, change: &LearningChange, now: &str) -> Result<String, ConfigError> {
    let set = match change {
        LearningChange::ChatOn { provider, model } => {
            return config::turn_on(text, now, (provider, model));
        }
        LearningChange::ChatOff => SetLearning::Questions(None),
        LearningChange::Model { provider, model } => SetLearning::Model { provider, model },
        LearningChange::Month { usd } => SetLearning::Month(*usd),
    };
    config::set_learning(text, set)
}

/// Settings, Knowledge (R-115).
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_settings(app: AppHandle) -> Result<KnowledgeSettings, String> {
    away(app, |here, _| settings(here).map_err(page::Why::Other)).await
}

/// One change.
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_settings_set(app: AppHandle, set: LearningChange) -> Result<(), String> {
    let now = rfc3339(&Here(app.clone()));
    save(app.clone(), set, now).await?;
    changed(&app);
    Ok(())
}

/// Writes the change, and waits for nothing that is at the folder or at the page: turned off is off at
/// once, however slow the folder.
async fn save<R: Runtime>(
    app: AppHandle<R>,
    set: LearningChange,
    now: String,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        app.state::<ConfigFile>()
            .rewrite(|text| change(text, &set, &now))
            .map_err(|e| e.to_string())?;
        learn_questions::changed();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Home's window is gone, and the page with it, on whatever thread that is said.
pub fn closed(app: &AppHandle) {
    tauri::async_runtime::spawn(knowledge_left(app.clone()));
}

/// Something was learned, taken back or deleted: an open page and Home's line read it again.
pub fn changed(app: &AppHandle) {
    crate::home::refresh(app, "knowledge");
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::remember_card::TURN;

    /// R-116: the user's "off" is in the file at once, though the folder is stuck and the page waits for
    /// it. That nothing is sent from then on is `kb_questions::off_with_the_folder_stuck`.
    #[test]
    fn off_waits_for_nothing() {
        let dir = std::env::temp_dir().join(format!("hyperme-learn-off-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let model = "provider = \"anthropic\"\nmodel = \"claude-sonnet-5-5\"";
        let since = "since = \"2026-03-03T10:00:00Z\"";
        let text = format!(
            "{}\n[learning]\nmonth_usd = 5\n[learning.model]\n{model}\n[learning.questions]\n{since}\n",
            config::DEFAULT_CONFIG
        );
        std::fs::write(&path, text).unwrap();
        let app = tauri::test::mock_builder()
            .manage(ConfigFile::new(&path))
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        // What `Here::on` asks before each request.
        let learns = || {
            let config = app.state::<ConfigFile>().load().unwrap();
            config.learns_from_questions().is_some()
        };
        assert!(learns());
        let _page = HELD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let _folder = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let off = save(app.handle().clone(), LearningChange::ChatOff, String::new());
        let saved = tauri::async_runtime::block_on(async {
            tokio::time::timeout(Duration::from_secs(5), off).await
        });
        saved.expect("it waited for the folder").unwrap();
        assert!(!learns());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
