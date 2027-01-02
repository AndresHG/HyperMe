//! "Hyper, remember …" in the app (spec 12, R-24 to R-26, R-81): where the folder is, and the card.
//! What is asked, saved and said is `hyperme_platform::remembering`'s; here it gets a card, a time and
//! a place.
//!
//! The steps ride in the voice commands' card slot (`voice_commands::Step::Remember`), so the card,
//! its keys, its serial and its one row in the command log are those of every other command. No word
//! of a fact reaches a trace. The command log keeps what it keeps of any command, under History's own
//! setting: Forget (R-18) must clear it there too.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use hyperme_core::commands::task_actions::{Undo, task_title};
use hyperme_core::config::Config;
use hyperme_core::knowledge::remember::{NAME, Told, keywords};
use hyperme_core::knowledge::telling::To;
use hyperme_core::knowledge::to_do;
use hyperme_platform::knowledge_store::KnowledgeStore;
use hyperme_platform::remembering::{self, Answer, Asked, Moment, Pick, Shown, Why};
use tauri::{AppHandle, Manager};

use crate::pill::{CommandStep, CommandView};
use crate::voice_commands::{self, End, Ends, Said};

/// The config with the words that lead to "remember", for the commands only: it is never written.
pub fn with_keywords(config: Arc<Config>) -> Arc<Config> {
    let mut config = Config::clone(&config);
    config.commands.keywords.push(keywords());
    Arc::new(config)
}

/// Where the card is.
pub enum Step {
    /// Sure: the runtime saves it, or asks, once the dictation has ended.
    Tell(Box<Told>),
    /// A best guess or a retry, waiting for ↵.
    Check(Box<Told>),
    /// Whose it is, or what a new page is: 1, 2, 3 … With `first`, the to-do it was saved as, which
    /// stays until this is saved.
    Ask {
        told: Box<Told>,
        asked: Asked,
        first: Option<First>,
    },
    /// Saved: ⌘Z takes it back for 10 seconds, and a number ends the fact it replaces.
    Saved { shown: Shown, confirmed: bool },
}

/// What a card saved, while its other key makes it the other (R-136).
#[derive(Clone)]
pub struct First {
    pub undo: Undo,
    pub confirmed: bool,
}

impl First {
    fn end(&self) -> End {
        if self.confirmed {
            End::Confirmed
        } else {
            End::Done
        }
    }
}

impl Step {
    /// Nothing is saved yet, so the words may still be pasted.
    pub fn asks(&self) -> bool {
        matches!(self, Step::Check(_) | Step::Ask { first: None, .. })
    }

    /// Something is saved, and letting go of the card leaves it so.
    pub fn is_done(&self) -> bool {
        matches!(self, Step::Saved { .. } | Step::Ask { first: Some(_), .. })
    }
}

/// Whether it is something to do, whatever a model would say: offline too it is saved as a to-do.
pub fn is_sure_to_do(said: &str, today: time::Date) -> bool {
    to_do::is_to_do(said, today, None)
}

/// Whether "remember" was said: a to-do of it comes back that day as
/// "remind me" does (R-135), and its card offers the other (R-136).
pub fn is_remember(said: &str) -> bool {
    to_do::asks_to_remember(said)
}

const AS_FACT: &str = "Remember it instead";
const AS_TO_DO: &str = "Make it a to-do";

/// The card of a to-do that "remember" made. When it comes back has a line of its own: the title is
/// all that was said, and a line too long is cut at its end.
pub fn to_do_card(card: CommandView) -> CommandView {
    let mut lines = Vec::new();
    for line in &card.lines {
        let (title, when) = line.split_once(" · ").unwrap_or((line, ""));
        lines.push(title.to_owned());
        if !when.is_empty() {
            lines.push(task_title(when));
        }
    }
    CommandView {
        title: "To-do".to_owned(),
        lines,
        options: vec![AS_FACT.to_owned()],
        ..card
    }
}

type Next = (voice_commands::Step, CommandView);

/// How the command ends when its card is let go of, with what Undo on the Commands page needs.
pub fn end_when_let_go(step: &Step) -> (End, Option<Undo>) {
    match step {
        Step::Saved { shown, confirmed } => {
            let first = first_of(shown, *confirmed);
            (first.end(), Some(first.undo))
        }
        Step::Ask {
            first: Some(first), ..
        } => (first.end(), Some(first.undo.clone())),
        _ => (End::Dropped, None),
    }
}

