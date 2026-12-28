//! The Meetings section of Home (specs/1293-meetings, R-31 to R-38, R-42, R-49, R-54, R-55): the
//! list, the page of one meeting from the moment it records, and what the user does there.
//!
//! **The costly failures are text sent to a service the button did not name, or of another
//! meeting, and a delete that takes the wrong one.** So every action carries the meeting's own id,
//! and a press carries what its button named: [`same_button`] asks the rule again for that meeting.
//!
//! It is there on macOS 26 or later: [`on`].
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use hyperme_core::config::{Config, ResolvedTask, Task, on_this_mac};
use hyperme_core::lang::Lang;
use hyperme_core::meeting_access::{Button, MayRead, buttons, only_here, was_named, who_may_read};
use hyperme_core::meeting_ask::ASK_IN;
use hyperme_core::meeting_card::{TranscribeCard, name_of, proposed_language};
use hyperme_core::meeting_keep::KeepSound;
use hyperme_core::meeting_notes::{Guest, Kind, Owner, raw_matters, shown};
use hyperme_core::meeting_recorder::Told;
use hyperme_core::meeting_steps::{AFTER, MeetingReader, Pressed, Steps, StepsHost};
use hyperme_core::meeting_store::{
    Gap, Had, Item, ItemState, Meeting, MeetingCleanup, MeetingId, MeetingStore, NewMeeting,
    ReadSide, Sound, StartedBy, Step, StepLine, StepState, Turn, TurnSide,
};
use hyperme_core::tasks::{Due, NewTask, Source};
use hyperme_core::traits::{Error, ErrorKind};
use serde::{Deserialize, Serialize};
use time::Date;

/// One meeting in the list (R-49).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingListed {
    pub id: String,
    pub title: String,
    pub started_ms: i64,
    /// In seconds; 0 until it ends.
    pub lasted: i64,
    /// A key the page has words for.
    pub state: &'static str,
}

/// Live text for the page of the meeting that is recorded (6.2b). No `Debug`: nothing prints it.
#[derive(Serialize, specta::Type)]
#[allow(missing_debug_implementations)]
pub struct LivePage {
    /// Another one than the page has: the lines it has are no longer, and these are all.
    pub epoch: u32,
    /// Those that will not change, in the order they settled.
    pub lines: Vec<LiveLine>,
    /// Those that may still change, all of them.
    pub changing: Vec<LiveLine>,
    /// What to say of the live text itself, or empty.
    pub note: &'static str,
}

#[derive(Serialize, specta::Type)]
#[allow(missing_debug_implementations)]
pub struct LiveLine {
    pub side: &'static str,
    pub start_ms: i64,
    pub words: String,
}

/// Everything the page of one meeting shows. Its text is what people said: plain text, always.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingPage {
    pub id: String,
    pub title: String,
    pub started_ms: i64,
    /// In seconds; 0 until it ends.
    pub lasted: i64,
    /// As in the list.
    pub state: &'static str,
    /// While it records, what the red sign says, if anything.
    pub sign: String,
    /// Delete was pressed and it is still here: it is deleted when the recording stops, or see
    /// `not_deleted`.
    pub to_delete: bool,
    /// That could not be done yet: nothing records it any more, or it could not be written down.
    pub not_deleted: bool,
    /// The question of Stop and delete has no answer and is on no screen, as after a quit: the page
    /// asks it again, and until then nothing is read or sent.
    pub asks_again: bool,
    /// The switch "Make the notes" of this meeting (R-55).
    pub notes_by_themselves: bool,
    /// Why that switch cannot be turned on: `press`, `no_server`, or empty when it can.
    pub switch_blocked: &'static str,
    pub steps: Vec<MeetingStep>,
    /// What Make notes, or its Try again, would send to, one for each service; empty when there is
    /// nothing to press.
    pub button: Vec<NotesButton>,
    /// The notes could be made, but only a server on this Mac may read and none is chosen.
    pub no_server: bool,
    /// Only a server on this Mac may read it, so choosing another service would offer nothing.
    pub only_here: bool,
    /// It was deleted, or is to be: nobody reads it any more.
    pub sound_gone: bool,
    /// `sound_gone`, but its files could not be deleted yet (issue 1356).
    pub sound_left: bool,
    /// Some side has a file with sound in it now, so the page may say that it is kept.
    pub has_sound: bool,
    /// Offered for deletion (R-42): `short`, `no_words`, or empty.
    pub worthless: &'static str,
    /// The summary, the decisions and the open items, without the removed ones.
    pub lines: Vec<MeetingLine>,
    /// What the reading shown found on each side.
    pub sides: Vec<MeetingSide>,
    /// When a side was lost while it was recorded, in order of time.
    pub gaps: Vec<MeetingGap>,
    /// The last try to read its sound gave no reading.
    pub not_read: bool,
    /// What that try found on each side, if it got to know. `sides` are of the text shown.
    pub tried: Vec<MeetingSide>,
    /// The language of that try, `es` or `en`; empty when it did not hear the sound to its end.
    pub tried_in: &'static str,
    /// Its sound is the only copy of what was said, so only the user deletes it.
    pub never_read: bool,
    /// The language it is read in: `es` or `en`.
    pub language: &'static str,
    pub turns: Vec<MeetingTurn>,
}

/// How a step went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingStep {
    /// `read` or `notes`.
    pub step: &'static str,
    /// `waiting`, `running`, `done`, `empty`, `unmended`, `failed`, or `too_long`: it failed because
    /// the text is more than the service takes in one request. `unmended`: there are notes, but the
    /// request for the quotes that were not in the text failed or was not sent.
    pub state: &'static str,
    /// Who did it, by name; empty when nobody did yet.
    pub by: String,
    /// The same, as the `provider` of a button.
    pub service: String,
    /// The user corrected the text after it.
    pub older: bool,
    /// Lines left out because the text does not hold them, or, when `unmended`, because their quotes
    /// could not be asked for again.
    pub left_out: u32,
}

/// What a press on Make notes says yes to: this service, this address and this model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct NotesButton {
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    /// The service as the button calls it.
    pub name: String,
    pub on_this_mac: bool,
    /// The service that the card of the meeting named, and so the message for the others, when it is
    /// not this one; else empty.
    pub card_named: String,
}

/// What Settings shows of the meetings (R-27, R-40, R-50, R-55).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingSettings {
    /// This macOS has no meetings: the page says why, and shows nothing else.
    pub too_old: bool,
    pub keep_sound: KeepSound,
    pub cleanup: MeetingCleanup,
    /// Who would get the text of a meeting that starts now, in the words of its card.
    pub who_reads: String,
    /// Somebody may read it with no press. Without it nothing of `after` runs by itself.
    pub by_itself: bool,
    /// The service outside this Mac that writes the notes, for the Privacy page (#1578). Empty when
    /// the notes are off or made on this Mac.
    pub notes_go_to: String,
    /// What can be done after a meeting, in order.
    pub after: Vec<AfterSetting>,
    /// The apps whose calls bring "Transcribe?" by themselves (R-46).
    pub ask_in: Vec<AskSetting>,
}

/// Whether HyperMe asks by itself about the calls of one app (R-46).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AskSetting {
    /// Its key under `[meetings]`.
    pub setting: &'static str,
    pub title: String,
    pub on: bool,
}

/// The setting that says if a step runs by itself when a meeting ends (R-55).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AfterSetting {
    /// Its key under `[meetings]`.
    pub setting: &'static str,
    pub title: &'static str,
    pub on: bool,
}

/// One line of the notes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingLine {
    pub id: i64,
    /// `summary`, `decision` or `open`.
    pub kind: &'static str,
    pub text: String,
    /// Whose it is: a name, or empty when it is not clear.
    pub owner: String,
    /// It is the user's own.
    pub mine: bool,
    /// `YYYY-MM-DD`, or empty.
    pub due: String,
    /// The day as it was said, or empty.
    pub due_said: String,
    /// It became a to-do.
    pub accepted: bool,
    pub quotes: Vec<MeetingQuote>,
}

/// One of the user's own open items that waits for an answer, in "From your meetings" (R-36).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingWaiting {
    /// Its meeting.
    pub meeting: String,
    pub line: MeetingLine,
}

/// Where a line comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingQuote {
    pub turn: i64,
    /// Empty when the line only rests on the turn.
    pub words: String,
    /// `me`, `them` or `room`.
    pub side: &'static str,
    /// Milliseconds from the start of the meeting.
    pub at: i64,
    /// The turn as it was heard, when a number or a "no" differs from what was read (R-33).
    pub heard: String,
}

/// What a reading found on one side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingSide {
    /// `me`, `them` or `room`.
    pub side: &'static str,
    /// `words`, `silence`, `sound_no_words` or `no_file`. The page warns of the last two.
    pub had: &'static str,
}

/// A stretch with no sound of one side, from the start of the meeting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingGap {
    /// `me`, `them` or `room`.
    pub side: &'static str,
    pub from_ms: i64,
    pub to_ms: i64,
}

/// What somebody said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingTurn {
    pub id: i64,
    /// `me`, `them` or `room`.
    pub side: &'static str,
    /// Milliseconds from the start of the meeting.
    pub at: i64,
    pub words: String,
}

impl NotesButton {
    fn of(button: &Button, start: &NewMeeting, config: &Config) -> Self {
        let task = button.names();
        let other = start.named.as_ref().filter(|_| !was_named(start, task));
        NotesButton {
            card_named: other.map_or_else(String::new, |service| {
                if on_this_mac(&service.endpoint) {
                    "a server on this Mac".to_owned()
                } else {
                    name_of(&service.provider, &service.endpoint, config)
                }
            }),
            name: name_of(&task.provider, &task.endpoint, config),
            on_this_mac: on_this_mac(&task.endpoint),
            provider: task.provider.clone(),
            model: task.model.clone(),
            endpoint: task.endpoint.clone(),
        }
    }
}

/// The settings as they would be followed: who reads is asked of the card and the rule that a meeting
/// started now goes by, so Settings cannot say something else.
/// `ready` says whether a service has its key, or needs none.
fn settings(config: &Config, too_old: bool, ready: &dyn Fn(&str) -> bool) -> MeetingSettings {
    let card = TranscribeCard::new(StartedBy::Hand, None, Lang::En, config);
    let start = card.starts(0, 0);
    let may = who_may_read(&start, config, true);
    let name = |task: &ResolvedTask| match on_this_mac(&task.endpoint) {
        true => "a server on this Mac, which may send it on".to_owned(),
        false => name_of(&task.provider, &task.endpoint, config),
    };
    // After the service of the notes, which is the first. Asks for keys, so only where it is said.
    let others = || -> Vec<String> {
        let others = buttons(&start, config).into_iter().skip(1);
        let others = others.filter(|button| ready(&button.names().provider));
        others.map(|button| name(button.names())).collect()
    };
    let who_reads = card.who_reads()
        + &match &may {
            MayRead::ByItself(task) => {
                let mut more = String::new();
                if on_this_mac(&task.endpoint) {
                    more += " That server may send it on.";
                }
                let others = match config.meetings.make_notes {
                    true => vec![],
                    false => others(),
                };
                if !others.is_empty() {
                    more += &format!(
                        " You can press another one instead: {}.",
                        others.join(", or ")
                    );
                }
                more
            }
            MayRead::IfPressed(button) => {
                let task = button.names();
                let others = others();
                if !others.is_empty() {
                    let all = [vec![name(task)], others].concat();
                    format!(" Then the one you press does: {}.", all.join(", or "))
                } else if on_this_mac(&task.endpoint) {
                    " Then a server on this Mac does, and may send it on.".to_owned()
                } else {
                    format!(" Then {} does.", name(task))
                }
            }
            MayRead::NoServerHere => String::new(),
        };
    let after = AFTER.iter().filter_map(|after| {
        let (title, on) = match after.step {
            Step::Notes => (
                "Make the notes when a meeting ends",
                config.meetings.make_notes,
            ),
            // Always done, or not built.
            Step::Read | Step::Clean | Step::Facts => return None,
        };
        Some(AfterSetting {
            setting: after.setting,
            title,
            on,
        })
    });
    MeetingSettings {
        too_old,
        keep_sound: config.meetings.keep_sound,
        cleanup: config.meetings.cleanup,
        who_reads,
        by_itself: matches!(may, MayRead::ByItself(_)),
        notes_go_to: match &may {
            MayRead::ByItself(task) if !too_old && !on_this_mac(&task.endpoint) => name(task),
            _ => String::new(),
        },
        after: after.collect(),
        ask_in: ASK_IN
            .iter()
            .map(|ask| AskSetting {
                setting: ask.setting,
                title: format!("Ask about calls in {}", ask.name),
                on: ask.is_on(&config.meetings),
            })
            .collect(),
    }
}

/// Keeps the buttons of the services that can be used now. That of the notes stays without its key,
/// which the press then says; another one is offered only when it is `ready`: it has its key, or
/// needs none.
fn with_a_key(page: &mut MeetingPage, config: &Config, ready: &dyn Fn(&str) -> bool) {
    let notes = config.task(Task::MeetingNotes).provider;
    page.button
        .retain(|b| b.provider == notes || ready(&b.provider));
}

/// The button of the meeting that began as `start`, with the settings of now, if it still names
/// what the page showed. Anything else is `None`, and nothing is sent (R-28, AC-21).
pub fn same_button(start: &NewMeeting, named: &NotesButton, config: &Config) -> Option<Button> {
    buttons(start, config)
        .into_iter()
        .find(|button| NotesButton::of(button, start, config) == *named)
}

/// Its title, or its time in the zone it was held in until something gives one (R-48).
fn title_of(meeting: &Meeting) -> String {
    if let Some(title) = &meeting.title {
        return title.clone();
    }
    let start = &meeting.start;
    let minute = start.started_ms.div_euclid(60_000) + i64::from(start.utc_offset_min);
    let (hour, minute) = (minute.div_euclid(60).rem_euclid(24), minute.rem_euclid(60));
    format!("Call, {hour:02}:{minute:02}")
}

fn lasted(meeting: &Meeting) -> i64 {
    let ended = meeting.ended_ms.unwrap_or(meeting.start.started_ms);
    (ended - meeting.start.started_ms).max(0) / 1000
}

fn line_of(steps: &[StepLine], step: Step) -> Option<&StepLine> {
    steps.iter().find(|line| line.step == step)
}

