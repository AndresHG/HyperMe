//! "Hyper, remember …" in the app (spec 12, R-24 to R-26, R-81): its switch, where the folder is,
//! and the card. What is asked, saved and said is `hyperme_platform::remembering`'s; here it gets a
//! card, a time and a place.
//!
//! The steps ride in the voice commands' card slot (`voice_commands::Step::Remember`), so the card,
//! its keys, its serial and its one row in the command log are those of every other command. No word
//! of a fact reaches a trace. The command log keeps what it keeps of any command, under History's own
//! setting: Forget (R-18) must clear it there too.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use hyperme_core::commands::task_actions::Undo;
use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::config::Config;
use hyperme_core::knowledge::remember::{Told, keywords};
use hyperme_core::knowledge::telling::To;
use hyperme_platform::knowledge_store::KnowledgeStore;
use hyperme_platform::remembering::{self, Answer, Asked, Moment, Pick, Shown, Why};
use tauri::{AppHandle, Manager};

use crate::pill::{CommandStep, CommandView};
use crate::voice_commands::{self, End, Ends, Said};

/// Turns the knowledge base on while it is being built: only when it is exactly `1`. With it off no
/// folder is made, the model is not offered the tool and no word reads otherwise.
const SWITCH: &str = "HYPERME_KNOWLEDGE";

pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var(SWITCH).is_ok_and(|value| value == "1"))
}

/// The config with the words that lead to "remember", for the commands only: it is never written.
pub fn with_keywords(config: Arc<Config>) -> Arc<Config> {
    if !on() {
        return config;
    }
    let mut config = Config::clone(&config);
    config.commands.keywords.push(keywords());
    Arc::new(config)
}

pub fn with_tool(tools: ToolRegistry) -> ToolRegistry {
    if on() { tools.with_remember() } else { tools }
}

/// Where the card is.
pub enum Step {
    /// Sure: the runtime saves it, or asks, once the dictation has ended.
    Tell(Box<Told>),
    /// A best guess or a retry, waiting for ↵.
    Check(Box<Told>),
    /// Whose it is, or what a new page is: 1, 2, 3 …
    Ask { told: Box<Told>, asked: Asked },
    /// Saved: ⌘Z takes it back for 10 seconds, and a number ends the fact it replaces.
    Saved { shown: Shown, confirmed: bool },
}

impl Step {
    /// Nothing is saved yet, so the words may still be pasted.
    pub fn asks(&self) -> bool {
        matches!(self, Step::Check(_) | Step::Ask { .. })
    }
}

type Next = (voice_commands::Step, CommandView);

/// How the command ends when its card is let go of, with what Undo on the Commands page needs.
pub fn end_when_let_go(step: &Step) -> (End, Option<Undo>) {
    match step {
        Step::Saved { shown, confirmed } => (
            if *confirmed {
                End::Confirmed
            } else {
                End::Done
            },
            Some(Undo::Remembered(shown.changes.clone())),
        ),
        _ => (End::Dropped, None),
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

fn ask(told: Box<Told>, asked: Asked, said: Said) -> Next {
    let view = CommandView {
        step: CommandStep::Choose,
        options: asked.labels(),
        main: None,
        second: paste(&said),
        ..voice_commands::done_card(&asked.title, vec![told.fact.words.clone()])
    };
    let step = Step::Ask { told, asked };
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
        options: shown.options(),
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
        Step::Ask { told, asked } => {
            let picked = n.and_then(|n| asked.options.get(n));
            let picked = picked.map(|(_, pick)| pick.clone());
            match picked {
                None => Some(ask(told, asked, said)),
                Some(Pick::New(name)) => {
                    let what = {
                        let told = told.clone();
                        on_folder(app, move |_, now| Ok(Asked::what_is(&name, &told, now))).await
                    };
                    Some(match what {
                        Ok(asked) => ask(told, asked, said),
                        Err(why) => not_saved(app, &said, &why),
                    })
                }
                Some(Pick::Page(to)) => Some(save(app, told, to, said).await),
            }
        }
        Step::Saved { shown, confirmed } => {
            let Some(old) = n.filter(|n| *n < shown.may_replace.len()) else {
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
        Ok(Answer::Ask(asked)) => ask(told, asked, said),
        Err(why) => not_saved(app, &said, &why),
    }
}

async fn save(app: &AppHandle, told: Box<Told>, to: To, said: Said) -> Next {
    let heard = said.text.clone();
    let shown = on_folder(app, move |store, now| {
        remembering::save(store, &told, &heard, &to, now)
    })
    .await;
    match shown {
        Ok(shown) => saved(shown, said, true),
        Err(why) => not_saved(app, &said, &why),
    }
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
    Err(format!("It may still be on: {}", left.join(", ")))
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

/// Held by whatever is at the folder: a card's step, or learning before and after its request.
pub static TURN: Mutex<()> = Mutex::new(());

/// Runs `work` on the folder, off the async threads and one at a time.
async fn on_folder<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(&mut KnowledgeStore, Moment<'_>) -> Result<T, Why> + Send + 'static,
) -> Result<T, String> {
    let at = app.clone();
    let done = tokio::task::spawn_blocking(move || {
        let app = at;
        let _one = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let (root, writer) = places(&app)?;
        let config = crate::runtime::config(&app).map_err(|e| e.to_string())?;
        let (_, today) = voice_commands::now(&crate::tasks::command_rules(&app, &config));
        let at = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|e| e.to_string())?;
        let today = today.to_string();
        let now = Moment {
            at: &at,
            today: &today,
        };
        remembering::open(&root, &writer, now)
            .and_then(|mut store| work(&mut store, now))
            .map_err(|why| why.to_string())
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

    /// AC-12 and R-13: the saved card has the words, the page, Undo on ⌘Z, and one key for the fact
    /// it replaces; what is let go of keeps its undo for the Commands page.
    #[test]
    fn a_saved_fact_has_undo_and_what_it_replaces() {
        let (step, view) = saved(shown(), said(), false);
        assert_eq!(view.lines, ["prefers a call", "On: Alex Example"]);
        assert_eq!(view.options, ["Replaces: likes email"]);
        assert_eq!(view.main.as_deref(), Some("Undo"));
        let card = Card::Command(view);
        assert_eq!(
            card.keys(0),
            [CardKey::CmdZ, CardKey::Digit(1), CardKey::Escape]
        );
        assert_eq!(card.answer(CardKey::Digit(1), 0), Some(CardAnswer::Pick(1)));
        let voice_commands::Step::Remember { step, .. } = step else {
            panic!();
        };
        let undo = Some(Undo::Remembered(vec!["c1".to_owned()]));
        assert_eq!(end_when_let_go(&step), (End::Done, undo));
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
}