fn first_of(shown: &Shown, confirmed: bool) -> First {
    First {
        undo: Undo::Remembered(shown.changes.clone()),
        confirmed,
    }
}

/// The model's call read into a fact; `today` is the day the task list is on. `None` when there is
/// nothing to remember in it.
pub fn understood(
    arguments: &serde_json::Value,
    said: Said,
    today: time::Date,
    sure: bool,
) -> Option<(voice_commands::Step, Option<CommandView>)> {
    let now = time::PrimitiveDateTime::new(today, time::Time::MIDNIGHT);
    let told = Box::new(Told::read(arguments, &said.text, now)?);
    if !sure {
        let (step, card) = check(told, said);
        return Some((step, Some(card)));
    }
    let step = Step::Tell(told);
    Some((voice_commands::Step::Remember { step, said }, None))
}

/// The card that waits for ↵.
pub fn check(told: Box<Told>, said: Said) -> Next {
    let about = told
        .about
        .as_ref()
        .map(|name| format!("About: {}", name.said));
    let lines = std::iter::once(told.fact.words.clone()).chain(about);
    let view = CommandView {
        step: CommandStep::Confirm,
        main: Some("Save".to_owned()),
        second: paste(&said),
        ..voice_commands::done_card("Remember this?", lines.collect())
    };
    let step = Step::Check(told);
    (voice_commands::Step::Remember { step, said }, view)
}

fn ask(told: Box<Told>, asked: Asked, said: Said, first: Option<First>) -> Next {
    let view = CommandView {
        step: CommandStep::Choose,
        options: asked.labels(),
        main: None,
        second: paste(&said).filter(|_| first.is_none()),
        ..voice_commands::done_card(&asked.title, vec![told.fact.words.clone()])
    };
    let step = Step::Ask { told, asked, first };
    (voice_commands::Step::Remember { step, said }, view)
}

fn saved(shown: Shown, mut said: Said, confirmed: bool) -> Next {
    let lines = shown.lines();
    said.field = Some(shown.words.clone());
    // Once, however often the card is drawn, and without the older fact it replaced.
    let step = format!("Remembered on: {}", shown.page.0);
    if !said.steps.contains(&step) {
        said.steps.push(step);
    }
    let view = CommandView {
        // The other one is always 1, and what it may replace follows.
        options: std::iter::once(AS_TO_DO.to_owned())
            .chain(shown.options())
            .collect(),
        ..voice_commands::done_card("Remembered", lines)
    };
    let step = Step::Saved { shown, confirmed };
    (voice_commands::Step::Remember { step, said }, view)
}

fn paste(said: &Said) -> Option<String> {
    voice_commands::words_unkept(said).then(|| "Paste as text".to_owned())
}

fn not_saved(app: &impl Ends, said: &Said, why: &str) -> Next {
    let (step, view) = voice_commands::failed(app, said, "Not saved", why);
    let lines = why.lines().map(str::to_owned).collect();
    (step, CommandView { lines, ..view })
}

/// Saves a sure one, or asks whose it is.
pub async fn start(app: &AppHandle, step: Step, said: Said) -> Option<Next> {
    match step {
        Step::Tell(told) => Some(tell(app, told, said, false).await),
        step => {
            voice_commands::dropped(app, voice_commands::Step::Remember { step, said });
            None
        }
    }
}

/// ↵ on a best guess, ⌘Z on a saved fact.
pub async fn main(app: &AppHandle, step: Step, said: Said) -> Option<Next> {
    match step {
        Step::Check(told) => {
            if voice_commands::switched_off(app, &said.tool) {
                let why = "This tool is off in Settings → AI models → Voice commands";
                return Some(not_saved(app, &said, why));
            }
            Some(tell(app, told, said, true).await)
        }
        Step::Saved { shown, confirmed } => {
            let Err(why) = undo(app, shown.changes.clone()).await else {
                return Some(voice_commands::undone(said));
            };
            // It stays saved, and the Commands page can still offer Undo.
            let (end, kept) = end_when_let_go(&Step::Saved { shown, confirmed });
            voice_commands::finished(app, &said);
            voice_commands::ended(app, end, &said, kept);
            Some(voice_commands::notice_for(None, "Not undone", &why))
        }
        step => {
            voice_commands::dropped(app, voice_commands::Step::Remember { step, said });
            None
        }
    }
}