/// Where a meeting stands. `recorded` is whether the recorder has it now: a row with no end that
/// nobody records was cut by a crash.
fn state_of(meeting: &Meeting, steps: &[StepLine], recorded: bool) -> &'static str {
    if meeting.ended_ms.is_none() {
        return if recorded { "recording" } else { "cut" };
    }
    match line_of(steps, Step::Read).map(|line| line.state) {
        Some(StepState::Running) => return "reading",
        Some(StepState::Empty) => return "no_words",
        Some(StepState::Done) => {}
        // The text of a reading before is still there.
        _ if meeting.reading.is_some() => {}
        // Only notes are too long or not mended.
        Some(StepState::Failed | StepState::TooLong | StepState::Unmended | StepState::CutOff) => {
            return "read_failed";
        }
        Some(StepState::Waiting) | None => return "to_read",
    }
    match line_of(steps, Step::Notes).map(|line| line.state) {
        Some(StepState::Running) => "making_notes",
        Some(StepState::Done | StepState::Unmended) => "notes",
        Some(StepState::Empty) => "nothing_found",
        Some(StepState::Failed | StepState::TooLong | StepState::CutOff) => "notes_failed",
        Some(StepState::Waiting) | None => "text",
    }
}

/// One line of the list.
pub fn listed(meeting: &Meeting, steps: &[StepLine], recorded: bool) -> MeetingListed {
    MeetingListed {
        id: meeting.id.0.clone(),
        title: title_of(meeting),
        started_ms: meeting.start.started_ms,
        lasted: lasted(meeting),
        state: state_of(meeting, steps, recorded),
    }
}

/// What the store has of one meeting.
#[derive(Debug)]
pub struct Kept {
    pub meeting: Meeting,
    pub steps: Vec<StepLine>,
    pub turns: Vec<Turn>,
    pub items: Vec<Item>,
    pub guests: Vec<Guest>,
    /// Some side has a file with sound in it.
    pub has_sound: bool,
    /// The folder of its sound is there, or cannot be looked at.
    pub sound_left: bool,
}

/// `es` or `en`.
fn code(language: &str) -> &'static str {
    proposed_language(Some(language), None).code()
}

fn side(read: &ReadSide) -> MeetingSide {
    MeetingSide {
        side: side_key(read.side),
        had: match read.had {
            Had::Words => "words",
            Had::Silence => "silence",
            Had::SoundNoWords => "sound_no_words",
            Had::NoFile => "no_file",
        },
    }
}

fn gap(gap: &Gap) -> MeetingGap {
    MeetingGap {
        side: side_key(gap.side),
        from_ms: gap.from_ms,
        to_ms: gap.to_ms,
    }
}

/// Whether Make notes is there to press: the meeting is closed, it was read, and the notes are not
/// being made, about to be made by themselves, or made already from the words of now.
fn may_press(kept: &Kept, config: &Config) -> bool {
    let meeting = &kept.meeting;
    let words = match line_of(&kept.steps, Step::Read).map(|line| line.state) {
        Some(StepState::Done) => true,
        Some(StepState::Failed | StepState::CutOff) => meeting.reading.is_some(),
        _ => false,
    };
    if meeting.ended_ms.is_none() || !words {
        return false;
    }
    let Some(notes) = line_of(&kept.steps, Step::Notes) else {
        return true;
    };
    match notes.state {
        StepState::Running => false,
        StepState::Done | StepState::Empty => notes.from_older_words,
        StepState::Unmended | StepState::Failed | StepState::TooLong => true,
        StepState::Waiting | StepState::CutOff => !matches!(
            who_may_read(&meeting.start, config, notes.by_itself),
            MayRead::ByItself(_)
        ),
    }
}

/// The page of one meeting. `sign` is what the red sign says while the recorder has it now.
pub fn page(kept: &Kept, config: &Config, sign: Option<&str>) -> MeetingPage {
    let meeting = &kept.meeting;
    let listed = listed(meeting, &kept.steps, sign.is_some());
    let start = &meeting.start;
    let (mut button, mut no_server) = (vec![], false);
    if may_press(kept, config) {
        button = buttons(start, config);
        no_server = button.is_empty();
        // Not again to one that would only say the same.
        let notes = line_of(&kept.steps, Step::Notes);
        if let Some(line) = notes.filter(|line| line.state == StepState::TooLong) {
            button.retain(|b| {
                (&b.names().provider, &b.names().model) != (&line.service, &line.model)
            });
        }
    }
    let silent = line_of(&kept.steps, Step::Read).is_some_and(|l| l.state == StepState::Empty);
    let lines = kept.items.iter();
    MeetingPage {
        sign: sign.unwrap_or_default().to_owned(),
        to_delete: false,
        not_deleted: false,
        asks_again: false,
        notes_by_themselves: line_of(&kept.steps, Step::Notes).is_some_and(|line| line.by_itself),
        switch_blocked: blocked(&meeting.start, config),
        steps: kept.steps.iter().filter_map(|l| step(l, config)).collect(),
        button: button
            .iter()
            .map(|b| NotesButton::of(b, start, config))
            .collect(),
        no_server,
        only_here: only_here(start, config),
        sound_gone: meeting.sound == Sound::Gone,
        sound_left: meeting.sound == Sound::Gone && kept.sound_left,
        has_sound: meeting.sound == Sound::Kept && kept.has_sound,
        worthless: match meeting.ended_ms {
            Some(_) if silent => "no_words",
            Some(_) if meeting.is_short() => "short",
            _ => "",
        },
        lines: lines.filter_map(|item| line(item, &kept.guests)).collect(),
        sides: meeting.sides.iter().map(side).collect(),
        gaps: meeting.gaps.iter().map(gap).collect(),
        not_read: meeting.not_read.is_some(),
        tried: meeting.tried.iter().map(side).collect(),
        tried_in: meeting.tried_language.as_deref().map_or("", code),
        never_read: meeting.ended_ms.is_some()
            && meeting.sound == Sound::Kept
            && meeting.reading.is_none(),
        language: code(&meeting.start.language),
        turns: kept.turns.iter().filter(|t| !t.erased).map(turn).collect(),
        id: listed.id,
        title: listed.title,
        started_ms: listed.started_ms,
        lasted: listed.lasted,
        state: listed.state,
    }
}

/// Why "Make the notes" cannot be turned on for this meeting (R-55): no service would read it by
/// itself, so the switch would promise what does not happen.
fn blocked(start: &NewMeeting, config: &Config) -> &'static str {
    match who_may_read(start, config, true) {
        MayRead::ByItself(_) => "",
        MayRead::IfPressed(_) => "press",
        MayRead::NoServerHere => "no_server",
    }
}

fn step(line: &StepLine, config: &Config) -> Option<MeetingStep> {
    Some(MeetingStep {
        step: match line.step {
            Step::Read => "read",
            Step::Notes => "notes",
            // Not built (R-45).
            Step::Clean | Step::Facts => return None,
        },
        state: match line.state {
            StepState::Waiting => "waiting",
            StepState::Running => "running",
            StepState::Done => "done",
            StepState::Empty => "empty",
            StepState::Unmended => "unmended",
            StepState::TooLong => "too_long",
            StepState::Failed | StepState::CutOff => "failed",
        },
        by: config
            .provider(&line.service)
            .map_or_else(|| line.service.clone(), |p| p.name.clone()),
        service: line.service.clone(),
        older: line.from_older_words,
        left_out: line.left_out,
    })
}

fn side_key(side: TurnSide) -> &'static str {
    match side {
        TurnSide::Me => "me",
        TurnSide::Them => "them",
        TurnSide::Room => "room",
    }
}

fn turn(turn: &Turn) -> MeetingTurn {
    MeetingTurn {
        id: turn.id.0,
        side: side_key(turn.side),
        at: turn.start_ms,
        words: turn.words().to_owned(),
    }
}

/// The group "From your meetings", from the user's own items that wait. They are nobody else's, so no
/// guest is needed to say whose.
pub fn waiting(items: &[Item]) -> Vec<MeetingWaiting> {
    let waits = |item: &Item| {
        Some(MeetingWaiting {
            meeting: item.meeting.0.clone(),
            line: line(item, &[])?,
        })
    };
    items.iter().filter_map(waits).collect()
}

/// `None` for a line the user removed, or whose words were forgotten.
fn line(item: &Item, guests: &[Guest]) -> Option<MeetingLine> {
    let line = &item.line;
    if item.state == ItemState::Removed || line.text.is_empty() {
        return None;
    }
    let quotes = line.quotes.iter().zip(&item.turns);
    Some(MeetingLine {
        id: item.id.0,
        kind: match line.kind {
            Kind::Summary => "summary",
            Kind::Decision => "decision",
            Kind::Open => "open",
        },
        text: line.text.clone(),
        owner: match &line.owner {
            Owner::Me => "Me".to_owned(),
            Owner::Guest(id) => guests
                .iter()
                .find(|guest| guest.id == *id)
                .map(|guest| guest.name.clone())
                .unwrap_or_default(),
            Owner::Said(name) => name.clone(),
            Owner::Unknown => String::new(),
        },
        mine: line.owner == Owner::Me,
        due: line.due.map(|day| day.to_string()).unwrap_or_default(),
        due_said: line.due_said.clone().unwrap_or_default(),
        accepted: item.state == ItemState::Accepted,
        quotes: quotes
            .map(|(quote, turn)| MeetingQuote {
                turn: turn.id.0,
                words: quote
                    .words
                    .as_deref()
                    .map(|words| shown(turn, words))
                    .unwrap_or_default(),
                side: side_key(turn.side),
                at: turn.start_ms,
                heard: if raw_matters(turn) {
                    turn.raw.clone()
                } else {
                    String::new()
                },
            })
            .collect(),
    })
}

/// The to-do an accepted item becomes, with the user's words for it: an ordinary one, with nothing
/// that says where it came from (R-37). It is planned for its day, or for today.
pub fn to_do(item: &Item, title: &str, today: Date, now_ms: i64) -> Result<NewTask, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("Type what to do".to_owned());
    }
    let due = item.line.due;
    Ok(NewTask {
        title: title.to_owned(),
        notes: None,
        day: Some(due.map_or(today, |day| day.max(today))),
        due: due.map(|date| Due { date, time: None }),
        source: Source::HyperMe,
        blocked_by: Vec::new(),
        created_at: now_ms,
        arrived_day: today,
        check_date: false,
    })
}

/// Why the steps of a meeting wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wait {
    /// The question of Stop and delete has no answer yet, where it was asked: on the page, on the
    /// red sign or on both. On neither when the last run left it open, or when its answer could not
    /// be written down; then its page asks `again` while it is open, and leaving it is no answer.
    /// Whether it is `written` for the next launch.
    Question {
        page: bool,
        sign: bool,
        again: bool,
        written: bool,
    },
    /// Delete was pressed, and it is not deleted yet. Whether that is `written` for the next launch.
    Delete { written: bool },
}

/// How long a recording that somebody objected to may go on while its question is written down.
const WRITTEN_WITHIN: Duration = Duration::from_millis(200);

/// Where Stop and delete was pressed, and so where its question is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In Home, which takes its questions with it when it closes.
    Page,
    Sign,
}

/// The meetings of Stop and delete whose question has no answer yet, and those that are to be
/// deleted. Their steps wait, those that were running too: a question until it is answered or left
/// in each [`Place`] where it was asked, since somebody may have objected and the steps would send
/// the text; a Delete until it is done or the user presses Keep, or to read the meeting or make its
/// notes. Both are written down: the next launch does the Delete, and a question is open again there
/// until somebody answers it, since then leaving a page is no answer.
#[derive(Debug, Default, Clone)]
pub struct Asked {
    all: Arc<Mutex<HashMap<MeetingId, Wait>>>,
    /// Held while a question or a Delete is written down, done or taken back, so that of a Keep and
    /// a deletion one is over before the other looks. Always taken before `all`, which must not wait
    /// for the disk.
    writing: Arc<Mutex<()>>,
}

impl Asked {
    /// At launch, with the questions that the last run left open.
    pub fn again(open: Vec<MeetingId>) -> Self {
        let question = Wait::Question {
            page: false,
            sign: false,
            again: false,
            written: true,
        };
        let all = open.into_iter().map(|id| (id, question)).collect();
        Asked {
            all: Arc::new(Mutex::new(all)),
            writing: Arc::default(),
        }
    }

