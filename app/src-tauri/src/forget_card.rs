//! Forget's commands (spec 12, `forget.md`, section 7): the ways to the places that may have the words,
//! and what else goes in the running app. What the card says and what is true after the yes are
//! `hyperme_platform::forgetting::card`'s. Its words are held under a number until the card is closed;
//! none reaches a log, so no type here prints them.

use hyperme_core::config::Config;
use hyperme_platform::forgetting::card::{self, App, Card, Choice, End, No, Part};
use hyperme_platform::forgetting::everywhere::{Item, Open, Places};
use hyperme_platform::history::SqliteHistory;
use serde::Serialize;
use tauri::AppHandle;

use crate::door::{DOOR, LONGEST};
use crate::knowledge_page::away;
use crate::learn_questions::Here;
use crate::runtime;

#[derive(Serialize, specta::Type)]
pub struct ForgetPart {
    what: String,
    /// `2026-12-18`.
    day: Option<String>,
    words: Vec<String>,
}

#[derive(Serialize, specta::Type)]
pub struct ForgetChoice {
    part: ForgetPart,
    /// Where it is, when `part` does not say it.
    place: Option<&'static str>,
    /// All it says, when that is more than the extract in `part`.
    all: Option<String>,
}

#[derive(Serialize, specta::Type)]
pub struct ForgetCard {
    /// What the yes is for.
    number: u32,
    /// Something changed since the card before.
    again: bool,
    words: String,
    page: String,
    goes: Vec<ForgetPart>,
    choices: Vec<ForgetChoice>,
    stays: Vec<ForgetPart>,
    notes: Vec<String>,
    out_of_reach: Vec<String>,
}

/// What the sheet shows.
#[derive(Serialize, specta::Type)]
#[serde(tag = "says", rename_all = "snake_case")]
pub enum ForgetSays {
    Card {
        card: ForgetCard,
    },
    /// It cannot be done, or not now. With `by_hand` the user has to mend a page.
    No {
        why: String,
        by_hand: bool,
    },
    Forgotten,
    Still {
        parts: Vec<ForgetPart>,
        /// Those that may have the words: nobody could look.
        may: Vec<ForgetPart>,
        /// Some of its words were not looked for elsewhere.
        short: bool,
    },
    NotAll {
        pages: Vec<ForgetPart>,
        /// It can be forgotten again.
        again: bool,
        still: Vec<ForgetPart>,
        /// As above.
        may: Vec<ForgetPart>,
    },
    Halfway {
        why: String,
        gone: Vec<ForgetPart>,
        left: Vec<ForgetPart>,
        /// Whether the fact is still in Learned, when that is known.
        learned: Option<bool>,
    },
}

fn part(part: Part) -> ForgetPart {
    let Part { what, day, words } = part;
    ForgetPart { what, day, words }
}

fn parts(all: Vec<Part>) -> Vec<ForgetPart> {
    all.into_iter().map(part).collect()
}

fn says(card: Card) -> ForgetSays {
    let choice = |choice: Choice| ForgetChoice {
        part: part(choice.part),
        place: choice.place,
        all: choice.all,
    };
    ForgetSays::Card {
        card: ForgetCard {
            number: card.number,
            again: card.again,
            words: card.words,
            page: card.page,
            goes: parts(card.goes),
            choices: card.choices.into_iter().map(choice).collect(),
            stays: parts(card.stays),
            notes: card.notes,
            out_of_reach: card.out_of_reach,
        },
    }
}

fn no(no: No) -> ForgetSays {
    ForgetSays::No {
        why: no.why,
        by_hand: no.by_hand,
    }
}

impl Open for Here {
    fn places<T>(&self, work: impl FnOnce(&mut Places<'_>) -> T) -> Result<T, String> {
        #[cfg(feature = "rig")]
        crate::rig::hold_forget();
        let tasks = crate::tasks::shared_store(&self.0)
            .ok_or_else(|| "The app's data file could not open; restart HyperMe".to_owned())?;
        crate::samples::with_store(&self.0, |samples| {
            Ok(work(&mut Places {
                samples,
                tasks: &tasks,
            }))
        })
    }

    fn history_and_last<T>(
        &self,
        work: impl FnOnce(&mut SqliteHistory, &mut Option<String>) -> T,
    ) -> Result<T, String> {
        runtime::with_history_and_last(&self.0, work)
    }
}

/// Whatever the switch and `keep_thread` say now: a thread may be from before.
fn has_deep_projects(config: &Config) -> bool {
    !config.deep_runs.projects.is_empty()
}

impl App for Here {
    fn in_the_way(&self) -> Option<&'static str> {
        if runtime::command_on_screen(&self.0) {
            return Some("Close the card of your last command first");
        }
        if crate::voice_commands::any_alive() {
            return Some("Finish or drop your open draft or deep task first");
        }
        runtime::dictation_busy(&self.0).then_some("Wait until your dictation ends")
    }