/// A number on the card. One that is not on it changes nothing: the same card again.
pub async fn pick(app: &AppHandle, step: Step, said: Said, n: u8) -> Option<Next> {
    let n = usize::from(n).checked_sub(1);
    match step {
        Step::Ask { told, asked, first } => {
            let picked = n.and_then(|n| asked.options.get(n));
            let picked = picked.map(|(_, pick)| pick.clone());
            match picked {
                None => Some(ask(told, asked, said, first)),
                Some(Pick::New(name)) => {
                    let what = {
                        let told = told.clone();
                        on_folder(app, move |_, now| Ok(Asked::what_is(&name, &told, now))).await
                    };
                    Some(match what {
                        Ok(asked) => ask(told, asked, said, first),
                        Err(why) => not_saved_as_fact(app, &said, first, &why),
                    })
                }
                Some(Pick::Page(to)) => Some(save(app, told, to, said, first).await),
            }
        }
        Step::Saved { shown, confirmed } => {
            if n == Some(0) {
                return Some(make_to_do(app, shown, said, confirmed).await);
            }
            let old = n.and_then(|n| n.checked_sub(1));
            let Some(old) = old.filter(|n| *n < shown.may_replace.len()) else {
                return Some(saved(shown, said, confirmed));
            };
            let new = {
                let shown = shown.clone();
                on_folder(app, move |store, now| {
                    remembering::replace(store, shown, old, now)
                })
                .await
            };
            Some(match new {
                Ok(new) => saved(new, said, confirmed),
                // The new fact is saved all the same, with its Undo.
                Err(why) => {
                    let (step, view) = saved(shown, said, confirmed);
                    let note = Some(format!("Not replaced: {why}"));
                    (step, CommandView { note, ..view })
                }
            })
        }
        step => {
            voice_commands::dropped(app, voice_commands::Step::Remember { step, said });
            None
        }
    }
}

async fn tell(app: &AppHandle, told: Box<Told>, said: Said, confirmed: bool) -> Next {
    let answer = {
        let (told, heard) = (told.clone(), said.text.clone());
        on_folder(app, move |store, now| {
            remembering::tell(store, &told, &heard, now)
        })
        .await
    };
    match answer {
        Ok(Answer::Saved(shown)) => saved(shown, said, confirmed),
        Ok(Answer::Ask(asked)) => ask(told, asked, said, None),
        Err(why) => not_saved(app, &said, &why),
    }
}

async fn save(app: &AppHandle, told: Box<Told>, to: To, said: Said, first: Option<First>) -> Next {
    let heard = said.text.clone();
    let shown = on_folder(app, move |store, now| {
        remembering::save(store, &told, &heard, &to, now)
    })
    .await;
    match (shown, first) {
        (Ok(shown), None) => saved(shown, said, true),
        (Ok(shown), Some(first)) => now_a_fact(app, shown, said, first).await,
        (Err(why), first) => not_saved_as_fact(app, &said, first, &why),
    }
}

/// The fact is not saved: the to-do it was stays, if it was one.
fn not_saved_as_fact(app: &AppHandle, said: &Said, first: Option<First>, why: &str) -> Next {
    match first {
        Some(first) => stays(app, said, first, why),
        None => not_saved(app, said, why),
    }
}

/// The key that makes one the other did not: the first stays, and the Commands page can still undo
/// it.
fn stays(app: &impl Ends, said: &Said, first: First, why: &str) -> Next {
    app.finish(said);
    app.end(first.end(), said, Some(first.undo));
    voice_commands::notice_for(None, "Not changed", why)
}

/// What was taken back, with what may be left of it; an error when it is still all there.
type Gone = Result<Option<String>, String>;

/// Takes the first back now that the other is saved. When it cannot, the other goes, so that one of
/// the two is left and never both.
async fn swap(first: impl Future<Output = Gone>, other: impl Future<Output = Gone>) -> Gone {
    let why = match first.await {
        Ok(left) => return Ok(left),
        Err(why) => why,
    };
    match other.await {
        Ok(None) => Err(why),
        Ok(Some(left)) => Err(format!("{why}\n{left}")),
        Err(both) => Err(format!("{why}\nIt is saved as both: {both}")),
    }
}

/// "Remember it instead" on a to-do's card: the user's own words, with no model (R-136).
pub async fn make_fact(app: &AppHandle, said: Said, first: First) -> Next {
    let heard = said.text.clone();
    let answer = on_folder(app, move |store, now| {
        let told = Told::in_own_words(&heard, now.today)
            .ok_or_else(|| Why::Other("Nothing to remember in it".to_owned()))?;
        remembering::tell_own_words(store, told, &heard, now)
    })
    .await;
    match answer {
        Ok((_, Answer::Saved(shown))) => now_a_fact(app, shown, said, first).await,
        Ok((told, Answer::Ask(asked))) => ask(Box::new(told), asked, said, Some(first)),
        Err(why) => stays(app, &said, first, &why),
    }
}