    fn all(&self) -> MutexGuard<'_, HashMap<MeetingId, Wait>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn writing(&self) -> MutexGuard<'_, ()> {
        // It is held while the store is waited for, and the answers are commands, on the workers.
        #[cfg(target_os = "macos")]
        return hyperme_platform::store_lock::lock(&self.writing);
        #[cfg(not(target_os = "macos"))]
        self.writing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Only here, not for the next launch: [`Asked::stop`] writes it down. Does not undo a Delete.
    pub fn ask(&self, id: &MeetingId, place: Place) {
        let mut all = self.all();
        let wait = all.entry(id.clone()).or_insert(Wait::Question {
            page: false,
            sign: false,
            again: false,
            written: false,
        });
        if let Wait::Question { page, sign, .. } = wait {
            match place {
                Place::Page => *page = true,
                Place::Sign => *sign = true,
            }
        }
    }

    /// The question was left without an answer in this place, and is still open if it was asked in
    /// the other too. Does not undo a Delete: a page that was left says this late. While `take_back`
    /// cannot undo what is written, the meeting waits and its page asks again.
    pub fn kept(
        &self,
        id: &MeetingId,
        place: Place,
        take_back: impl Fn(&MeetingId) -> Result<(), Error>,
    ) {
        self.leave(place, |other| other == id, take_back);
    }

    /// Those of `which` meetings that no longer wait, now that their question was left there.
    fn leave(
        &self,
        place: Place,
        which: impl Fn(&MeetingId) -> bool,
        take_back: impl Fn(&MeetingId) -> Result<(), Error>,
    ) -> HashSet<MeetingId> {
        let _writing = self.writing();
        let mut over = Vec::new();
        for (id, wait) in self.all().iter_mut() {
            let Wait::Question {
                page, sign, again, ..
            } = wait
            else {
                continue;
            };
            if place == Place::Page && which(id) {
                *again = false;
            }
            let here = match place {
                Place::Page => &mut *page,
                Place::Sign => &mut *sign,
            };
            if which(id) && std::mem::take(here) && !*page && !*sign {
                over.push(id.clone());
            }
        }
        let free = |id: &MeetingId| {
            if take_back(id).is_err() {
                return false;
            }
            let mut all = self.all();
            // Asked again meanwhile, it stays, and what was written of it no longer is.
            if let Some(Wait::Question {
                page,
                sign,
                written,
                ..
            }) = all.get_mut(id)
                && (*page || *sign)
            {
                *written = false;
                return false;
            }
            all.remove(id).is_some()
        };
        over.into_iter().filter(free).collect()
    }

    /// Whether its question is open and is asked nowhere now.
    fn on_no_screen(&self, id: &MeetingId) -> bool {
        matches!(
            self.all().get(id),
            Some(Wait::Question {
                page: false,
                sign: false,
                ..
            })
        )
    }

    /// Whether the page must ask the question again. Not while it is `recorded`: the page offers Stop
    /// and delete.
    pub fn asks_again(&self, id: &MeetingId, recorded: bool) -> bool {
        !recorded && self.on_no_screen(id)
    }

    /// The page asks it again, until that page is left or Home closes.
    pub fn shown_again(&self, id: &MeetingId) {
        if let Some(Wait::Question { again, .. }) = self.all().get_mut(id) {
            *again = true;
        }
    }

    /// Nothing holds this meeting any more, a Delete neither. Whether something did. When `take_back`
    /// cannot undo what is written, it stays to be deleted, or its page asks again.
    pub fn free(
        &self,
        id: &MeetingId,
        take_back: impl FnOnce() -> Result<(), Error>,
    ) -> Result<bool, Error> {
        let _writing = self.writing();
        if self.waits(id)
            && let Err(e) = take_back()
        {
            if let Some(Wait::Question { page, sign, .. }) = self.all().get_mut(id) {
                (*page, *sign) = (false, false);
            }
            return Err(e);
        }
        Ok(self.all().remove(id).is_some())
    }

    /// Runs `question` or `delete` for each that waits for that and could not be written down. With
    /// none it does not wait for a deletion that hangs.
    pub fn write_down(&self, question: impl Fn(&MeetingId), delete: impl Fn(&MeetingId)) {
        if self.not_written().is_empty() {
            return;
        }
        let _writing = self.writing();
        for (id, wait) in self.not_written() {
            match wait {
                Wait::Question { .. } => question(&id),
                Wait::Delete { .. } => delete(&id),
            }
        }
    }

    fn not_written(&self) -> Vec<(MeetingId, Wait)> {
        let all = self.all();
        let not = all.iter().filter(|(_, wait)| {
            let (Wait::Question { written, .. } | Wait::Delete { written }) = wait;
            !written
        });
        not.map(|(id, wait)| (id.clone(), *wait)).collect()
    }

    pub fn waits(&self, id: &MeetingId) -> bool {
        self.all().contains_key(id)
    }

    pub fn to_delete(&self, id: &MeetingId) -> bool {
        matches!(self.all().get(id), Some(Wait::Delete { .. }))
    }

    /// Whether the user must be told that a Delete is not done: only one that is written down and
    /// waits for the recorder is as it should be.
    pub fn not_deleted(&self, id: &MeetingId, recorded: bool) -> bool {
        match self.all().get(id) {
            Some(Wait::Delete { written }) => !(recorded && *written),
            _ => false,
        }
    }

    /// Whether the question of Stop and delete is open: nobody answered it, or the Delete failed.
    pub fn asks(&self, id: &MeetingId, recorded: bool) -> bool {
        let open = matches!(self.all().get(id), Some(Wait::Question { .. }));
        open || self.not_deleted(id, recorded)
    }

    /// Whether a question of Stop and delete is on a screen, or is one that the next launch would not
    /// know of. Not one that is written down and that nobody is looking at.
    pub fn question_holds_update(&self) -> bool {
        self.all().values().any(|wait| match *wait {
            Wait::Question {
                page,
                sign,
                again,
                written,
            } => page || sign || again || !written,
            Wait::Delete { .. } => false,
        })
    }

    /// Those to be deleted that are not deleted yet.
    pub fn deletes(&self) -> Vec<MeetingId> {
        let all = self.all();
        let deletes = all
            .iter()
            .filter(|(_, wait)| matches!(wait, Wait::Delete { .. }));
        deletes.map(|(id, _)| id.clone()).collect()
    }

    /// Runs `stop`, with the question of Stop and delete open from before it where it `asks`, and
    /// written down by `write`, so that a meeting that closed is not free for the next launch. Somebody
    /// objected, so the recording never waits for that more than [`WRITTEN_WITHIN`], and stops too
    /// when `write` fails: the meeting waits in this run all the same. The question stays open when
    /// `stop` fails: a recorder that did not answer in time may still close the meeting, and nothing
    /// is done with it before the user answers. `wrote` is called when the write is over, however late,
    /// on a thread of its own.
    pub fn stop(
        &self,
        id: &MeetingId,
        asks: Option<Place>,
        write: impl FnOnce() -> Result<(), Error> + Send + 'static,
        wrote: impl FnOnce() + Send + 'static,
        stop: impl FnOnce() -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.stop_within(WRITTEN_WITHIN, id, asks, write, wrote, stop)
    }

    fn stop_within(
        &self,
        limit: Duration,
        id: &MeetingId,
        asks: Option<Place>,
        write: impl FnOnce() -> Result<(), Error> + Send + 'static,
        wrote: impl FnOnce() + Send + 'static,
        stop: impl FnOnce() -> Result<(), Error>,
    ) -> Result<(), Error> {
        if let Some(place) = asks {
            self.ask(id, place);
            let (asked, id) = (self.clone(), id.clone());
            let (done, written) = mpsc::channel();
            // On a thread of its own: another deletion, the database or the disk may hold it up. One
            // that is late ends by itself. With no thread `done` is gone at once, and a quit writes.
            let _ = std::thread::Builder::new()
                .name("hyperme-question".into())
                .spawn(move || {
                    asked.write_question(&id, write);
                    let _ = done.send(());
                    wrote();
                });
            let _ = written.recv_timeout(limit);
        }
        stop()
    }

    /// Runs `write` for a question that is open and not written down. This may come late: every
    /// answer takes `writing` too, so it either came before, and then nothing is open here, or it
    /// comes after and takes back what this wrote. `written` only ever turns true, for the question
    /// that is open now, whose mark is then in the store whoever asked for it.
    fn write_question(&self, id: &MeetingId, write: impl FnOnce() -> Result<(), Error>) {
        let _writing = self.writing();
        let open = matches!(
            self.all().get(id),
            Some(Wait::Question { written: false, .. })
        );
        if open
            && write().is_ok()
            && let Some(Wait::Question { written, .. }) = self.all().get_mut(id)
        {
            *written = true;
        }
    }

    /// The meetings whose steps run now that the recorder said this: those that closed, but for one
    /// whose question is open or is asked now.
    pub fn to_run(&self, told: &[Told]) -> Vec<MeetingId> {
        for said in told {
            if let Told::AskDelete(id) = said {
                self.ask(id, Place::Page);
            }
        }
        let closed = told.iter().filter_map(|said| match said {
            Told::Closed(ended) => ended.meeting.clone(),
            Told::AskDelete(_) => None,
        });
        closed.filter(|id| !self.waits(id)).collect()
    }

    /// Home closed: those left without an answer there, which wait no more. One asked on the sign
    /// still has its question on the screen.
    pub fn left(&self, take_back: impl Fn(&MeetingId) -> Result<(), Error>) -> HashSet<MeetingId> {
        self.leave(Place::Page, |_| true, take_back)
    }

    /// Delete was pressed: runs `write`, for the next launch, and then `delete`, or answers `false`
    /// while the meeting is `recorded`, and then [`Asked::told`] deletes it. Its steps wait until it
    /// is gone, also when `delete` fails: the text of a meeting the user wanted gone must not be sent.
    /// One that `write` could not write down waits all the same, and the error says so. `false` also
    /// when a Keep came first.
    pub fn delete(
        &self,
        id: &MeetingId,
        write: impl FnOnce() -> Result<(), Error>,
        recorded: impl FnOnce() -> bool,
        delete: impl FnOnce() -> Result<(), Error>,
    ) -> Result<bool, Error> {
        // Before looking, so that a recorder that closes it now finds it here.
        let written = {
            let _writing = self.writing();
            let hold = |written| self.all().insert(id.clone(), Wait::Delete { written });
            hold(false);
            let done = write();
            hold(done.is_ok());
            done
        };
        if recorded() {
            return written.map(|()| false);
        }
        self.delete_held(id, delete)
    }

    /// Runs `delete` if this meeting is still to be deleted. Whether it did.
    fn delete_held(
        &self,
        id: &MeetingId,
        delete: impl FnOnce() -> Result<(), Error>,
    ) -> Result<bool, Error> {
        let _writing = self.writing();
        if !self.to_delete(id) {
            return Ok(false);
        }
        delete()?;
        self.all().remove(id);
        Ok(true)
    }

    /// What the recorder said: runs `delete` for those to be deleted that closed, or for all of them
    /// when the recorder is `gone`, and answers as [`Asked::to_run`].
    pub fn told(
        &self,
        told: &[Told],
        gone: bool,
        delete: impl Fn(&MeetingId) -> Result<(), Error>,
    ) -> Vec<MeetingId> {
        let closed = |id: &MeetingId| {
            told.iter().any(
                |said| matches!(said, Told::Closed(ended) if ended.meeting.as_ref() == Some(id)),
            )
        };
        let mut over = self.deletes();
        over.retain(|id| gone || closed(id));
        for id in &over {
            // One that fails goes on waiting, and the page offers Delete again.
            let _ = self.delete_held(id, || delete(id));
        }
        // One just deleted waits no more, and has nothing left to run. Of one kept since, Keep runs
        // the steps.
        let mut run = self.to_run(told);
        run.retain(|id| !over.contains(id));
        run
    }
}

/// The steps of this meeting were just started, so a reading that still waits is about to begin:
/// it shows as running, and nobody is offered to start it.
fn as_begun(steps: &mut [StepLine]) {
    for line in steps {
        if line.step == Step::Read && line.state == StepState::Waiting {
            line.state = StepState::Running;
        }
    }
}

/// A press's end as the page's key for it.
fn said(pressed: Pressed) -> &'static str {
    match pressed {
        Pressed::Ran => "ran",
        Pressed::AlreadyRunning => "already_running",
        Pressed::OtherButton => "other_button",
        Pressed::NothingToRead => "nothing_to_read",
        Pressed::NoRecognizer => "no_recognizer",
        Pressed::KeptNotes => "kept_notes",
    }
}

/// Why a step failed, never in the service's own words.
fn why(error: &Error) -> String {
    match error.kind {
        ErrorKind::Auth => "The service refused the key. Check it in Settings.",
        ErrorKind::Network => "The service could not be reached. Check the connection.",
        ErrorKind::Busy | ErrorKind::Limited => {
            "The service takes no more requests for now. Try again later."
        }
        ErrorKind::TooLong => "The text is more than the service takes in one request.",
        ErrorKind::Device | ErrorKind::CutOff | ErrorKind::Other => "It did not work. Try again.",
    }
    .to_owned()
}

/// A run of a step, boxed so that the page needs to know neither its recognizer nor its model.
pub type Running<'a, T> = Pin<Box<dyn Future<Output = Result<T, Error>> + Send + 'a>>;

/// What the page asks of [`Steps`].
pub trait Runner: Send + Sync {
    fn after<'a>(&'a self, id: &'a MeetingId) -> Running<'a, ()>;
    fn read_again<'a>(&'a self, id: &'a MeetingId) -> Running<'a, Pressed>;
    fn make_notes<'a>(&'a self, id: &'a MeetingId, button: &'a Button) -> Running<'a, Pressed>;
}

impl<S, R, H> Runner for Steps<S, R, H>
where
    S: MeetingStore + 'static,
    R: MeetingReader + 'static,
    H: StepsHost + 'static,
{
    fn after<'a>(&'a self, id: &'a MeetingId) -> Running<'a, ()> {
        Box::pin(Steps::after(self, id))
    }

    fn read_again<'a>(&'a self, id: &'a MeetingId) -> Running<'a, Pressed> {
        Box::pin(Steps::read_again(self, id))
    }

    fn make_notes<'a>(&'a self, id: &'a MeetingId, button: &'a Button) -> Running<'a, Pressed> {
        Box::pin(Steps::make_notes(self, id, button))
    }
}

#[cfg(target_os = "macos")]
pub mod ask;
#[cfg(target_os = "macos")]
pub mod sign;
#[cfg(target_os = "macos")]
mod wiring;