    /// A settings file that cannot be read may have one.
    fn deep_projects(&self) -> bool {
        runtime::config(&self.0).map_or(true, |config| has_deep_projects(&config))
    }

    type Quiet = crate::door::Closed;

    /// The agent's too, which go on without a card and would send or keep the words after the yes.
    fn quiet(&self) -> Option<Self::Quiet> {
        let closes = DOOR.close(crate::chats::cancel_every_answer, LONGEST);
        tauri::async_runtime::block_on(closes)
    }

    fn erased(&self, all: &[Item], has: &dyn Fn(&str) -> bool) {
        let app = &self.0;
        let any = |is: fn(&Item) -> bool| all.iter().any(is);
        let todo = any(|item| matches!(item, Item::Todo(_)));
        // Before its alert closes: closing one asks at once what to say next.
        if todo {
            crate::tasks::plan_alerts_now(app);
        }
        // Before the rest, so that no Retry is left to press.
        runtime::close_cards_saying(app, has);
        crate::quick_panel::mac::forget(app, has);
        crate::mail_summary::forget_drafts(has);
        // The traces of what is gone go with it.
        if let Err(why) = runtime::with_history_mut(app, |_| Ok(())) {
            tracing::warn!("the traces of what was forgotten: {why}");
        }
        // An open History or panel, whatever went: its trace may have.
        crate::home::emit_changed(app);
        if any(|item| matches!(item, Item::Question(_))) {
            crate::mail_summary::prune(app);
            crate::learn_questions::deleted(app);
        }
        if any(|item| matches!(item, Item::Command(_))) {
            crate::home::refresh(app, "commands");
        }
        if todo {
            crate::tasks::today_moved(app);
            crate::tasks::plan_nudges(app);
        }
    }
}

/// Everything that forgetting this fact would erase, and what it would not. Erases nothing.
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_forget_card(app: AppHandle, fact: String) -> Result<ForgetSays, String> {
    away(app, move |here, held| {
        Ok(card::open(here, held, &fact).map_or_else(no, says))
    })
    .await
}

/// The user's yes to the card with this number, with the choices they ticked.
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_forget(
    app: AppHandle,
    number: u32,
    ticked: Vec<usize>,
) -> Result<ForgetSays, String> {
    away(app, move |here, held| {
        Ok(match card::yes(here, held, number, &ticked) {
            Err(why) => no(why),
            Ok(End::Again(card)) => says(card),
            Ok(End::Forgotten) => ForgetSays::Forgotten,
            Ok(End::Still {
                parts: all,
                may,
                short,
            }) => ForgetSays::Still {
                parts: parts(all),
                may: parts(may),
                short,
            },
            Ok(End::NotAll {
                pages,
                again,
                still,
                may,
            }) => ForgetSays::NotAll {
                pages: parts(pages),
                again,
                still: parts(still),
                may: parts(may),
            },
            Ok(End::Halfway {
                why,
                gone,
                left,
                learned,
            }) => ForgetSays::Halfway {
                why,
                gone: parts(gone),
                left: parts(left),
                learned,
            },
        })
    })
    .await
}

/// The card was closed: its words are not held any more.
#[tauri::command(async)]
#[specta::specta]
pub async fn knowledge_forget_close(app: AppHandle) -> Result<(), String> {
    away(app, |_, held| {
        card::close(held);
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use hyperme_core::config::DEFAULT_CONFIG;

    use super::*;

    /// Spec 12, AC-92 (R-124): with a project, whatever its `keep_thread` and the switch; none without one.
    #[test]
    fn threads_are_named_with_any_project() {
        let has = |switch: bool, project: &str| {
            let text = DEFAULT_CONFIG.replacen(
                "[deep_runs]\nenabled = false",
                &format!("[deep_runs]\nenabled = {switch}\n{project}"),
                1,
            );
            let config = Config::parse(&text, std::path::Path::new("config.toml")).unwrap();
            assert_eq!(config.deep_runs.enabled, switch);
            has_deep_projects(&config)
        };
        for switch in [false, true] {
            assert!(!has(switch, ""));
            for keep in [false, true] {
                let project = format!(
                    "[[deep_runs.projects]]\nname = \"Sample\"\nfolders = [\"/p\"]\nkeep_thread = {keep}\n"
                );
                assert!(has(switch, &project), "{switch} {keep}");
            }
        }
    }
}