async fn now_a_fact(app: &AppHandle, shown: Shown, said: Said, first: First) -> Next {
    let to_do = voice_commands::take_back(app, first.undo.clone());
    if let Err(why) = swap(to_do, give_up(app, shown.changes.clone())).await {
        return stays(app, &said, first, &why);
    }
    saved(shown, said.now_by(NAME), first.confirmed)
}

/// "Make it a to-do" on a fact's card: the user's own words and the day they said (R-136).
async fn make_to_do(app: &AppHandle, shown: Shown, said: Said, confirmed: bool) -> Next {
    let first = first_of(&shown, confirmed);
    let made = match voice_commands::add_own_words(app, &said).await {
        Ok(made) => made,
        Err(why) => return stays(app, &said, first, &why),
    };
    let to_do = voice_commands::take_back(app, made.undo.clone());
    let left = match swap(give_up(app, shown.changes), to_do).await {
        Ok(left) => left,
        Err(why) => return stays(app, &said, first, &why),
    };
    let (step, card) = made.card(said.now_by("add_tasks"), confirmed);
    let note = left.or(card.note);
    (step, CommandView { note, ..card })
}

async fn give_up(app: &AppHandle, changes: Vec<String>) -> Gone {
    on_folder(app, move |store, now| {
        remembering::give_up(store, &changes, now)
    })
    .await
}

/// Takes a told fact back, from its card or from the Commands page (R-14): one and the same undo.
pub async fn undo(app: &AppHandle, changes: Vec<String>) -> Result<(), String> {
    let left = on_folder(app, move |store, now| {
        remembering::undo(store, &changes, now)
    })
    .await?;
    if left.is_empty() {
        return Ok(());
    }
    Err(remembering::may_still_be_on(&left))
}

/// The user's folder, and the file with the name this Mac writes under. `~/HyperMe` is the owner's
/// own (R-1), so a test copy keeps one beside its other data.
pub fn places(app: &AppHandle) -> Result<(PathBuf, PathBuf), String> {
    let data = crate::runtime::data_dir(app);
    let root = if cfg!(feature = "rig") || crate::install::running_test_copy() {
        data.join("Knowledge")
    } else {
        let home = app.path().home_dir().map_err(|e| e.to_string())?;
        home.join("HyperMe")
    };
    Ok((root, data.join("knowledge-writer")))
}

/// The home folder in which the services' places are looked for. The rig's is the one its folder is in, so
/// that no test makes a folder in the home of who runs it.
pub fn home_of(app: &AppHandle, folder: &Path) -> Option<PathBuf> {
    if cfg!(feature = "rig") {
        folder.parent().map(Path::to_path_buf)
    } else {
        app.path().home_dir().ok()
    }
}

/// Held by whatever is at the folder: a card's step, or learning before and after its request.
pub static TURN: Mutex<()> = Mutex::new(());

/// Runs `work` when nothing else is at the folder.
fn in_turn<T>(work: impl FnOnce() -> T) -> T {
    let _one = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    work()
}

fn at_folder<T>(
    root: &Path,
    writer: &Path,
    today: &str,
    work: impl FnOnce(&mut KnowledgeStore, Moment<'_>) -> Result<T, Why>,
) -> Result<T, String> {
    let at = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|e| e.to_string())?;
    let now = Moment { at: &at, today };
    remembering::open(root, writer, now)
        .and_then(|mut store| work(&mut store, now))
        .map_err(|why| why.to_string())
}