#[cfg(target_os = "macos")]
pub use mac::*;
#[cfg(all(target_os = "macos", test, feature = "rig"))]
pub(crate) use wiring::open_beside;
#[cfg(all(target_os = "macos", feature = "rig"))]
pub(crate) use wiring::rig_left;
#[cfg(target_os = "macos")]
pub use wiring::{init, quit, tidy};

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

    use hyperme_core::lang::Lang;
    use hyperme_core::meeting_access::Button;
    use hyperme_core::meeting_card::{cannot_hear, tag};
    use hyperme_core::meeting_keep::{KeepSound, sound_due};
    use hyperme_core::meeting_recorder::Input;
    use hyperme_core::meeting_steps::Pressed;
    use hyperme_core::meeting_store::{ItemId, MeetingId, MeetingStore, Step, StepLine};
    use hyperme_core::traits::Error;
    use hyperme_platform::meeting_capture::Dictating;
    use hyperme_platform::meeting_live::Line;
    use hyperme_platform::meeting_loop::Inbox;
    use hyperme_platform::meeting_store::SqliteMeetingStore;
    use hyperme_platform::permissions::{MicrophoneAccess, microphone};
    use hyperme_platform::presence::MacClock;
    use hyperme_platform::task_store::DayCounter;
    use tauri::{AppHandle, Manager, Runtime};
    use time::UtcDateTime;

    use super::wiring::Live;
    use super::{
        Asked, Kept, LiveLine, LivePage, MeetingListed, MeetingPage, MeetingSettings,
        MeetingWaiting, NotesButton, Place, Runner, as_begun, blocked, listed, page, said,
        same_button, settings, side_key, to_do, waiting, why, with_a_key,
    };

    /// The recorder of this app, as the card and the sign reach it.
    #[cfg(all(test, feature = "rig"))]
    pub(crate) fn inbox_of<R: Runtime>(app: &AppHandle<R>) -> Inbox {
        app.state::<Meetings>().inbox.clone()
    }

    pub(super) struct Meetings {
        pub(super) store: Arc<SqliteMeetingStore>,
        pub(super) asked: Asked,
        /// The meetings whose steps are running, once for each run.
        after: Mutex<Vec<MeetingId>>,
        /// The recorder, and what it shows.
        pub(super) inbox: Inbox,
        runner: Arc<dyn Runner>,
    }

    impl Meetings {
        pub(super) fn new(
            store: Arc<SqliteMeetingStore>,
            asked: Asked,
            inbox: Inbox,
            runner: Arc<dyn Runner>,
        ) -> Self {
            Meetings {
                store,
                asked,
                after: Mutex::default(),
                inbox,
                runner,
            }
        }

        fn after(&self) -> MutexGuard<'_, Vec<MeetingId>> {
            self.after.lock().unwrap_or_else(PoisonError::into_inner)
        }

        /// The steps of a meeting as the page shows them.
        fn steps(&self, id: &MeetingId) -> Result<Vec<StepLine>, Error> {
            // Asked first: a run that ends in between has written its steps down by then.
            let begun = self.after().contains(id);
            let mut steps = self.store.steps(id)?;
            if begun {
                as_begun(&mut steps);
            }
            Ok(steps)
        }

        pub(super) fn delete(&self, id: &MeetingId) -> Result<(), Error> {
            self.store.delete(id, now_ms())
        }

        /// Writes down for the next launch that this meeting is to be deleted.
        pub(super) fn write_delete(&self, id: &MeetingId) -> Result<(), Error> {
            self.store.to_delete(id, now_ms()).inspect_err(|e| {
                tracing::warn!("a meeting to be deleted was not written down: {:?}", e.kind);
            })
        }

        /// What writes down for the next launch that this meeting's question is open. It holds nothing
        /// of the app, since it may run late.
        pub(super) fn question(
            &self,
            id: &MeetingId,
        ) -> impl FnOnce() -> Result<(), Error> + Send + 'static + use<> {
            let (store, id) = (self.store.clone(), id.clone());
            move || {
                store.ask_delete(&id).inspect_err(|e| {
                    let kind = e.kind;
                    tracing::warn!("a question of Stop and delete was not written down: {kind:?}");
                })
            }
        }

        /// HyperMe quits: what could not be written down when it was pressed is tried again.
        pub(super) fn write_down(&self) {
            let question = |id: &MeetingId| {
                let _ = self.question(id)();
            };
            let delete = |id: &MeetingId| {
                let _ = self.write_delete(id);
            };
            self.asked.write_down(question, delete);
        }

        /// What is written of a question or a Delete no longer is.
        fn take_back(&self, id: &MeetingId) -> Result<(), Error> {
            self.store.keep(id).inspect_err(|e| {
                tracing::warn!("a question or a Delete was not taken back: {:?}", e.kind);
            })
        }

        /// The user keeps this meeting. Whether something held it; an error when it is deleted.
        fn free(&self, id: &MeetingId) -> Result<bool, String> {
            let not_kept = match self.asked.to_delete(id) {
                true => NOT_KEPT,
                false => NOT_ANSWERED,
            };
            let freed = self.asked.free(id, || self.take_back(id));
            let held = freed.map_err(|_| not_kept)?;
            if !held && self.store.meeting(id).map_err(words)?.is_none() {
                return Err(GONE.to_owned());
            }
            Ok(held)
        }
    }

    fn now_ms() -> i64 {
        let now = UtcDateTime::now() - UtcDateTime::UNIX_EPOCH;
        now.whole_milliseconds() as i64
    }

    const OFF: &str = "Meetings is not on.";
    const GONE: &str = "This meeting is no longer here.";
    const NOT_KEPT: &str = "This meeting could not be kept, so it is still to be deleted.";
    const NOT_ANSWERED: &str =
        "This meeting could not be kept. HyperMe asks again when you open its page.";

    /// Whether this Mac can have meetings: before macOS 26 it has none (R-50), and Settings says why.
    /// A rig build has streams of its own, on any macOS. Off in the unit tests, which never open the
    /// microphone.
    pub fn on() -> bool {
        !cfg!(test)
            && (cfg!(feature = "rig") || hyperme_platform::meeting_capture::macos::supported())
    }

    /// What the dictation and the recording of a meeting tell each other (R-22, R-23); `None` while
    /// Meetings is off.
    pub fn dictating() -> Option<Dictating> {
        static ONE: OnceLock<Dictating> = OnceLock::new();
        on().then(|| ONE.get_or_init(Dictating::default).clone())
    }

    /// The one store of the app; `None` while Meetings is off.
    pub fn store<R: Runtime>(app: &AppHandle<R>) -> Option<Arc<SqliteMeetingStore>> {
        app.try_state::<Meetings>().map(|m| m.store.clone())
    }

    /// An open list or page reads again: something changed. An update that waits looks again too.
    pub fn changed<R: Runtime>(app: &AppHandle<R>) {
        crate::home::refresh(app, "meetings");
        if let Some(app) = super::sign::app() {
            crate::updater::meeting_changed(app);
            // Its group "From your meetings" (R-36).
            crate::quick_panel::mac::todo_changed(app);
        }
    }

    /// Whether an update must neither replace the app nor restart it now (R-17). Also while a question
    /// of Stop and delete is on a screen, since a restart would take it away from whoever asked for it,
    /// and while one is not written down: the next launch would send the text of a meeting that
    /// somebody may have objected to. Any other is asked again there.
    pub fn holds_update<R: Runtime>(app: &AppHandle<R>) -> bool {
        app.try_state::<Meetings>().is_some_and(|meetings| {
            crate::update::meeting_open(meetings.inbox.shown().as_ref())
                || meetings.asked.question_holds_update()
        })
    }

    fn open(app: &AppHandle) -> Result<Arc<SqliteMeetingStore>, String> {
        store(app).ok_or_else(|| OFF.to_owned())
    }

    fn runner<R: Runtime>(app: &AppHandle<R>) -> Option<Arc<dyn Runner>> {
        app.try_state::<Meetings>().map(|m| m.runner.clone())
    }

    /// Whether macOS's question about the microphone is on the screen, in a recording that has
    /// begun: nobody has answered it, and opening the streams puts it up. A rig records with no
    /// microphone.
    pub(super) fn macos_asks() -> bool {
        !cfg!(feature = "rig") && microphone() == MicrophoneAccess::NotAsked
    }

    /// While this meeting is recorded, what the red sign says: empty when all is well.
    fn sign<R: Runtime>(app: &AppHandle<R>, id: &MeetingId) -> Option<String> {
        let shown = app.try_state::<Meetings>()?.inbox.shown()?;
        let recorded = shown.meeting.filter(|meeting| meeting.id == *id)?;
        Some(cannot_hear(&recorded.sides, macos_asks()))
    }

    fn words(error: Error) -> String {
        error.message
    }

    /// Runs what is left of a closed meeting, apart from the page.
    pub(super) fn run_after<R: Runtime>(app: &AppHandle<R>, id: MeetingId) {
        let (Some(meetings), Some(runner)) = (app.try_state::<Meetings>(), runner(app)) else {
            return;
        };
        meetings.after().push(id.clone());
        let app = app.clone();
        let live = app.try_state::<Arc<Live>>();
        let live = live.map(|live| live.inner().clone());
        tauri::async_runtime::spawn(async move {
            // macOS refuses too many recognizers at once, and this reading is the one that stays.
            if let Some(live) = live {
                live.gone().await;
            }
            if let Err(e) = runner.after(&id).await {
                tracing::warn!("a step of a meeting failed: {:?}", e.kind);
            }
            if let Some(meetings) = app.try_state::<Meetings>() {
                let mut after = meetings.after();
                let run = after.iter().position(|other| *other == id);
                if let Some(run) = run {
                    after.swap_remove(run);
                }
            }
            super::tidy(&app);
            changed(&app);
        });
    }

    /// Home's window is gone: a question left open deletes nothing, and the steps go on. On a thread
    /// that does not draw, since it is written down.
    pub fn home_closed<R: Runtime>(app: &AppHandle<R>) {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let Some(meetings) = app.try_state::<Meetings>() else {
                return;
            };
            let over = meetings.asked.left(|id| meetings.take_back(id));
            changed(&app);
            for id in over {
                run_after(&app, id);
            }
        });
    }

    pub(super) enum Press {
        Read,
        Notes(Button),
    }

    /// Runs what was pressed, in a task of its own: closing the page does not cut it.
    pub(super) async fn press<R: Runtime>(
        app: &AppHandle<R>,
        id: MeetingId,
        what: Press,
    ) -> Result<&'static str, String> {
        let runner = runner(app).ok_or(OFF)?;
        if let Some(meetings) = app.try_state::<Meetings>() {
            // Whoever presses this keeps the meeting: a question left with no answer has one, and a
            // Delete that failed is taken back. Make notes says yes to what its button named, so
            // before that the notes stop being made by themselves, whatever comes of the press.
            let waited = meetings.asked.waits(&id);
            if matches!(what, Press::Notes(_)) && waited {
                let off = meetings.store.set_by_itself(&id, Step::Notes, false);
                off.map_err(words)?;
            }
            let freed = meetings.free(&id);
            if waited {
                changed(app);
            }
            freed?;
        }
        let run = tauri::async_runtime::spawn(async move {
            match what {
                Press::Read => runner.read_again(&id).await,
                Press::Notes(button) => runner.make_notes(&id, &button).await,
            }
        });
        let done = run.await;
        super::tidy(app);
        changed(app);
        match done {
            Ok(Ok(pressed)) => Ok(said(pressed)),
            Ok(Err(e)) => Err(why(&e)),
            Err(_) => Err("It stopped before the end. Try again.".to_owned()),
        }
    }

    /// The meetings' part of Settings.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_settings(app: AppHandle) -> Result<MeetingSettings, String> {
        let config = crate::runtime::config(&app).map_err(|e| e.to_string())?;
        let ready = |provider: &str| {
            let keys = crate::settings::provider_keychain();
            hyperme_providers::any::key_ready(&config, provider, &keys)
        };
        Ok(settings(&config, !on(), &ready))
    }

    /// Saves how long the sound of meetings is kept (R-40). When that would delete the sound of more
    /// meetings now than the `agreed` ones, it saves nothing and answers how many; 0 is saved.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_keep_sound(
        app: AppHandle,
        keep: KeepSound,
        agreed: u32,
    ) -> Result<u32, String> {
        let due = sound_due(&*open(&app)?, keep, now_ms()).map_err(words)?;
        if due > agreed {
            return Ok(due);
        }
        let keep = serde_json::to_value(keep).map_err(|e| e.to_string())?;
        crate::settings::settings_set(app, "meetings".into(), "keep_sound".into(), keep)?;
        Ok(0)
    }

    /// Every meeting, the newest first.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_list(app: AppHandle) -> Result<Vec<MeetingListed>, String> {
        let meetings = app.try_state::<Meetings>().ok_or(OFF)?;
        let store = &meetings.store;
        let mut list = Vec::new();
        for id in store.all().map_err(words)? {
            // One deleted since is passed over.
            if let Some(meeting) = store.meeting(&id).map_err(words)? {
                let steps = meetings.steps(&id).map_err(words)?;
                list.push(listed(&meeting, &steps, sign(&app, &id).is_some()));
            }
        }
        Ok(list)
    }

    /// The page of one meeting.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_page(app: AppHandle, id: String) -> Result<MeetingPage, String> {
        page_of(&app, MeetingId(id))
    }

    /// What is said in the meeting that is recorded, while its page shows it (6.2b): what the page does
    /// not have yet, given the `epoch` and how many lines it `has`. It is read for 5 s after each time
    /// this is asked. `null` when this meeting is not recorded.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_live(app: AppHandle, id: String, epoch: u32, has: u32) -> Option<LivePage> {
        let live = app.try_state::<Arc<Live>>()?;
        let page = live.page(&MeetingId(id), epoch, has as usize)?;
        let lines = |lines: Vec<Line>| {
            let line = |line: Line| LiveLine {
                side: side_key(line.side),
                start_ms: line.start_ms,
                words: line.words,
            };
            lines.into_iter().map(line).collect()
        };
        Some(LivePage {
            epoch: page.epoch,
            lines: lines(page.lines),
            changing: lines(page.changing),
            note: page.note,
        })
    }

    pub(super) fn page_of<R: Runtime>(
        app: &AppHandle<R>,
        id: MeetingId,
    ) -> Result<MeetingPage, String> {
        let meetings = app.try_state::<Meetings>().ok_or(OFF)?;
        let store = &meetings.store;
        let kept = Kept {
            meeting: store.meeting(&id).map_err(words)?.ok_or(GONE)?,
            steps: meetings.steps(&id).map_err(words)?,
            turns: store.turns(&id).map_err(words)?,
            items: store.items(&id).map_err(words)?,
            guests: store.guests(&id).map_err(words)?,
            has_sound: store.has_sound(&id),
            sound_left: store.sound_left(&id),
        };
        let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
        let sign = sign(app, &id);
        let asks_again = meetings.asked.asks_again(&id, sign.is_some());
        if asks_again {
            // The page says when it is left, `meetings_go_on`.
            meetings.asked.shown_again(&id);
        }
        let mut page = page(&kept, &config, sign.as_deref());
        with_a_key(&mut page, &config, &|provider| {
            let keys = crate::settings::provider_keychain();
            hyperme_providers::any::key_ready(&config, provider, &keys)
        });
        Ok(MeetingPage {
            to_delete: meetings.asked.to_delete(&id),
            not_deleted: meetings.asked.not_deleted(&id, sign.is_some()),
            asks_again,
            ..page
        })
    }

    /// Stops the recording. With `asks`, for Stop and delete (R-21), nothing is done with the sound
    /// until the user answers, `meetings_delete` or `meetings_keep`, or leaves, `meetings_go_on`.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_stop(app: AppHandle, id: String, asks: bool) -> Result<(), String> {
        stop(&app, MeetingId(id), asks.then_some(Place::Page))
    }

    pub(super) fn stop<R: Runtime>(
        app: &AppHandle<R>,
        id: MeetingId,
        asks: Option<Place>,
    ) -> Result<(), String> {
        let meetings = app.try_state::<Meetings>().ok_or(OFF)?;
        // An update may have waited for this alone.
        let late = app.clone();
        let wrote = move || changed(&late);
        let close = || meetings.inbox.give_and_wait(Input::Stop(id.clone()));
        // The steps of one that closes with no question open begin as the recorder tells of it.
        let write = meetings.question(&id);
        let stopped = meetings.asked.stop(&id, asks, write, wrote, close);
        changed(app);
        stopped.map_err(words)
    }

    /// Keep was pressed: a question, or a Delete that is not done, is taken back, and the steps that
    /// waited run.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_keep(app: AppHandle, id: String) -> Result<(), String> {
        keep(&app, MeetingId(id))
    }

    pub(super) fn keep<R: Runtime>(app: &AppHandle<R>, id: MeetingId) -> Result<(), String> {
        let meetings = app.try_state::<Meetings>().ok_or(OFF)?;
        let freed = meetings.free(&id);
        changed(app);
        // Keep on a meeting that nothing held starts no step.
        if freed? {
            run_after(app, id);
        }
        Ok(())
    }

    /// The page was left with the question of Stop and delete open: the steps run as after any Stop.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_go_on(app: AppHandle, id: String) {
        go_on(&app, MeetingId(id), Place::Page);
    }

    /// The question was left in this place. The steps still wait while it is open in the other.
    pub(super) fn go_on<R: Runtime>(app: &AppHandle<R>, id: MeetingId, place: Place) {
        if let Some(meetings) = app.try_state::<Meetings>() {
            let take_back = |id: &MeetingId| meetings.take_back(id);
            meetings.asked.kept(&id, place, take_back);
        }
        changed(app);
        run_after(app, id);
    }

    /// The switch "Make the notes" of this meeting (R-55). `false` when nothing changed.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_switch_notes(app: AppHandle, id: String, on: bool) -> Result<bool, String> {
        let (store, id) = (open(&app)?, MeetingId(id));
        if on {
            let meeting = store.meeting(&id).map_err(words)?.ok_or(GONE)?;
            let config = crate::runtime::config(&app).map_err(|e| e.to_string())?;
            if !blocked(&meeting.start, &config).is_empty() {
                return Ok(false);
            }
        }
        store.set_by_itself(&id, Step::Notes, on).map_err(words)
    }

    /// Reads the sound again. Answers when it ended, with what came of the press.
    #[tauri::command]
    #[specta::specta]
    pub async fn meetings_read_again(app: AppHandle, id: String) -> Result<&'static str, String> {
        press(&app, MeetingId(id), Press::Read).await
    }

    /// Reads the sound again in another language, `es` or `en` (R-19); the notes follow if they run
    /// by themselves. `not_changed`, and nothing is read, while it is read or with no sound.
    #[tauri::command]
    #[specta::specta]
    pub async fn meetings_change_language(
        app: AppHandle,
        id: String,
        language: String,
    ) -> Result<&'static str, String> {
        let id = MeetingId(id);
        let language = Lang::from_code(&language).ok_or("HyperMe does not read this language.")?;
        // Before anything changes.
        runner(&app).ok_or(OFF)?;
        let changed = open(&app)?.set_language(&id, tag(language));
        if !changed.map_err(words)? {
            return Ok("not_changed");
        }
        press(&app, id, Press::Read).await
    }

    /// Make notes, pressed on the page of meeting `id` whose button named `named`. Answers when it
    /// ended, with what came of the press: `other_button` when that meeting's button names
    /// something else by now, and then nothing was sent; `kept_notes` when the new notes were no
    /// better, so those of before stay.
    #[tauri::command]
    #[specta::specta]
    pub async fn meetings_make_notes(
        app: AppHandle,
        id: String,
        named: NotesButton,
    ) -> Result<&'static str, String> {
        let id = MeetingId(id);
        let meeting = open(&app)?.meeting(&id).map_err(words)?.ok_or(GONE)?;
        let config = crate::runtime::config(&app).map_err(|e| e.to_string())?;
        match same_button(&meeting.start, &named, &config) {
            Some(button) => press(&app, id, Press::Notes(button)).await,
            None => Ok(said(Pressed::OtherButton)),
        }
    }

    /// Makes an open item of this meeting a to-do, with `title` as the user left it. `false`, and
    /// no to-do, when it no longer waits.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_accept(
        app: AppHandle,
        id: String,
        item: i64,
        title: String,
    ) -> Result<bool, String> {
        let store = open(&app)?;
        let (tasks, rules) = crate::tasks::state(&app)?;
        let items = store.items(&MeetingId(id)).map_err(words)?;
        let Some(item) = items.into_iter().find(|i| i.id == ItemId(item)) else {
            return Ok(false);
        };
        let now = UtcDateTime::now();
        let (today, _) = crate::tasks::today_of(&MacClock, &rules, now);
        let now_ms = (now - UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64;
        let task = to_do(&item, &title, today, now_ms)?;
        if store.accept(item.id, &task).map_err(words)?.is_none() {
            return Ok(false);
        }
        if let Err(e) = tasks.count(today, DayCounter::Captured, 1) {
            tracing::warn!("an accepted to-do was not counted: {e}");
        }
        // In place: Home may be where it was pressed, with something else being typed.
        crate::tasks::today_moved(&app);
        crate::tasks::plan_nudges(&app);
        Ok(true)
    }

    /// The user's own open items that wait, of the newest meeting first (R-36). None while Meetings is
    /// off.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_waiting(app: AppHandle) -> Result<Vec<MeetingWaiting>, String> {
        match store(&app) {
            Some(store) => Ok(waiting(&store.waiting_items().map_err(words)?)),
            None => Ok(Vec::new()),
        }
    }

    /// After an answer to an item: Home and the quick panel show those that wait.
    fn answered(app: &AppHandle, done: bool) -> bool {
        if done {
            changed(app);
        }
        done
    }

    /// Takes a line away; `meetings_put_back` undoes it. `false` when it no longer waits.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_remove(app: AppHandle, item: i64) -> Result<bool, String> {
        let done = open(&app)?.remove_item(ItemId(item)).map_err(words)?;
        Ok(answered(&app, done))
    }

    /// Undoes `meetings_remove`. `false` when the line was not removed.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_put_back(app: AppHandle, item: i64) -> Result<bool, String> {
        let done = open(&app)?.put_back(ItemId(item)).map_err(words)?;
        Ok(answered(&app, done))
    }

    /// Makes somebody else's item the user's own (R-38). `false` when it no longer waits.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_make_mine(app: AppHandle, item: i64) -> Result<bool, String> {
        let done = open(&app)?.make_mine(ItemId(item)).map_err(words)?;
        Ok(answered(&app, done))
    }

    /// Deletes a meeting with everything of it but the accepted to-dos (R-42); the page asks once
    /// before calling. `false` while it is still recorded: it is deleted when the recording stops,
    /// and nothing is done with it until then.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn meetings_delete(app: AppHandle, id: String) -> Result<bool, String> {
        delete(&app, MeetingId(id))
    }

    pub(super) fn delete(app: &AppHandle, id: MeetingId) -> Result<bool, String> {
        let meetings = app.try_state::<Meetings>().ok_or(OFF)?;
        let recorded = || sign(app, &id).is_some();
        let write = || meetings.write_delete(&id);
        let delete = || meetings.delete(&id);
        let deleted = meetings.asked.delete(&id, write, recorded, delete);
        changed(app);
        deleted.map_err(words)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::Path;

    use hyperme_core::config::DEFAULT_CONFIG;
    use hyperme_core::meeting::Why;
    use hyperme_core::meeting_notes::{Line, Quote};
    use hyperme_core::meeting_recorder::Ended;
    use hyperme_core::meeting_store::{
        ItemId, MeetingCleanup, PersonId, Service, StartedBy, TurnId, WordsFrom,
    };
    use time::macros::date;

    use super::*;

    const GROQ: &str = "https://api.groq.com/openai/v1";

    fn config(cleanup: &str, more: &str) -> Config {
        let text = format!("{DEFAULT_CONFIG}\n[meetings]\ncleanup = \"{cleanup}\"\n{more}");
        Config::parse(&text, Path::new("config.toml")).unwrap()
    }

    /// One of 30 minutes that was read, from 10:30 where it was held.
    fn meeting(cleanup: MeetingCleanup) -> Meeting {
        let started_ms = 1_766_655_000_000;
        Meeting {
            id: MeetingId("m1".into()),
            start: NewMeeting {
                started_ms,
                utc_offset_min: 60,
                started_by: StartedBy::Hand,
                language: "en-US".into(),
                cleanup,
                named: Some(Service {
                    provider: "groq".into(),
                    endpoint: GROQ.into(),
                }),
            },
            ended_ms: Some(started_ms + 30 * 60_000),
            title: None,
            sound: Sound::Kept,
            reading: Some(1),
            sides: vec![],
            gaps: vec![],
            not_read: None,
            tried: vec![],
            tried_language: None,
        }
    }

    /// #1502 AC-1, AC-3 (R-27, R-55): Settings names who gets the text of a meeting that starts now,
    /// and says that the notes run by themselves only when somebody may read with no press.
    #[test]
    fn settings_say_who_reads() {
        const LOCAL: &str = "[models.meeting_notes]\nprovider = \"local\"\nmodel = \"tiny\"\n";
        const NO_NOTES: &str = "make_notes = false";
        for (cleanup, more, says, by_itself) in [
            (
                "cloud",
                "",
                "After the call, the full text goes to Groq, which writes the notes.",
                true,
            ),
            (
                "cloud",
                NO_NOTES,
                "The full text goes to Groq only if you ask for the notes.",
                true,
            ),
            (
                "off",
                "",
                "No service gets the text unless you press Make notes. Then Groq does.",
                false,
            ),
            (
                "off",
                LOCAL,
                "No service gets the text unless you press Make notes. Then the one you press does: a server on this Mac, which may send it on, or Groq.",
                false,
            ),
            (
                "this-mac",
                "",
                "No server on this Mac is chosen, so nobody writes the notes.",
                false,
            ),
            (
                "this-mac",
                LOCAL,
                "After the call, the full text goes to a server on this Mac, which writes the notes. That server may send it on.",
                true,
            ),
            (
                "cloud",
                LOCAL,
                "After the call, the full text goes to a server on this Mac, which writes the notes. That server may send it on.",
                true,
            ),
        ] {
            let shown = settings(&config(cleanup, more), false, &|_| true);
            assert_eq!(shown.who_reads, says, "{cleanup}, {more}");
            assert_eq!(shown.by_itself, by_itself, "{cleanup}, {more}");
        }
    }

    /// #1578 AC-1 to AC-3: the Privacy page names the service that writes the notes, also when they
    /// are only made by a press, and none when they are off, made on this Mac, or there are no meetings.
    #[test]
    fn privacy_names_the_service_of_the_notes() {
        const LOCAL: &str = "[models.meeting_notes]\nprovider = \"local\"\nmodel = \"tiny\"\n";
        const CLAUDE: &str =
            "[models.meeting_notes]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n";
        for (cleanup, more, too_old, goes_to) in [
            ("cloud", "", false, "Groq"),
            ("cloud", "make_notes = false", false, "Groq"),
            ("cloud", CLAUDE, false, "Anthropic"),
            ("cloud", LOCAL, false, ""),
            ("this-mac", LOCAL, false, ""),
            ("this-mac", "", false, ""),
            ("off", "", false, ""),
            ("cloud", "", true, ""),
        ] {
            let shown = settings(&config(cleanup, more), too_old, &|_| true);
            assert_eq!(shown.notes_go_to, goes_to, "{cleanup}, {more}, {too_old}");
        }
    }

    /// AC-28 (R-46): each app that asks has its row, with the value in use, so that "Don't ask in …"
    /// can be taken back.
    #[test]
    fn settings_show_each_app_that_asks() {
        let shown = settings(&config("cloud", "ask_in_brave = false"), false, &|_| true).ask_in;
        let rows: Vec<_> = shown.iter().map(|row| (row.setting, row.on)).collect();
        assert_eq!(rows, [("ask_in_chrome", true), ("ask_in_brave", false)]);
        assert_eq!(shown[1].title, "Ask about calls in Brave");
    }

    /// #1502 AC-1 (R-55): every step that can be chosen has its row, with the value in use.
    #[test]
    fn settings_show_every_step_after() {
        for (more, on) in [("", true), ("make_notes = false", false)] {
            let shown = settings(&config("cloud", more), false, &|_| true).after;
            let rows: Vec<_> = shown.iter().map(|row| row.setting).collect();
            let steps: Vec<_> = AFTER.iter().map(|after| after.setting).collect();
            assert_eq!(rows, steps);
            assert_eq!(shown[0].on, on, "{more}");
        }
    }

    /// AC-38 (R-21): Delete was pressed and failed, perhaps while the sound is read. Its steps go on
    /// waiting, also when Home closes, so the text goes nowhere; a question left without an answer
    /// still lets them run.
    #[test]
    fn a_delete_that_fails_runs_no_step() {
        let (pressed, left) = (MeetingId("m1".into()), MeetingId("m2".into()));
        let asked = Asked::default();
        asked.ask(&pressed, Place::Page);
        asked.ask(&left, Place::Page);
        let error = Error {
            kind: ErrorKind::Device,
            message: "no".into(),
        };
        let delete = || {
            assert!(asked.waits(&pressed), "its steps wait while it is deleted");
            Err(error.clone())
        };
        let failed = asked.delete(&pressed, || Ok(()), || false, delete);
        assert_eq!(failed, Err(error.clone()));
        assert_eq!(asked.left(|_| Ok(())), HashSet::from([left.clone()]));
        assert!(asked.waits(&pressed) && !asked.waits(&left));
    }

    /// AC-38 (R-21): Keep after a Delete that failed, or that waits for the recorder, takes it back:
    /// nothing is left to delete at quit, and the meeting closes as any other. While what is written
    /// cannot be taken back, it stays to be deleted.
    #[test]
    fn a_keep_takes_the_delete_back() {
        let id = MeetingId("m1".into());
        for recorded in [false, true] {
            let asked = Asked::default();
            let error = Error {
                kind: ErrorKind::Device,
                message: "no".into(),
            };
            let written = Cell::new(false);
            let write = || {
                written.set(true);
                Ok(())
            };
            let _ = asked.delete(&id, write, || recorded, || Err(error.clone()));
            assert!(written.get());
            assert_eq!(asked.free(&id, || Err(error.clone())), Err(error.clone()));
            assert_eq!(asked.deletes(), std::slice::from_ref(&id));
            assert_eq!(asked.free(&id, || Ok(())), Ok(true));
            assert!(asked.deletes().is_empty());
            let closed = Told::Closed(Ended {
                meeting: Some(id.clone()),
                why: Why::Stopped,
            });
            let ran = asked.told(&[closed], false, |_| panic!("it was kept"));
            assert_eq!(ran, std::slice::from_ref(&id));
        }
    }

    /// AC-38 (R-21): Keep comes as a deletion is about to start, of the page or of the recorder's end
    /// with two to delete. What was kept is not deleted, and what is deleted was not kept.
    #[test]
    fn a_keep_and_a_deletion_take_turns() {
        let asked = Asked::default();
        let [one, two] = ["m1", "m2"].map(|id| MeetingId(id.into()));
        let kept = || {
            assert_eq!(asked.free(&one, || Ok(())), Ok(true));
            false
        };
        let pressed = asked.delete(&one, || Ok(()), kept, || panic!("it was kept"));
        assert_eq!(pressed, Ok(false));
        assert!(!asked.waits(&one));

        for id in [&one, &two] {
            let held = asked.delete(id, || Ok(()), || true, || panic!("it is recorded"));
            assert_eq!(held, Ok(false));
        }
        let (deleted, keep) = (Mutex::new(vec![]), Mutex::new(None));
        let (asked, answer) = (&asked, &keep);
        std::thread::scope(|scope| {
            let delete = |id: &MeetingId| {
                deleted.lock().unwrap().push(id.clone());
                if deleted.lock().unwrap().len() == 1 {
                    let other = if *id == one { two.clone() } else { one.clone() };
                    scope.spawn(move || {
                        let freed = asked.free(&other, || Ok(()));
                        *answer.lock().unwrap() = Some(freed);
                    });
                    // Time for a Keep that does not wait its turn.
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Ok(())
            };
            asked.told(&[], true, delete);
        });
        let kept = keep.into_inner().unwrap().expect("Keep answered") == Ok(true);
        let deleted = deleted.into_inner().unwrap();
        assert_eq!(deleted.len(), if kept { 1 } else { 2 });
        // Too late: nothing was there to keep.
        assert_eq!(asked.free(&deleted[0], || Ok(())), Ok(false));
    }

    /// AC-38 (R-21): a Delete that could not be written down is an error, also while it is recorded,
    /// and the page says so. A quit writes that one again, and no other.
    #[test]
    fn a_delete_not_written_down_says_so() {
        let asked = Asked::default();
        let [written, not] = ["m1", "m2"].map(|id| MeetingId(id.into()));
        let error = Error {
            kind: ErrorKind::Device,
            message: "no".into(),
        };
        let waits = asked.delete(&written, || Ok(()), || true, || panic!("it is recorded"));
        assert_eq!(waits, Ok(false));
        let write = || Err(error.clone());
        let failed = asked.delete(&not, write, || true, || panic!("it is recorded"));
        assert_eq!(failed, Err(error));
        assert!(asked.to_delete(&not) && asked.not_deleted(&not, true));
        assert!(!asked.not_deleted(&written, true) && asked.not_deleted(&written, false));
        let again = Mutex::new(vec![]);
        asked.write_down(
            |_| panic!("no question is open"),
            |id| again.lock().unwrap().push(id.clone()),
        );
        assert_eq!(again.into_inner().unwrap(), [not]);
    }

    /// AC-38 (R-21): Delete while the recorder hangs. The page is left and Home closes, and then the
    /// recorder closes the meeting, or dies: it is deleted without another question, and no step of
    /// it runs. Another one that is recorded is left alone.
    #[test]
    fn a_delete_waits_for_the_recorder() {
        let [id, other] = ["m1", "m2"].map(|id| MeetingId(id.into()));
        let closed = |id: &MeetingId| {
            Told::Closed(Ended {
                meeting: Some(id.clone()),
                why: Why::Stopped,
            })
        };
        for dies in [false, true] {
            let asked = Asked::default();
            let deleted = Mutex::new(vec![]);
            let delete = |id: &MeetingId| {
                deleted.lock().unwrap().push(id.clone());
                Ok(())
            };
            asked.ask(&id, Place::Page);
            let pressed = asked.delete(&id, || Ok(()), || true, || delete(&id));
            assert_eq!(pressed, Ok(false));
            asked.kept(&id, Place::Page, |_| Ok(()));
            assert!(asked.left(|_| Ok(())).is_empty());
            assert!(asked.waits(&id));
            let ran = asked.told(&[closed(&other)], false, delete);
            assert_eq!(ran, std::slice::from_ref(&other));
            assert!(deleted.lock().unwrap().is_empty());

            let told = if dies { vec![] } else { vec![closed(&id)] };
            assert!(asked.told(&told, dies, delete).is_empty());
            assert_eq!(*deleted.lock().unwrap(), std::slice::from_ref(&id));
            assert!(!asked.waits(&id));
        }
    }

    /// AC-38 (R-21): the steps of a meeting that closes run, however it closed, but not while the
    /// question of Stop and delete is open, from the page or from the sign.
    #[test]
    fn a_closed_meeting_runs_unless_it_is_asked_about() {
        let [stopped, page, sign] = ["m1", "m2", "m3"].map(|id| MeetingId(id.into()));
        let closed = |id: &MeetingId| {
            Told::Closed(Ended {
                meeting: Some(id.clone()),
                why: Why::Stopped,
            })
        };
        let asked = Asked::default();
        asked.ask(&page, Place::Page);
        assert_eq!(asked.to_run(&[closed(&stopped)]), [stopped]);
        assert!(asked.to_run(&[closed(&page)]).is_empty());
        let told = [closed(&sign), Told::AskDelete(sign.clone())];
        assert!(asked.to_run(&told).is_empty());
        assert_eq!(asked.left(|_| Ok(())), HashSet::from([page, sign]));
    }

    /// AC-38 (R-21): the sign asks for as long as the page does. Not once somebody answered in one
    /// of the two or left it, nor while a Delete waits for the recorder, but again when it failed.
    #[test]
    fn the_question_is_one_wherever_it_is_answered() {
        let id = MeetingId("m1".into());
        let asked = Asked::default();
        assert!(!asked.asks(&id, true));
        asked.ask(&id, Place::Sign);
        assert!(asked.asks(&id, true) && asked.asks(&id, false));
        asked.kept(&id, Place::Sign, |_| Ok(()));
        assert!(!asked.asks(&id, false));

        asked.ask(&id, Place::Sign);
        assert_eq!(asked.delete(&id, || Ok(()), || true, || Ok(())), Ok(false));
        assert!(!asked.asks(&id, true));
        assert!(asked.asks(&id, false));
    }

    /// AC-8 (R-17), AC-17: a question holds an update while it is on a screen, or not written down.
    /// One of the last run does only while its page is open, or it would for ever, and leaving that
    /// page is no answer. One that was answered does not, nor a Delete.
    #[test]
    fn a_question_on_a_screen_or_not_written_down_holds_an_update() {
        let [last, both, not, deleted] = ["m0", "m1", "m2", "m3"].map(|id| MeetingId(id.into()));
        let no = Error {
            kind: ErrorKind::Device,
            message: "no".into(),
        };
        let asked = Asked::again(vec![last.clone()]);
        assert!(!asked.question_holds_update(), "nobody is looking at it");
        for closed in [true, false] {
            asked.shown_again(&last);
            assert!(asked.question_holds_update());
            if closed {
                assert!(asked.left(|_| panic!("nobody answered")).is_empty());
            } else {
                asked.kept(&both, Place::Page, |_| panic!("nobody answered"));
                assert!(asked.question_holds_update(), "another page was left");
                asked.kept(&last, Place::Page, |_| panic!("nobody answered"));
            }
            assert!(asked.asks_again(&last, false) && !asked.question_holds_update());
        }

        asked.ask(&both, Place::Page);
        asked.ask(&both, Place::Sign);
        asked.write_question(&both, || Ok(()));
        assert!(asked.question_holds_update(), "it is on the page");
        asked.kept(&both, Place::Page, |_| panic!("the sign still asks"));
        assert!(asked.question_holds_update(), "it is on the sign");
        asked.kept(&both, Place::Sign, |_| Err(no.clone()));
        assert!(asked.waits(&both) && !asked.question_holds_update());

        asked.ask(&deleted, Place::Sign);
        assert!(asked.question_holds_update());
        let held = asked.delete(&deleted, || Err(no.clone()), || true, || Ok(()));
        assert!(held.is_err() && asked.to_delete(&deleted));
        assert!(!asked.question_holds_update());

        asked.ask(&not, Place::Page);
        assert!(asked.left(|_| Err(no.clone())).is_empty());
        assert!(asked.question_holds_update(), "it is not written down");
        assert_eq!(asked.free(&not, || Ok(())), Ok(true));
        assert!(!asked.question_holds_update());
    }

    /// AC-8 (R-17), AC-17: the question is written late, after the Stop came back. Whoever waited for
    /// that is told, and only once it is written.
    #[test]
    fn a_late_write_is_told_once_it_is_done() {
        let id = MeetingId("m1".into());
        let asked = Asked::default();
        let deleting = asked.writing();
        let (tells, told) = mpsc::channel();
        let seen = asked.clone();
        let wrote = move || tells.send(seen.not_written().len()).unwrap();
        let place = Some(Place::Page);
        let stopped = asked.stop(&id, place, || Ok(()), wrote, || Ok(()));
        assert_eq!(stopped, Ok(()));
        assert_eq!(asked.not_written().len(), 1);
        assert!(told.try_recv().is_err());

        drop(deleting);
        assert_eq!(told.recv_timeout(LONG), Ok(0));
    }

    /// #1429, AC-17: the question is still being written down, since the rebuild holds the store. The
    /// answer waits for that, on a worker of the runtime as every command, and holds nothing else up.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_answer_that_waits_for_the_question_holds_nothing_up() {
        let id = MeetingId("m1".into());
        let asked = Asked::default();
        let (holds, held) = mpsc::channel();
        let (keep, let_go) = mpsc::channel::<()>();
        let write = move || {
            holds.send(()).unwrap();
            let _ = let_go.recv();
            Ok(())
        };
        let place = Some(Place::Page);
        let stopped = asked.stop_within(Duration::ZERO, &id, place, write, || {}, || Ok(()));
        assert_eq!(stopped, Ok(()));
        held.recv().unwrap();
        let (answers, answered) = mpsc::channel();
        let in_time = crate::tasks::store_wait_tests::a_timer_ends_while(keep, move || {
            answers.send(asked.free(&id, || Ok(()))).unwrap();
        });
        assert!(
            in_time,
            "the timer ended while the question was being written"
        );
        assert_eq!(answered.recv_timeout(LONG), Ok(Ok(true)));
    }

    /// AC-38 (R-21): somebody objected, and Stop and delete was pressed on the sign. Home closes, or
    /// that meeting's page is left, and the question is still open: no step may send the text. Asked
    /// in both places it is open until it was left in both, and one answer is enough for the two.
    #[test]
    fn a_question_is_left_only_where_it_was_asked() {
        let id = MeetingId("m1".into());
        let asked = Asked::default();
        asked.ask(&id, Place::Sign);
        assert!(asked.left(|_| Ok(())).is_empty());
        asked.kept(&id, Place::Page, |_| Ok(()));
        assert!(asked.waits(&id));

        asked.ask(&id, Place::Page);
        asked.kept(&id, Place::Sign, |_| Ok(()));
        assert!(asked.waits(&id));
        assert_eq!(asked.left(|_| Ok(())), HashSet::from([id.clone()]));
        assert!(!asked.waits(&id));

        asked.ask(&id, Place::Sign);
        asked.ask(&id, Place::Page);
        assert_eq!(asked.free(&id, || Ok(())), Ok(true));
        assert!(!asked.waits(&id));
    }

    /// AC-38 (R-21): Stop and delete that the recorder did not answer in time keeps its question
    /// open, so when the recorder closes the meeting after all nothing is read or sent.
    #[test]
    fn a_stop_that_comes_late_still_asks() {
        let id = MeetingId("m1".into());
        let asked = Asked::default();
        let late = Error {
            kind: ErrorKind::Device,
            message: "late".into(),
        };
        let stopped = asked.stop(
            &id,
            Some(Place::Sign),
            || Ok(()),
            || {},
            || Err(late.clone()),
        );
        assert_eq!(stopped, Err(late));
        let closed = Told::Closed(Ended {
            meeting: Some(id.clone()),
            why: Why::Stopped,
        });
        assert!(asked.to_run(&[closed]).is_empty());
    }

    /// AC-17 (R-21): the question is written down before the recording closes, so no crash finds the
    /// meeting closed with nothing said of it. A plain Stop writes nothing.
    #[test]
    fn the_question_is_written_before_the_close() {
        let id = MeetingId("m1".into());
        let (did, order) = mpsc::channel();
        let asked = Asked::default();
        for place in [None, Some(Place::Page)] {
            let (written, closed) = (did.clone(), did.clone());
            let write = move || {
                written.send("written").unwrap();
                Ok(())
            };
            let close = || {
                closed.send("closed").unwrap();
                Ok(())
            };
            let stopped = asked.stop_within(LONG, &id, place, write, || {}, close);
            assert_eq!(stopped, Ok(()));
        }
        let did: Vec<_> = order.try_iter().collect();
        assert_eq!(did, ["closed", "written", "closed"]);
    }

    /// Longer than any write here takes, on a slow machine too.
    const LONG: Duration = Duration::from_secs(60);

    /// AC-17 (R-21): somebody objected while another meeting is being deleted, which holds what is
    /// written down. The streams close all the same, and the question is written once it can be.
    #[test]
    fn a_stop_does_not_wait_for_another_deletion() {
        let id = MeetingId("m1".into());
        let asked = Asked::default();
        let deleting = asked.writing();
        let (closes, closed) = mpsc::channel();
        let (writes, wrote) = mpsc::channel();
        let (stopper, of) = (asked.clone(), id.clone());
        std::thread::spawn(move || {
            let write = move || {
                writes.send(()).unwrap();
                Ok(())
            };
            let close = || {
                closes.send(()).unwrap();
                Ok(())
            };
            stopper.stop(&of, Some(Place::Page), write, || {}, close)
        });
        let closed = closed.recv_timeout(LONG);
        assert_eq!(closed, Ok(()), "it is still recorded");
        assert!(wrote.try_recv().is_err());
        assert!(asked.waits(&id));
        assert_eq!(asked.not_written().len(), 1, "a quit now would try it");

        drop(deleting);
        assert_eq!(wrote.recv_timeout(LONG), Ok(()));
        // Its turn is over once this one comes.
        drop(asked.writing());
        assert!(asked.not_written().is_empty());
    }

    /// AC-17 (R-21): the disk hangs in the middle of writing the question. The streams close
    /// meanwhile, and a Keep pressed then leaves no mark when the write ends at last.
    #[test]
    fn a_keep_during_a_late_write_leaves_no_mark() {
        let id = MeetingId("m1".into());
        let asked = Asked::default();
        let mark = Arc::new(Mutex::new(false));
        let (begins, begun) = mpsc::channel();
        let (goes_on, hangs) = mpsc::channel::<()>();
        let late = mark.clone();
        let write = move || {
            begins.send(()).unwrap();
            let _ = hangs.recv_timeout(LONG);
            *late.lock().unwrap() = true;
            Ok(())
        };
        let close = || {
            assert!(!*mark.lock().unwrap(), "it waited for the disk");
            Ok(())
        };
        let stopped = asked.stop(&id, Some(Place::Page), write, || {}, close);
        assert_eq!(stopped, Ok(()));
        assert_eq!(begun.recv_timeout(LONG), Ok(()));
        std::thread::scope(|scope| {
            let keep = scope.spawn(|| {
                asked.free(&id, || {
                    *mark.lock().unwrap() = false;
                    Ok(())
                })
            });
            goes_on.send(()).unwrap();
            assert_eq!(keep.join().unwrap(), Ok(true));
        });
        assert!(!*mark.lock().unwrap() && !asked.waits(&id));
    }

    /// AC-17 (R-21): the page is left, and the sign asks while the mark is taken back. The question
    /// stays open, and it is written down again.
    #[test]
    fn a_question_asked_while_it_is_taken_back_is_written_again() {
        let id = MeetingId("m1".into());
        let asked = Asked::default();
        asked.ask(&id, Place::Page);
        asked.write_question(&id, || Ok(()));
        let left = asked.left(|id| {
            asked.ask(id, Place::Sign);
            Ok(())
        });
        assert!(left.is_empty() && asked.waits(&id));
        let again = Cell::new(false);
        asked.write_question(&id, || {
            again.set(true);
            Ok(())
        });
        assert!(again.get());
    }

    /// AC-17 (R-21): a write whose turn comes after the answer writes nothing: not after Keep, nor a
    /// page that was left, nor Delete. Nor when the question asked since is written already.
    #[test]
    fn a_write_after_the_answer_does_nothing() {
        let id = MeetingId("m1".into());
        let answers: [fn(&Asked, &MeetingId); 4] = [
            |asked, id| assert_eq!(asked.free(id, || Ok(())), Ok(true)),
            |asked, id| asked.kept(id, Place::Page, |_| Ok(())),
            |asked, id| {
                let held = asked.delete(id, || Ok(()), || true, || Ok(()));
                assert_eq!(held, Ok(false));
            },
            |asked, id| {
                assert_eq!(asked.free(id, || Ok(())), Ok(true));
                asked.ask(id, Place::Page);
                asked.write_question(id, || Ok(()));
            },
        ];
        for answer in answers {
            let asked = Asked::default();
            asked.ask(&id, Place::Page);
            answer(&asked, &id);
            asked.write_question(&id, || panic!("it was answered"));
            assert!(asked.not_written().is_empty());
        }
    }

    /// AC-17 (R-21): a question that could not be written down closes the recording all the same and
    /// holds the steps, and a quit writes it. One that was written is not written again.
    #[test]
    fn a_question_not_written_down_still_waits() {
        let [written, not] = ["m1", "m2"].map(|id| MeetingId(id.into()));
        let asked = Asked::default();
        let error = Error {
            kind: ErrorKind::Device,
            message: "no".into(),
        };
        let closed = Cell::new(false);
        let close = || {
            closed.set(true);
            Ok(())
        };
        let place = Some(Place::Page);
        assert_eq!(
            asked.stop_within(LONG, &written, place, || Ok(()), || {}, || Ok(())),
            Ok(())
        );
        assert_eq!(
            asked.stop_within(LONG, &not, place, || Err(error), || {}, close),
            Ok(())
        );
        assert!(closed.get() && asked.waits(&not));
        let again = Mutex::new(vec![]);
        asked.write_down(
            |id| again.lock().unwrap().push(id.clone()),
            |_| panic!("nothing is to be deleted"),
        );
        assert_eq!(again.into_inner().unwrap(), [not]);
    }

    /// AC-17 (R-21): a question that the last run left open is open again: its page asks it, and
    /// leaving the page or closing Home is no answer to it. Keep is.
    #[test]
    fn a_question_of_the_last_run_needs_an_answer() {
        let id = MeetingId("m1".into());
        let asked = Asked::again(vec![id.clone()]);
        assert!(asked.waits(&id) && asked.asks_again(&id, false));
        asked.kept(&id, Place::Page, |_| panic!("nobody answered"));
        assert!(asked.left(|_| panic!("nobody answered")).is_empty());
        assert!(asked.waits(&id) && asked.asks_again(&id, false));
        assert_eq!(asked.free(&id, || Ok(())), Ok(true));
        assert!(!asked.waits(&id) && !asked.asks_again(&id, false));
    }

    /// AC-17 (R-21): a Keep, or a page that is left, that cannot take back what is written lets no
    /// step run, or the next launch would ask of what was sent. The page asks again.
    #[test]
    fn a_question_not_taken_back_is_asked_again() {
        let id = MeetingId("m1".into());
        let error = Error {
            kind: ErrorKind::Device,
            message: "no".into(),
        };
        for pressed in [true, false] {
            let asked = Asked::default();
            asked.ask(&id, Place::Page);
            assert!(!asked.asks_again(&id, false), "it is on the screen");
            if pressed {
                assert_eq!(asked.free(&id, || Err(error.clone())), Err(error.clone()));
            } else {
                assert!(asked.left(|_| Err(error.clone())).is_empty());
            }
            assert!(asked.waits(&id) && asked.asks_again(&id, false));
        }
    }

    /// AC-19: between Stop and the start of the reading the page shows it as being read, so it is
    /// not offered; one that failed or ended stays as it is.
    #[test]
    fn a_reading_about_to_begin_shows_as_running() {
        for (before, shows) in [
            (StepState::Waiting, StepState::Running),
            (StepState::Failed, StepState::Failed),
            (StepState::Done, StepState::Done),
        ] {
            let waiting = step_line(Step::Notes, StepState::Waiting, true);
            let mut steps = vec![step_line(Step::Read, before, true), waiting.clone()];
            as_begun(&mut steps);
            assert_eq!(steps, [step_line(Step::Read, shows, true), waiting]);
        }
    }

    fn step_line(step: Step, state: StepState, by_itself: bool) -> StepLine {
        StepLine {
            step,
            state,
            service: String::new(),
            model: String::new(),
            from_older_words: false,
            left_out: 0,
            by_itself,
        }
    }

    fn kept(meeting: Meeting, steps: Vec<StepLine>) -> Kept {
        Kept {
            meeting,
            steps,
            turns: vec![],
            items: vec![],
            guests: vec![],
            has_sound: true,
            sound_left: true,
        }
    }

    fn open_item(owner: Owner, state: ItemState, due: Option<Date>) -> Item {
        let turn = Turn {
            id: TurnId(7),
            side: TurnSide::Them,
            start_ms: 65_000,
            end_ms: 70_000,
            raw: "I will not send the plan.".into(),
            cleaned: None,
            corrected: None,
            erased: false,
        };
        Item {
            id: ItemId(3),
            meeting: MeetingId("m1".into()),
            state,
            line: Line {
                kind: Kind::Open,
                text: "Send the plan".into(),
                owner,
                due_said: due.map(|_| "Friday".into()),
                due,
                quotes: vec![Quote {
                    turn: TurnId(7),
                    words: Some("send the plan".into()),
                    from: WordsFrom::Raw,
                }],
            },
            turns: vec![turn],
        }
    }

    /// AC-19: the state in the list is that of the step it is at; one with no end that nobody
    /// records was cut.
    #[test]
    fn the_list_says_where_each_meeting_stands() {
        use StepState::{CutOff, Done, Empty, Failed, Running, Waiting};
        let mut unread = meeting(MeetingCleanup::Cloud);
        unread.reading = None;
        for (state, said) in [
            (Waiting, "to_read"),
            (Running, "reading"),
            (Empty, "no_words"),
            (Failed, "read_failed"),
            (CutOff, "read_failed"),
        ] {
            let steps = [step_line(Step::Read, state, true)];
            assert_eq!(listed(&unread, &steps, false).state, said, "{state:?}");
        }
        let read = meeting(MeetingCleanup::Cloud);
        for (state, said) in [
            (Waiting, "text"),
            (Running, "making_notes"),
            (Done, "notes"),
            (Empty, "nothing_found"),
            (Failed, "notes_failed"),
            (StepState::TooLong, "notes_failed"),
            (StepState::Unmended, "notes"),
        ] {
            let steps = [
                step_line(Step::Read, Done, true),
                step_line(Step::Notes, state, true),
            ];
            assert_eq!(listed(&read, &steps, false).state, said, "{state:?}");
        }
        let mut open = read;
        open.ended_ms = None;
        assert_eq!(listed(&open, &[], true).state, "recording");
        let cut = listed(&open, &[], false);
        assert_eq!((cut.state, cut.lasted), ("cut", 0));
        assert_eq!(cut.title, "Call, 10:30");
    }

    /// AC-21: a press sends the text of its own meeting only to what its button named. The button
    /// of one meeting does nothing for another that may not be read outside, nor after a change of
    /// model, address or setting.
    #[test]
    fn a_press_is_for_its_meeting_and_what_it_named() {
        let outside = meeting(MeetingCleanup::Off).start;
        let here_only = meeting(MeetingCleanup::ThisMac).start;
        let off = config("off", "");
        let MayRead::IfPressed(button) = who_may_read(&outside, &off, false) else {
            panic!("it waits for the press")
        };
        let named = NotesButton::of(&button, &outside, &off);
        assert_eq!(
            (named.provider.as_str(), named.on_this_mac),
            ("groq", false)
        );
        assert_eq!(same_button(&outside, &named, &off), Some(button));
        assert_eq!(same_button(&here_only, &named, &off), None);

        let notes = |model: &str, more: &str| {
            format!("[models.meeting_notes]\nprovider = \"groq\"\nmodel = \"{model}\"\n{more}")
        };
        let model = config("off", &notes("another", ""));
        let proxy = "endpoint = \"https://proxy.example/v1\"\n";
        let only_notes = config("off", &notes(&named.model, proxy));
        let mut moved = only_notes.clone();
        let there = moved.models["meeting_notes"].clone();
        moved.models.insert("default".into(), there);
        for now in [model, moved, config("this-mac", "")] {
            assert_eq!(same_button(&outside, &named, &now), None);
        }
        // 1618: only the notes moved, and the other tasks still use the address that it named. The
        // press goes there, and never to the new one.
        let pressed = same_button(&outside, &named, &only_notes).unwrap();
        assert_eq!(
            pressed.names().endpoint,
            off.task(Task::MeetingNotes).endpoint
        );
        assert_eq!(pressed.names().model, named.model);
    }

    const CLAUDE: &str =
        "[models.commands]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n";

    /// 1618 AC-1, AC-2: the page offers the other service when it has its key, and says when the card
    /// had named another one. A press that names it is for it alone.
    #[test]
    fn the_other_service_has_a_button_with_its_key() {
        let config = config("off", CLAUDE);
        let read = vec![step_line(Step::Read, StepState::Done, true)];
        let call = kept(meeting(MeetingCleanup::Cloud), read);
        let mut shown = page(&call, &config, None);
        let names = |p: &MeetingPage| p.button.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&shown), ["Groq", "Anthropic"]);
        assert_eq!(shown.button[0].card_named, "");
        assert_eq!(shown.button[1].card_named, "Groq");
        let pressed = same_button(&call.meeting.start, &shown.button[1], &config).unwrap();
        assert_eq!(pressed.names().provider, "anthropic");
        with_a_key(&mut shown, &config, &|provider| provider == "anthropic");
        assert_eq!(names(&shown), ["Groq", "Anthropic"]);
        with_a_key(&mut shown, &config, &|_| false);
        assert_eq!(names(&shown), ["Groq"]);
    }

    /// 1618 AC-3, AC-4: the service that said that the text is too long is not offered it again, and
    /// with no other there is no button. Notes of older words that are still there change nothing.
    #[test]
    fn a_service_that_found_it_too_long_is_not_offered_again() {
        for (more, older, offered) in [
            ("", false, &[][..]),
            (CLAUDE, false, &["Anthropic"]),
            (CLAUDE, true, &["Anthropic"]),
        ] {
            let config = config("off", more);
            let groq = config.task(Task::MeetingNotes);
            let read = step_line(Step::Read, StepState::Done, true);
            let notes = StepLine {
                service: groq.provider,
                model: groq.model,
                from_older_words: older,
                ..step_line(Step::Notes, StepState::TooLong, false)
            };
            let call = kept(meeting(MeetingCleanup::Off), vec![read, notes]);
            let shown = page(&call, &config, None);
            let names: Vec<_> = shown.button.iter().map(|b| b.name.as_str()).collect();
            assert_eq!(names, offered);
            assert_eq!((shown.steps[1].state, shown.no_server), ("too_long", false));
        }
    }

    /// R-33: notes whose second request failed say so, and can be made again, by the same service too.
    #[test]
    fn notes_not_mended_can_be_made_again() {
        let config = config("off", CLAUDE);
        let groq = config.task(Task::MeetingNotes);
        let read = step_line(Step::Read, StepState::Done, true);
        let notes = StepLine {
            service: groq.provider,
            model: groq.model,
            left_out: 1,
            ..step_line(Step::Notes, StepState::Unmended, false)
        };
        let call = kept(meeting(MeetingCleanup::Off), vec![read, notes]);
        let shown = page(&call, &config, None);
        let names: Vec<_> = shown.button.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Groq", "Anthropic"]);
        let notes = &shown.steps[1];
        assert_eq!((notes.state, notes.left_out), ("unmended", 1));
    }

    /// 1618 AC-6: with more than one service to press, Settings names those that can be used.
    #[test]
    fn settings_name_every_service_to_press() {
        let off = config("off", CLAUDE);
        // The notes are not made by themselves, so there is a button here too.
        let cloud = config("cloud", &format!("make_notes = false\n{CLAUDE}"));
        for (config, ready, says) in [
            (
                &off,
                true,
                "Then the one you press does: Groq, or Anthropic.",
            ),
            (&off, false, "Then Groq does."),
            (
                &cloud,
                true,
                "You can press another one instead: Anthropic.",
            ),
            (
                &cloud,
                false,
                "The full text goes to Groq only if you ask for the notes.",
            ),
        ] {
            let shown = settings(config, false, &|_| ready).who_reads;
            assert!(shown.ends_with(says), "{shown}");
        }
        let by_itself = config("cloud", CLAUDE);
        let shown = settings(&by_itself, false, &|_| panic!("no key is asked for")).who_reads;
        assert!(!shown.contains("Anthropic"), "{shown}");
    }

    /// AC-38: the button is there when the notes did not run by themselves or failed, and not while
    /// they run, are about to, or are made. Without a server on this Mac the page says so.
    #[test]
    fn the_button_shows_when_the_notes_wait_for_a_press() {
        use StepState::{Done, Failed, Running, Waiting};
        let read = step_line(Step::Read, Done, true);
        let cloud = config("cloud", "");
        for (notes, shows) in [
            (None, true),
            (Some((Waiting, true)), false),
            (Some((Waiting, false)), true),
            (Some((Running, false)), false),
            (Some((Done, true)), false),
            (Some((Failed, false)), true),
        ] {
            let mut steps = vec![read.clone()];
            steps.extend(notes.map(|(state, itself)| step_line(Step::Notes, state, itself)));
            let shown = page(&kept(meeting(MeetingCleanup::Cloud), steps), &cloud, None);
            assert_eq!(!shown.button.is_empty(), shows, "{notes:?}");
        }
        let here_only = kept(meeting(MeetingCleanup::ThisMac), vec![read]);
        let shown = page(&here_only, &cloud, None);
        assert_eq!((shown.button, shown.no_server), (vec![], true));
        assert_eq!(shown.switch_blocked, "no_server");
    }

    /// AC-19: the page is told what the reading had on each side.
    #[test]
    fn each_side_says_what_it_had() {
        for (had, key) in [
            (Had::Words, "words"),
            (Had::Silence, "silence"),
            (Had::SoundNoWords, "sound_no_words"),
            (Had::NoFile, "no_file"),
        ] {
            let mut read = meeting(MeetingCleanup::Cloud);
            let side = TurnSide::Them;
            read.sides = vec![ReadSide { side, had }];
            let shown = page(&kept(read, vec![]), &config("cloud", ""), None);
            assert_eq!(
                shown.sides,
                [MeetingSide {
                    side: "them",
                    had: key
                }]
            );
        }
    }

    /// 1356: only sound that never became text is said to stay until the user deletes it. Once
    /// there is a reading the limit he set deletes it, also when the last try failed.
    #[test]
    fn only_sound_never_read_stays_for_ever() {
        use hyperme_core::meeting_keep::{KeepSound, is_due};
        let failed = [step_line(Step::Read, StepState::Failed, true)];
        for reading in [None, Some(1)] {
            let read = Meeting {
                reading,
                ..meeting(MeetingCleanup::Cloud)
            };
            let deleted = is_due(&read, &failed, KeepSound::ThirtyDays, i64::MAX);
            let shown = page(&kept(read, failed.to_vec()), &config("cloud", ""), None);
            assert_eq!(shown.never_read, !deleted, "{reading:?}");
        }
    }

    /// AC-19 (R-30, R-42): when the reading failed, the page gets what that try found on each side,
    /// apart from the sides of a text there was before. A long call with no sound, or one closed
    /// after a crash whose length nobody knows, is not offered for deletion.
    #[test]
    fn a_failed_reading_shows_what_each_side_had() {
        let failed = vec![step_line(Step::Read, StepState::Failed, true)];
        let both = |me: Had, them: Had| {
            [(TurnSide::Me, me), (TurnSide::Them, them)].map(|(side, had)| ReadSide { side, had })
        };
        for (lasted, worthless) in [(3_600_000, ""), (0, ""), (19_999, "short")] {
            let mut call = meeting(MeetingCleanup::Cloud);
            call.ended_ms = Some(call.start.started_ms + lasted);
            call.reading = None;
            call.not_read = Some("no sound".into());
            call.tried = both(Had::NoFile, Had::SoundNoWords).to_vec();
            let shown = page(&kept(call, failed.clone()), &config("cloud", ""), None);
            let tried: Vec<_> = shown.tried.iter().map(|s| (s.side, s.had)).collect();
            assert_eq!(tried, [("me", "no_file"), ("them", "sound_no_words")]);
            assert!(shown.sides.is_empty() && shown.not_read);
            assert_eq!(shown.state, "read_failed");
            assert_eq!(shown.worthless, worthless, "{lasted} ms");
        }

        let mut again = meeting(MeetingCleanup::Cloud);
        again.sides = both(Had::Words, Had::Words).to_vec();
        again.tried = both(Had::SoundNoWords, Had::Silence).to_vec();
        again.tried_language = Some("es-ES".into());
        let shown = page(&kept(again, failed), &config("cloud", ""), None);
        assert!(shown.sides.iter().all(|s| s.had == "words"));
        assert_eq!(shown.tried[0].had, "sound_no_words");
        assert_eq!((shown.tried_in, shown.language), ("es", "en"));
        assert_eq!(shown.worthless, "");
    }

    /// AC-19 (R-30): the page is told that there is sound only when a file of it is there and it
    /// was not deleted. 1356 AC-1: and that some is left when it should have been.
    #[test]
    fn the_page_knows_whether_there_is_sound() {
        for (sound, file, folder, there, left) in [
            (Sound::Kept, true, true, true, false),
            (Sound::Kept, false, true, false, false),
            (Sound::Gone, true, true, false, true),
            // Its files cannot be looked at.
            (Sound::Gone, false, true, false, true),
            (Sound::Gone, false, false, false, false),
        ] {
            let mut call = kept(meeting(MeetingCleanup::Cloud), vec![]);
            call.meeting.sound = sound;
            (call.has_sound, call.sound_left) = (file, folder);
            let shown = page(&call, &config("cloud", ""), None);
            assert_eq!((shown.has_sound, shown.sound_left), (there, left));
            assert_eq!(shown.sound_gone, sound == Sound::Gone);
        }
    }

    /// AC-19 (R-49): the list says how long a meeting lasted, in seconds.
    #[test]
    fn the_list_says_how_long_it_lasted() {
        let call = meeting(MeetingCleanup::Cloud);
        assert_eq!(listed(&call, &[], false).lasted, 30 * 60);
    }

    /// AC-19 (R-25): a text that is there stays in sight when a later reading of it fails or is cut
    /// off, and its notes can still be made. With no text there is nothing to make them from.
    #[test]
    fn a_later_reading_that_fails_leaves_the_text() {
        let cloud = config("cloud", "");
        for (state, reading, says, offered) in [
            (StepState::Failed, Some(1), "text", true),
            (StepState::CutOff, Some(1), "text", true),
            (StepState::Failed, None, "read_failed", false),
            (StepState::Waiting, None, "to_read", false),
        ] {
            let call = Meeting {
                reading,
                ..meeting(MeetingCleanup::Cloud)
            };
            let steps = vec![step_line(Step::Read, state, true)];
            let shown = page(&kept(call, steps), &cloud, None);
            assert_eq!(shown.state, says, "{state:?}, {reading:?}");
            assert_eq!(!shown.button.is_empty(), offered, "{state:?}, {reading:?}");
        }
    }

    /// AC-17 (R-42): a meeting with no words is offered for deletion however long it was.
    #[test]
    fn a_meeting_with_no_words_is_offered_for_deletion() {
        let empty = vec![step_line(Step::Read, StepState::Empty, true)];
        let call = kept(meeting(MeetingCleanup::Cloud), empty);
        let shown = page(&call, &config("cloud", ""), None);
        assert_eq!(shown.worthless, "no_words");
    }

    /// AC-18: what the user forgot leaves no empty line in the text; the rest of it shows.
    #[test]
    fn forgotten_words_do_not_show() {
        let said = open_item(Owner::Me, ItemState::Proposed, None)
            .turns
            .remove(0);
        let forgotten = Turn {
            id: TurnId(8),
            raw: String::new(),
            erased: true,
            ..said.clone()
        };
        let mut call = kept(meeting(MeetingCleanup::Cloud), vec![]);
        call.turns = vec![said, forgotten];
        let shown = page(&call, &config("cloud", ""), None);
        let turns: Vec<_> = shown.turns.iter().map(|turn| turn.id).collect();
        assert_eq!(turns, [7]);
    }

    /// AC-19, AC-38: the page has each step with how it went, who did it by name and how many lines
    /// were left out. A step that is not built (R-45) does not show.
    #[test]
    fn the_page_says_how_each_step_went() {
        let notes = StepLine {
            service: "groq".into(),
            left_out: 2,
            ..step_line(Step::Notes, StepState::Done, true)
        };
        let clean = step_line(Step::Clean, StepState::Waiting, true);
        let cut = step_line(Step::Read, StepState::CutOff, true);
        let config = config("cloud", "");
        let call = kept(meeting(MeetingCleanup::Cloud), vec![cut, clean, notes]);
        let shown = page(&call, &config, None).steps;
        let shown: Vec<_> = shown
            .iter()
            .map(|s| (s.step, s.state, s.left_out))
            .collect();
        assert_eq!(shown, [("read", "failed", 0), ("notes", "done", 2)]);
        let name = &config.provider("groq").unwrap().name;
        assert_eq!(page(&call, &config, None).steps[1].by, *name);
    }

    /// AC-38: what came of a press reaches the page by the key that it has a sentence for.
    #[test]
    fn a_press_says_what_came_of_it() {
        for (pressed, key) in [
            (Pressed::Ran, "ran"),
            (Pressed::AlreadyRunning, "already_running"),
            (Pressed::OtherButton, "other_button"),
            (Pressed::NothingToRead, "nothing_to_read"),
            (Pressed::NoRecognizer, "no_recognizer"),
            (Pressed::KeptNotes, "kept_notes"),
        ] {
            assert_eq!(said(pressed), key);
        }
    }

    /// AC-20: a step that failed says what the user can do about it, and nothing of what the
    /// service answered, which may hold words of the meeting.
    #[test]
    fn a_failure_is_said_in_our_words() {
        for (kind, says) in [
            (ErrorKind::Auth, "Check it in Settings."),
            (ErrorKind::Network, "Check the connection."),
            (ErrorKind::Busy, "Try again later."),
            (ErrorKind::Limited, "Try again later."),
            (ErrorKind::TooLong, "takes in one request."),
            (ErrorKind::Other, "It did not work. Try again."),
        ] {
            let message = "the orange boat".into();
            let shown = why(&Error { kind, message });
            assert!(shown.ends_with(says), "{kind:?}: {shown}");
            assert!(!shown.contains("orange boat"));
        }
    }

    /// AC-11 (R-20): Copy message copies as the rest of HyperMe does, which first drops what is still
    /// to be put back on the clipboard. Written straight to it, the message could be undone a moment
    /// later, and the user would paste what they had copied before.
    #[test]
    fn copy_message_copies_as_the_rest_of_the_app() {
        let ask: String = include_str!("meetings/ask.rs").split_whitespace().collect();
        assert!(ask.contains("crate::home::copy_text(&message).await?;"));
        assert!(!ask.contains("Pasteboard"));
    }

    /// AC-19: what the store keeps of a call with one side missing and a gap in the other reaches
    /// the page, with the text there is; and so does what a later try found, when it fails.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_missing_side_and_a_gap_reach_the_page() {
        use hyperme_core::meeting_store::{NewTurn, Saved};
        use hyperme_platform::meeting_store::SqliteMeetingStore;
        use hyperme_platform::task_store::SqliteTaskStore;

        let dir = std::env::temp_dir().join(format!("hyperme-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
        let store = SqliteMeetingStore::open(Arc::new(tasks), dir.join("meetings")).unwrap();
        let call = meeting(MeetingCleanup::Cloud);
        let id = store.create(&call.start, &[Step::Read]).unwrap();
        let gap = Gap {
            side: TurnSide::Them,
            from_ms: 125_000,
            to_ms: 190_000,
        };
        store.end(&id, call.ended_ms.unwrap(), &[gap]).unwrap();
        let run = store.begin(&id, Step::Read, "fake", "fake", true, 5);
        let sides = [(TurnSide::Me, Had::NoFile), (TurnSide::Them, Had::Words)]
            .map(|(side, had)| ReadSide { side, had });
        let turn = NewTurn {
            side: TurnSide::Them,
            start_ms: 65_000,
            end_ms: 66_000,
            words: "See you".into(),
        };
        let saved = store.save_reading(&run.unwrap().unwrap(), "en-US", &sides, &[turn]);
        assert_eq!(saved, Ok(Saved::Yes));

        let kept = Kept {
            meeting: store.meeting(&id).unwrap().unwrap(),
            steps: store.steps(&id).unwrap(),
            turns: store.turns(&id).unwrap(),
            items: vec![],
            guests: vec![],
            has_sound: store.has_sound(&id),
            sound_left: store.sound_left(&id),
        };
        let shown = page(&kept, &config("cloud", ""), None);
        let had: Vec<_> = shown.sides.iter().map(|s| (s.side, s.had)).collect();
        assert_eq!(had, [("me", "no_file"), ("them", "words")]);
        let gap = &shown.gaps[0];
        assert_eq!(
            (gap.side, gap.from_ms, gap.to_ms),
            ("them", 125_000, 190_000)
        );
        assert_eq!(shown.gaps.len(), 1);
        assert_eq!(shown.turns[0].words, "See you");
        assert!(shown.tried.is_empty());
        assert!(!shown.has_sound, "no file was ever written");

        let run = store.begin(&id, Step::Read, "fake", "fake", true, 6);
        let none = [TurnSide::Me, TurnSide::Them].map(|side| ReadSide {
            side,
            had: Had::NoFile,
        });
        let saved = store.save_not_read(&run.unwrap().unwrap(), &none, "no sound");
        assert_eq!(saved, Ok(Saved::Yes));
        let kept = Kept {
            meeting: store.meeting(&id).unwrap().unwrap(),
            steps: store.steps(&id).unwrap(),
            ..kept
        };
        let shown = page(&kept, &config("cloud", ""), None);
        let tried: Vec<_> = shown.tried.iter().map(|s| (s.side, s.had)).collect();
        assert_eq!(tried, [("me", "no_file"), ("them", "no_file")]);
        let had: Vec<_> = shown.sides.iter().map(|s| (s.side, s.had)).collect();
        assert_eq!(had, [("me", "no_file"), ("them", "words")]);
        drop(store);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AC-22, AC-25: an item shows whose it is and its quote with the "no" before it; a removed one
    /// does not show.
    #[test]
    fn an_item_shows_whose_it_is_and_its_quote() {
        let guests = [Guest {
            id: PersonId(1),
            name: "Ana".into(),
        }];
        let theirs = open_item(Owner::Guest(PersonId(1)), ItemState::Proposed, None);
        let shown = line(&theirs, &guests).unwrap();
        assert_eq!((shown.owner.as_str(), shown.mine), ("Ana", false));
        assert_eq!(shown.quotes[0].words, "not send the plan");
        assert_eq!((shown.quotes[0].side, shown.quotes[0].at), ("them", 65_000));
        let unknown = open_item(Owner::Unknown, ItemState::Proposed, None);
        assert_eq!(line(&unknown, &guests).unwrap().owner, "");
        let removed = open_item(Owner::Me, ItemState::Removed, None);
        assert_eq!(line(&removed, &guests), None);
    }

    /// AC-25: an item shows as accepted once it became a to-do, and not before, or nobody could
    /// accept it.
    #[test]
    fn an_item_shows_whether_it_was_accepted() {
        for (state, accepted) in [(ItemState::Proposed, false), (ItemState::Accepted, true)] {
            let shown = line(&open_item(Owner::Me, state, None), &[]).unwrap();
            assert_eq!(shown.accepted, accepted, "{state:?}");
        }
    }

    /// AC-25 (R-36, R-37): in the group each says of which meeting it is and shows its quote.
    #[test]
    fn an_item_that_waits_shows_its_quote_in_the_group() {
        let item = open_item(Owner::Me, ItemState::Proposed, None);
        let group = waiting(std::slice::from_ref(&item));
        assert_eq!(group.len(), 1);
        assert_eq!(group[0].meeting, item.meeting.0);
        assert!(group[0].line.mine && !group[0].line.accepted);
        assert_eq!(group[0].line.quotes[0].words, "not send the plan");
    }

    /// AC-25: an accepted item is an ordinary to-do, with the user's words, its day, and no origin.
    #[test]
    fn an_accepted_item_is_an_ordinary_to_do() {
        let today = date!(2026 - 12 - 25);
        let friday = date!(2027 - 01 - 01);
        let item = open_item(Owner::Me, ItemState::Proposed, Some(friday));
        let task = to_do(&item, " Send the plan to Ana ", today, 5).unwrap();
        assert_eq!(task.title, "Send the plan to Ana");
        assert_eq!((task.notes, task.source), (None, Source::HyperMe));
        assert_eq!(task.day, Some(friday));
        assert_eq!(task.due.map(|due| due.date), Some(friday));
        let late = open_item(Owner::Me, ItemState::Proposed, Some(date!(2026 - 12 - 01)));
        assert_eq!(to_do(&late, "x", today, 5).unwrap().day, Some(today));
        assert!(to_do(&item, "  ", today, 5).is_err());
    }
}