/// Runs `work` on the folder, off the async threads and one at a time.
async fn on_folder<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(&mut KnowledgeStore, Moment<'_>) -> Result<T, Why> + Send + 'static,
) -> Result<T, String> {
    let at = app.clone();
    let done = tokio::task::spawn_blocking(move || {
        let app = at;
        in_turn(|| {
            let (root, writer) = places(&app)?;
            let config = crate::runtime::config(&app).map_err(|e| e.to_string())?;
            let (_, today) = voice_commands::now(&crate::tasks::command_rules(&app, &config));
            at_folder(&root, &writer, &today.to_string(), work)
        })
    })
    .await
    .map_err(|e| e.to_string())?;
    if done.is_ok() {
        crate::knowledge_page::changed(app);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pill::{Card, CardAnswer};
    use hyperme_core::knowledge::fact::Fact;
    use hyperme_platform::card_keys::CardKey;

    fn said() -> Said {
        crate::voice_commands::tests::said(None)
    }

    fn shown() -> Shown {
        let old = Fact::read("- likes email #preference (2026-01-05) · told ^old0000001").unwrap();
        Shown {
            words: "prefers a call".to_owned(),
            page: ("Alex Example".to_owned(), "alex".to_owned()),
            may_replace: vec![old],
            changes: vec!["c1".to_owned()],
            ..Shown::default()
        }
    }

    /// AC-12, AC-103, R-13 and R-136: the saved card has the words, the page, Undo on ⌘Z, 1 to make
    /// it a to-do and one more key for the fact it replaces; what is let go of keeps its undo for the
    /// Commands page.
    #[test]
    fn a_saved_fact_has_undo_and_what_it_replaces() {
        let (step, view) = saved(shown(), said(), false);
        assert_eq!(view.lines, ["prefers a call", "On: Alex Example"]);
        assert_eq!(view.options, ["Make it a to-do", "Replaces: likes email"]);
        assert_eq!(view.main.as_deref(), Some("Undo"));
        let card = Card::Command(view);
        assert_eq!(
            card.keys(0),
            [
                CardKey::CmdZ,
                CardKey::Digit(1),
                CardKey::Digit(2),
                CardKey::Escape
            ]
        );
        assert_eq!(card.answer(CardKey::Digit(1), 0), Some(CardAnswer::Pick(1)));
        let voice_commands::Step::Remember { step, .. } = step else {
            panic!();
        };
        let undo = Some(Undo::Remembered(vec!["c1".to_owned()]));
        assert_eq!(end_when_let_go(&step), (End::Done, undo));
    }

    /// R-136: a to-do that "remember" made says so and offers the other on 1; while the card asks
    /// whose the fact is, the to-do is still there, so letting go keeps it, with its undo.
    #[test]
    fn a_to_do_offers_the_other_and_stays_until_it_is_saved() {
        let view = to_do_card(voice_commands::done_card(
            "Added",
            vec![
                "Call Ana · reminder Fri 1 Jan, 09:00".to_owned(),
                "Buy bread".to_owned(),
            ],
        ));
        assert_eq!(view.title, "To-do");
        assert_eq!(
            view.lines,
            ["Call Ana", "Reminder Fri 1 Jan, 09:00", "Buy bread"]
        );
        assert_eq!(view.options, ["Remember it instead"]);
        let card = Card::Command(view);
        assert_eq!(card.answer(CardKey::Digit(1), 0), Some(CardAnswer::Pick(1)));
        assert_eq!(card.keys(0)[0], CardKey::CmdZ);

        let undo = Undo::Remembered(vec!["the to-do".to_owned()]);
        for first in [None, Some(undo)] {
            let told = Told::in_own_words("remember to call Ana", "2026-12-24").unwrap();
            let asked = Asked {
                title: "Whose is this?".to_owned(),
                options: vec![],
            };
            let was = first.clone().map(|undo| First {
                undo,
                confirmed: false,
            });
            let (step, view) = ask(Box::new(told), asked, said(), was);
            assert_eq!(view.second.is_some(), first.is_none(), "Paste as text");
            assert_eq!(voice_commands::discards_words(&step), first.is_some());
            let voice_commands::Step::Remember { step, .. } = step else {
                panic!();
            };
            assert_eq!(step.asks(), first.is_none());
            let end = if first.is_some() {
                End::Done
            } else {
                End::Dropped
            };
            assert_eq!(end_when_let_go(&step), (end, first));
        }
    }

    /// AC-103: one of the two is left and never both; when the first cannot go, it is the first.
    #[test]
    fn one_of_the_two_is_left() {
        type Given = Result<Option<&'static str>, &'static str>;
        let owned = |gone: Given| {
            gone.map(|left| left.map(str::to_owned))
                .map_err(str::to_owned)
        };
        let run = |first: Given, other: Given| {
            let went = std::cell::Cell::new(false);
            let first = std::future::ready(owned(first));
            let other = async {
                went.set(true);
                owned(other)
            };
            let done = tauri::async_runtime::block_on(swap(first, other));
            (done, went.get())
        };
        assert_eq!(run(Ok(None), Ok(None)), (Ok(None), false));
        // Taken back, though a page could not be read: the other must stay.
        let left = Ok(Some("The fact may still be on: Notes"));
        assert_eq!(run(left, Ok(None)), (owned(left), false));
        assert_eq!(run(Err("edited"), Ok(None)), (Err("edited".into()), true));
        let both = "edited\nIt is saved as both: gone";
        assert_eq!(run(Err("edited"), Err("gone")), (Err(both.into()), true));
    }

    /// AC-12: with the model unsure nothing is saved before ↵, and let go of, it ends dropped.
    #[test]
    fn a_best_guess_waits() {
        let call = serde_json::json!({"sentence": "likes tea", "about": {"said": "Alex"}});
        let today = time::macros::date!(2026 - 12 - 24);
        let (step, view) = understood(&call, said(), today, false).unwrap();
        let view = view.unwrap();
        assert_eq!(view.step, CommandStep::Confirm);
        assert_eq!(view.lines, ["likes tea", "About: Alex"]);
        assert!(!step.runs_first());
        let voice_commands::Step::Remember { step, .. } = step else {
            panic!();
        };
        assert_eq!(end_when_let_go(&step), (End::Dropped, None));
        let (step, view) = understood(&call, said(), today, true).unwrap();
        assert!(step.runs_first() && view.is_none());
    }

    /// AC-110: a "remember" said while the look for deleted lines is at the folder waits for it, and is then
    /// done: the deleted line is gone from the other page too, and the new fact is on its page.
    #[test]
    fn a_remember_waits_for_the_look() {
        use hyperme_platform::learning::{Home, Place as _};
        let dir = std::env::temp_dir().join(format!("hyperme-two-turns-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (root, writer) = (dir.join("HyperMe"), dir.join("writer"));
        let today = "2026-12-24";
        let page = |id: &str, kind: &str, name: &str| {
            format!("---\nid: {id}\ntype: {kind}\n---\n# {name}\n\n## Now\n\n")
        };
        let (alex, acme) = (
            root.join("people/Alex Example.md"),
            root.join("organisations/Acme.md"),
        );
        at_folder(&root, &writer, today, |_, _| Ok(())).unwrap();
        std::fs::write(&alex, page("alex", "person", "Alex Example")).unwrap();
        std::fs::write(&acme, page("acme", "organisation", "Acme")).unwrap();
        let remember = |heard: &str, sentence: &str| {
            let about = serde_json::json!({ "said": "Alex", "whole": "Alex", "other": "" });
            let call = serde_json::json!({ "sentence": sentence, "about": about, "names": [{ "said": "Acme", "whole": "Acme", "other": "" }], "sensitive": false });
            let day = time::macros::datetime!(2026 - 12 - 24 0:00);
            let told = Told::read(&call, heard, day).unwrap();
            at_folder(&root, &writer, today, |store, now| {
                remembering::tell(store, &told, heard, now)
            })
        };
        let first = remember("remember that Alex calls Acme", "calls Acme").unwrap();
        assert!(matches!(first, Answer::Saved(_)));
        let on = |path: &Path| std::fs::read_to_string(path).unwrap();
        assert!(on(&alex).contains("calls ") && on(&acme).contains("calls "));
        // The user deletes its line by hand.
        std::fs::write(&alex, page("alex", "person", "Alex Example")).unwrap();

        let (is_in, entered) = std::sync::mpsc::channel();
        let home = Home {
            turn: &TURN,
            folder: root.clone(),
            mac: on(&writer).trim().to_owned(),
            waiting: dir.join("knowledge.sqlite3"),
        };
        std::thread::scope(|threads| {
            let said = home.turn(|_, folder| {
                let said = threads.spawn(|| {
                    in_turn(|| {
                        is_in.send(()).unwrap();
                        remember("remember that Alex likes tea", "likes tea")
                    })
                });
                // It would be in at once if it did not wait.
                let soon = std::time::Duration::from_millis(300);
                assert!(entered.recv_timeout(soon).is_err(), "it did not wait");
                hyperme_platform::deleted::look(folder, "2026-12-24T10:00:00Z").unwrap();
                assert!(entered.try_recv().is_err(), "it did not wait");
                Ok(said)
            });
            let said = said.unwrap().join().unwrap().unwrap();
            assert!(matches!(said, Answer::Saved(_)));
        });
        assert!(!on(&acme).contains("calls "), "the look did its part");
        assert!(on(&alex).contains("likes tea") && !on(&alex).contains("calls "));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
