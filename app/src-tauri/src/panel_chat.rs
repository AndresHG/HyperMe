//! The native quick panel's Chat tab and its ask box (spec 1049, sections 5.5, 5.7 and 7.6; spec
//! 391 R-20, R-23): the newest thread from the read Home's Chat uses, the question on its way and
//! its answer as it streams, New, the copy rule, the links of an answer, and the box's text, caret
//! and dictation phase. Pure, so it builds and is tested on every platform; `quick_panel::mac`
//! reads the thread (`chat_threads`, `chat_turns`), asks through `sheet_ask`, opens links through
//! `chat_open_link` and draws the result.
//!
//! These rules lived in `QuickSheet.svelte` (R-14a): the thread shown, New and "Older chats in
//! HyperMe" at `:541`, the pending turn at `:296` and `:440`, and the links of
//! `ChatTurn.svelte`'s `pieces`.

// Pure, and tested on every platform (R-16); outside macOS nothing but the tests calls it, since
// its callers are the `mac` glue.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use serde::{Deserialize, Serialize};

/// The red line when the thread could not be read; Retry shows beside it.
pub const READ_FAILED: &str = "Couldn't read your chats.";
/// A failed turn's line when it has no message of its own (`QuickSheet.svelte:528`).
pub const ANSWER_FAILED: &str = "The answer failed";
/// The quiet line after a click copied an answer, as Dictations says it.
pub const COPIED: &str = "Copied";
/// A pending turn's id: the question on its way has no id until the thread is read again.
pub const PENDING: &str = "turn:pending";

/// Chat's line when it has nothing (spec 391 R-22): "No chats yet".
pub fn empty() -> &'static str {
    hyperme_core::sheet::Tab::Chat.empty_line()
}

/// How a kept turn stands, from Home's `TurnView::state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Asking,
    Answered,
    Failed,
}

impl Asked {
    /// `asking`, `answered` or `failed`, as `chats::TurnView` names them; `None` for any other.
    pub fn named(state: &str) -> Option<Asked> {
        Some(match state {
            "asking" => Asked::Asking,
            "answered" => Asked::Answered,
            "failed" => Asked::Failed,
            _ => return None,
        })
    }
}

/// One kept turn of the thread, from Home's `TurnView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub id: i64,
    pub question: String,
    pub answer: Option<String>,
    /// HyperMe's own lines under it (spec 922, R-14): drawn with it, never copied.
    pub said: Option<String>,
    pub state: Asked,
    /// Why the answer failed (spec 271 R-24).
    pub message: Option<String>,
}

/// The newest thread, as `chat_threads(None, 1)` and `chat_turns` read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub id: i64,
    /// Tied to a mail thread (spec 381 R-27): its turns are plain text, with no live link.
    pub mail: bool,
    pub turns: Vec<Turn>,
}

/// The question asked from the box and its answer so far, shown as the last turn until the
/// thread is read again (`QuickSheet.svelte`'s `pending`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pending {
    question: String,
    answer: Option<String>,
    /// The thread it continues, or, for a new one, the thread its first progress named.
    thread: Option<i64>,
}

/// Where a dictation into the box is (`sheet_panel::BoxPhase`, which the `mac` glue maps here).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Listening,
    Writing,
    Working,
}

impl Phase {
    /// The model's name for it.
    pub fn name(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Listening => "listening",
            Phase::Writing => "writing",
            Phase::Working => "working",
        }
    }
}

/// The ask box as Rust holds it (5.5): Swift reports every edit and caret move (`ask_edited`),
/// Rust puts dictated words at the caret and clears the box when the panel closes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AskBox {
    pub text: String,
    /// The caret, as a UTF-16 offset into `text`.
    pub caret: u32,
    pub phase: Phase,
    /// The quiet line under the box: the web sheet's `ask-status` (`sheet_panel::sheet_line`):
    /// "Listening…", "Writing…", or a state with words ("Nothing heard", "Copied …"; spec 391
    /// R-26, Q-1 "Keep it open").
    pub line: String,
    /// A dictation's failure while the panel shows: the red line on every tab, under the tab's
    /// own note, until the next dictation status or opening.
    pub failure: Option<String>,
    /// A dictation runs (the runtime's `busy`), as read just before a ↵.
    pub dictating: bool,
    /// An ask from the box is on its way: ↵ waits (`QuickSheet.svelte`'s `sending`).
    pub sending: bool,
    /// Counts the changes Rust makes to the text on its own (dictated words, the box emptied, a
    /// failed question's words back), never Swift's edits: a model with a new `rev` is drawn,
    /// one with the same `rev` may be late (#1163).
    pub rev: u32,
    /// The number of Swift's last edit taken into `text` (`Edited::n`): the ones after it are
    /// Swift's to put on what Rust changed (#1176).
    pub seen: u32,
}

/// The length of `s` in UTF-16 code units, as AppKit counts a caret and a range.
pub fn utf16_len(s: &str) -> u32 {
    u32::try_from(s.encode_utf16().count()).unwrap_or(u32::MAX)
}

/// The byte index in `text` at UTF-16 offset `at`, clamped to the end; an offset inside a
/// character (between a surrogate pair) moves past it.
fn byte_at(text: &str, at: u32) -> usize {
    let mut units = 0u32;
    for (i, c) in text.char_indices() {
        if units >= at {
            return i;
        }
        units += u32::try_from(c.len_utf16()).unwrap_or(2);
    }
    text.len()
}

impl AskBox {
    /// Swift's edit number `n`, made on the text of `rev` (`ask_edited`). One made before Swift
    /// saw what Rust changed since is left out: its text would undo that change (the sent
    /// question back in the box, dictated words gone). Swift puts what was typed on the new text
    /// and sends it again (#1176). Whether it was taken.
    pub fn typed(&mut self, text: String, caret: u32, rev: u32, n: u32) -> bool {
        let taken = rev == self.rev;
        if taken {
            self.edited(text, caret);
            self.seen = n;
        }
        taken
    }

    /// The box holds this text and caret, the caret clamped to the text.
    pub fn edited(&mut self, text: String, caret: u32) {
        self.caret = caret.min(utf16_len(&text));
        self.text = text;
    }

    /// Dictated `words` (`ask_text`) at the caret, a space between them and the text on either
    /// side; the caret goes after them.
    pub fn insert(&mut self, words: &str) {
        let words = words.trim();
        if words.is_empty() {
            return;
        }
        let at = byte_at(&self.text, self.caret);
        let (before, after) = self.text.split_at(at);
        let space_before = before
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace());
        let space_after = after.chars().next().is_some_and(|c| !c.is_whitespace());
        let mut head = before.to_owned();
        if space_before {
            head.push(' ');
        }
        head.push_str(words);
        self.caret = utf16_len(&head);
        if space_after {
            head.push(' ');
        }
        head.push_str(after);
        self.text = head;
        self.rev = self.rev.wrapping_add(1);
    }

    /// The box is emptied: a question sent, or the panel closed (5.5).
    pub fn clear(&mut self) {
        self.text.clear();
        self.caret = 0;
        self.rev = self.rev.wrapping_add(1);
    }
}

/// A link's place in an answer, in UTF-16 code units (Swift hit-tests it; the href stays here).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkRange {
    pub start: u32,
    pub len: u32,
}

/// One turn as the model sends it (interface.md, "Chat").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnModel {
    /// `turn:<id>`, or [`PENDING`] for the question on its way.
    pub id: String,
    pub question: String,
    /// The answer so far, a failed turn's message, or `null` while thinking.
    pub answer: Option<String>,
    /// `thinking`, `streaming`, `done` or `failed`.
    pub state: String,
    /// The links of a `done` answer that is not `plain`; `[]` otherwise.
    pub links: Vec<LinkRange>,
    /// A mail thread's turn: no live link (spec 381 R-27).
    pub plain: bool,
}

/// Chat as the model sends it, on the Chat tab only (interface.md, "Chat").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatModel {
    pub turns: Vec<TurnModel>,
    /// New was pressed: the tab is empty until the next question or the close.
    pub fresh: bool,
    /// A thread exists: "Older chats in HyperMe" shows, and New with it unless `fresh` or a turn
    /// is thinking or streaming.
    pub thread: bool,
}

/// Whether `c` is one of JavaScript's `\s` (ECMAScript's WhiteSpace and LineTerminator), so the
/// links found here are the ones `ChatTurn.svelte`'s regular expression finds.
fn js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// The links in `text`, as byte ranges: `ChatTurn.svelte`'s `/https?:\/\/[^\s<>"')\]]+/g`
/// with no `.`, `,`, `:`, `;`, `?` or `!` at its end (#1161), so the native panel links what
/// Home's Chat links (spec 271 R-18: plain text with its links). Both tests read
/// `chat-links.json`.
pub fn links(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let scheme = ["https://", "http://"]
            .into_iter()
            .find(|s| rest.starts_with(s))
            .map_or(0, str::len);
        if scheme > 0 {
            let body: usize = rest[scheme..]
                .chars()
                .take_while(|&c| !js_space(c) && !matches!(c, '<' | '>' | '"' | '\'' | ')' | ']'))
                .map(char::len_utf8)
                .sum();
            if body > 0 {
                let link = rest[scheme..scheme + body]
                    .trim_end_matches(['.', ',', ':', ';', '?', '!'])
                    .len();
                if link > 0 {
                    found.push(at..at + scheme + link);
                }
                at += scheme + body;
                continue;
            }
        }
        at += rest.chars().next().map_or(1, char::len_utf8);
    }
    found
}

/// [`links`] as UTF-16 ranges, as the model sends them.
pub fn link_ranges(text: &str) -> Vec<LinkRange> {
    links(text)
        .into_iter()
        .map(|r| LinkRange {
            start: utf16_len(&text[..r.start]),
            len: utf16_len(&text[r]),
        })
        .collect()
}

/// What the caller does after an intent: the command Home's Chat uses (R-13), or only a new
/// model to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Nothing,
    Draw,
    /// Copies this answer; the caller answers with [`Chat::copied`] or [`Chat::failed`].
    Copy(String),
    /// `chat_open_link(href, thread)`; the panel stays open.
    Open {
        href: String,
        thread: Option<i64>,
    },
    /// "Older chats in HyperMe": Home's Chat with no thread, then the panel closes.
    Older,
    /// Retry after a failed ask: the same words asked again, continuing `thread`.
    Ask {
        text: String,
        thread: Option<i64>,
    },
    /// Retry after a failed read: the thread is read again.
    Read,
}

/// Chat's state while the panel shows, and across closes for an answer still coming (5.7): the
/// last read, the pending question, New, the red and quiet lines, and the ask box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chat {
    thread: Option<Thread>,
    pending: Option<Pending>,
    /// New was pressed (5.7): nothing shows until the next question or the close.
    pub fresh: bool,
    serial: u64,
    read_n: u64,
    /// The red line: why an action failed, or [`READ_FAILED`].
    pub note: Option<String>,
    /// Retry shows beside the note: the read failed, or the ask did.
    pub retry: bool,
    /// The words of the ask that failed and the thread it continued, which Retry asks again.
    failed_ask: Option<(String, Option<i64>)>,
    /// The panel closed since it last opened: a failed ask puts no words back then.
    shut: bool,
    /// The quiet line: "Copied".
    pub info: Option<String>,
    pub ask: AskBox,
}

fn turn_id(id: i64) -> String {
    format!("turn:{id}")
}

impl Chat {
    /// The thread a question from the box continues: the one shown, unless New was pressed
    /// (`QuickSheet.svelte`'s `continuing`). ⌘↑ opens it in Home (spec 391 R-27).
    pub fn continuing(&self) -> Option<i64> {
        self.thread.as_ref().filter(|_| !self.fresh).map(|t| t.id)
    }

    /// The kept turns shown: none after New; a turn still being asked in the thread the pending
    /// question continues is the pending turn itself, so it shows once.
    fn kept(&self) -> impl Iterator<Item = &Turn> {
        let thread = self.thread.as_ref().filter(|_| !self.fresh);
        let pending_in = self.pending.as_ref().and_then(|p| p.thread);
        thread.into_iter().flat_map(move |t| {
            let mine = pending_in == Some(t.id);
            t.turns
                .iter()
                .filter(move |turn| !(mine && turn.state == Asked::Asking))
        })
    }

    fn plain(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| t.mail)
    }

    /// Chat as the model sends it.
    pub fn view(&self) -> ChatModel {
        let plain = self.plain();
        let streaming = |answer: &Option<String>| {
            if answer.as_deref().is_some_and(|a| !a.is_empty()) {
                "streaming"
            } else {
                "thinking"
            }
        };
        let mut turns: Vec<TurnModel> = self
            .kept()
            .map(|t| {
                let (answer, state) = match t.state {
                    Asked::Answered => {
                        let shown = match (&t.answer, &t.said) {
                            (Some(answer), Some(said)) => Some(format!("{answer}\n\n{said}")),
                            (answer, _) => answer.clone(),
                        };
                        (shown, "done")
                    }
                    Asked::Asking => (
                        t.answer.clone().filter(|a| !a.is_empty()),
                        streaming(&t.answer),
                    ),
                    Asked::Failed => (
                        Some(
                            t.message
                                .clone()
                                .filter(|m| !m.is_empty())
                                .unwrap_or_else(|| ANSWER_FAILED.to_owned()),
                        ),
                        "failed",
                    ),
                };
                let links = match (&answer, state) {
                    (Some(a), "done") if !plain => link_ranges(a),
                    _ => Vec::new(),
                };
                TurnModel {
                    id: turn_id(t.id),
                    question: t.question.clone(),
                    answer,
                    state: state.to_owned(),
                    links,
                    plain,
                }
            })
            .collect();
        if let Some(p) = &self.pending {
            turns.push(TurnModel {
                id: PENDING.to_owned(),
                question: p.question.clone(),
                answer: p.answer.clone().filter(|a| !a.is_empty()),
                state: streaming(&p.answer).to_owned(),
                links: Vec::new(),
                plain,
            });
        }
        ChatModel {
            turns,
            fresh: self.fresh,
            thread: self.thread.is_some(),
        }
    }

    /// A number for the read about to start ([`Chat::newer_read`]).
    pub fn next_read(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    /// Whether read `n` is newer than every read taken in so far; if so it is the newest now.
    pub fn newer_read(&mut self, n: u64) -> bool {
        if n <= self.read_n {
            return false;
        }
        self.read_n = n;
        true
    }

    /// A new read: the newest thread (`None`: there is none), or `Err` when it could not be read.
    pub fn read(&mut self, read: Result<Option<Thread>, ()>) {
        match read {
            Ok(thread) => {
                if self.retry && self.failed_ask.is_none() {
                    self.note = None;
                    self.retry = false;
                }
                self.thread = thread;
            }
            Err(()) => {
                self.note = Some(READ_FAILED.to_owned());
                self.retry = true;
                self.failed_ask = None;
            }
        }
    }

    /// What `has` something forgotten goes: the thread until it is read again, the question on its
    /// way, the one that failed with its Retry, and what is in the box (spec 12 R-130).
    pub fn forget(&mut self, has: &dyn Fn(&str) -> bool) {
        let says = |t: &Turn| {
            let under = [&t.answer, &t.said].into_iter().flatten();
            has(&t.question) || under.into_iter().any(|text| has(text))
        };
        self.thread.take_if(|t| t.turns.iter().any(says));
        self.pending
            .take_if(|p| has(&p.question) || p.answer.as_deref().is_some_and(has));
        if self.failed_ask.take_if(|(text, _)| has(text)).is_some() {
            self.note = None;
            self.retry = false;
        }
        if has(&self.ask.text) {
            self.ask.clear();
        }
    }

    /// A new opening of the panel: New is forgotten and the lines go; the thread, and a question
    /// whose answer is still coming, stay until this opening's read (5.7).
    pub fn opened(&mut self) {
        self.shut = false;
        self.fresh = false;
        self.note = None;
        self.retry = false;
        self.failed_ask = None;
        self.info = None;
        self.ask.failure = None;
        if self.ask.phase == Phase::Idle {
            self.ask.line.clear();
        }
    }

    /// A dictation's line for the box (`ask-status`, spec 391 R-26): a failure is the red line,
    /// anything else the quiet line under the box, and each takes the other's place.
    pub fn dictation_line(&mut self, line: String, failed: bool) {
        if failed && !line.is_empty() {
            self.ask.failure = Some(line);
            self.ask.line.clear();
        } else {
            self.ask.failure = None;
            self.ask.line = line;
        }
    }

    /// The panel closed: the box empties (5.5), and New is forgotten (5.7).
    pub fn closed(&mut self) {
        self.shut = true;
        self.fresh = false;
        self.ask.clear();
    }

    /// The tab was switched to or from: the quiet line goes, as Dictations'.
    pub fn shown(&mut self) {
        self.info = None;
    }

    /// `question` was sent from the box, continuing `thread`: it shows at once as the last turn,
    /// "Thinking…", and the box empties.
    pub fn asked(&mut self, question: &str, thread: Option<i64>) {
        self.pending = Some(Pending {
            question: question.to_owned(),
            answer: None,
            thread,
        });
        self.note = None;
        self.retry = false;
        self.failed_ask = None;
        self.info = None;
        self.ask.sending = true;
        self.ask.failure = None;
        self.ask.clear();
    }

    /// `chat://progress`: the answer so far in `thread`. Only the pending question's: a new
    /// thread takes the id of its first progress, and an answer asked from Home never lands
    /// here. Returns whether the model changed.
    pub fn progress(&mut self, thread: i64, text: &str) -> bool {
        match &mut self.pending {
            Some(p) if p.thread.is_none_or(|t| t == thread) => {
                p.thread = Some(thread);
                p.answer = Some(text.to_owned());
                true
            }
            _ => false,
        }
    }

    /// The question was answered in a thread: New is over, and the thread read after it (`read`,
    /// when it is the newest read) replaces the pending turn in one step.
    pub fn answered(&mut self, n: u64, read: Result<Option<Thread>, ()>) {
        self.fresh = false;
        self.ask.sending = false;
        if self.newer_read(n) {
            self.read(read);
        }
        self.pending = None;
    }

    /// The question was a command: its card took the panel's place.
    pub fn carded(&mut self) {
        self.pending = None;
        self.ask.sending = false;
    }

    /// Nothing was asked in `thread`: the words come back to an empty box while the panel
    /// shows, and the red line says why, with Retry in the same thread (5.5).
    pub fn ask_failed(&mut self, text: &str, thread: Option<i64>, why: String) {
        self.pending = None;
        self.ask.sending = false;
        if !self.shut && self.ask.text.is_empty() {
            self.ask.text = text.to_owned();
            self.ask.caret = utf16_len(text);
            self.ask.rev = self.ask.rev.wrapping_add(1);
        }
        self.note = Some(why);
        self.retry = true;
        self.failed_ask = Some((text.to_owned(), thread));
        self.info = None;
    }

    /// The shown turn `id` (`turn:<n>`), as the model shows it.
    fn shown_turn(&self, id: &str) -> Option<&Turn> {
        self.kept().find(|t| turn_id(t.id) == id)
    }

    /// An intent on the Chat tab (interface.md, "Intents"): `copy` on a done answer, `open` on
    /// one of its links (`turn:<id>/link:<n>`), New and Older on `chat`, and `retry` on `ask` or
    /// `note`. Anything else does nothing.
    pub fn intent(&mut self, row_id: &str, action: &str) -> Act {
        match (row_id, action) {
            ("chat", "new") => {
                if self.thread.is_none() || self.fresh || self.pending.is_some() {
                    return Act::Nothing;
                }
                self.fresh = true;
                self.info = None;
                Act::Draw
            }
            ("chat", "older") => Act::Older,
            ("ask" | "note", "retry") if self.retry => {
                self.note = None;
                self.retry = false;
                match self.failed_ask.take() {
                    Some((text, thread)) => Act::Ask { text, thread },
                    None => Act::Read,
                }
            }
            (row, "copy") => match self.shown_turn(row) {
                Some(t) if t.state == Asked::Answered => match &t.answer {
                    Some(answer) if !answer.is_empty() => Act::Copy(answer.clone()),
                    _ => Act::Nothing,
                },
                _ => Act::Nothing,
            },
            (row, "open") => {
                let Some((turn, n)) = row
                    .split_once("/link:")
                    .and_then(|(turn, n)| Some((turn, n.parse::<usize>().ok()?)))
                else {
                    return Act::Nothing;
                };
                if self.plain() {
                    return Act::Nothing;
                }
                let thread = self.continuing();
                match self.shown_turn(turn) {
                    Some(t) if t.state == Asked::Answered => {
                        let answer = t.answer.as_deref().unwrap_or("");
                        match links(answer).into_iter().nth(n) {
                            Some(r) => Act::Open {
                                href: answer[r].to_owned(),
                                thread,
                            },
                            None => Act::Nothing,
                        }
                    }
                    _ => Act::Nothing,
                }
            }
            _ => Act::Nothing,
        }
    }

    /// The copy went through: the quiet line says so.
    pub fn copied(&mut self) {
        self.note = None;
        self.retry = false;
        self.failed_ask = None;
        self.info = Some(COPIED.to_owned());
    }

    /// An action failed (a copy, a link): its reason is the red line, with no Retry.
    pub fn failed(&mut self, why: String) {
        self.note = Some(why);
        self.retry = false;
        self.failed_ask = None;
        self.info = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(id: i64, q: &str, a: Option<&str>, state: Asked) -> Turn {
        Turn {
            id,
            question: q.to_owned(),
            answer: a.map(str::to_owned),
            said: None,
            state,
            message: None,
        }
    }

    fn thread(id: i64, turns: Vec<Turn>) -> Thread {
        Thread {
            id,
            mail: false,
            turns,
        }
    }

    fn with(t: Thread) -> Chat {
        let mut c = Chat::default();
        c.read(Ok(Some(t)));
        c
    }

    /// Spec 1049 AC-7 (5.7), spec 271 R-18, #1161: the links of an answer are the ones Home's Chat
    /// links, case by case from the table both sides read (`chat-links.json`, which
    /// `ChatTurn.svelte`'s page test reads too): a scheme and at least one character, cut at
    /// JavaScript's `\s`, `<`, `>`, `"`, `'`, `)` or `]`, found anywhere in a word, case as typed,
    /// with no `.`, `,`, `:`, `;`, `?` or `!` at its end.
    #[test]
    fn links_are_the_web_pages() {
        #[derive(serde::Deserialize)]
        struct Case {
            text: String,
            links: Vec<String>,
        }
        #[derive(serde::Deserialize)]
        struct Table {
            cases: Vec<Case>,
        }
        let table: Table =
            serde_json::from_str(include_str!("../../web/src/lib/pieces/chat-links.json")).unwrap();
        assert!(table.cases.len() > 10);
        for case in table.cases {
            let found: Vec<&str> = links(&case.text)
                .into_iter()
                .map(|r| &case.text[r])
                .collect();
            assert_eq!(found, case.links, "{:?}", case.text);
        }
    }

    /// Spec 1049 interface.md ("Chat"): a link's range is in UTF-16 units, as AppKit hit-tests
    /// text: an emoji before it counts two, an accented letter one.
    #[test]
    fn link_ranges_count_utf16() {
        let text = "😀 é https://a.b/ñ x";
        assert_eq!(link_ranges(text), [LinkRange { start: 5, len: 13 }]);
        let units: Vec<u16> = text.encode_utf16().collect();
        assert_eq!(String::from_utf16(&units[5..18]).unwrap(), "https://a.b/ñ");
    }

    /// Spec 1049 5.7, AC-7 (spec 391 R-20): the thread's turns oldest first, each with its state:
    /// a done answer with its links, a failed one with its message (or "The answer failed"), and
    /// one still being asked thinking or streaming; a mail thread's turns are plain, with no link.
    #[test]
    fn the_thread_shows_each_turn_as_it_stands() {
        let mut failed = turn(3, "And then?", None, Asked::Failed);
        failed.message = Some("No connection".into());
        let c = with(thread(
            9,
            vec![
                turn(1, "Where?", Some("At https://a.b today."), Asked::Answered),
                turn(2, "When?", None, Asked::Failed),
                failed,
                turn(4, "Who?", None, Asked::Asking),
                turn(5, "Why?", Some("Because"), Asked::Asking),
            ],
        ));
        let v = c.view();
        assert!(v.thread && !v.fresh);
        let states: Vec<_> = v
            .turns
            .iter()
            .map(|t| (t.id.as_str(), t.state.as_str()))
            .collect();
        assert_eq!(
            states,
            [
                ("turn:1", "done"),
                ("turn:2", "failed"),
                ("turn:3", "failed"),
                ("turn:4", "thinking"),
                ("turn:5", "streaming")
            ]
        );
        assert_eq!(v.turns[0].links, [LinkRange { start: 3, len: 11 }]);
        assert_eq!(v.turns[1].answer.as_deref(), Some(ANSWER_FAILED));
        assert_eq!(v.turns[2].answer.as_deref(), Some("No connection"));
        assert_eq!(v.turns[3].answer, None);
        assert_eq!(
            v.turns[4].answer.as_deref(),
            Some("Because"),
            "the answer so far"
        );
        assert!(v.turns[4].links.is_empty());
        let mut mail = with(Thread {
            mail: true,
            ..thread(
                9,
                vec![turn(1, "Sum up", Some("See https://a.b"), Asked::Answered)],
            )
        });
        let v = mail.view();
        assert!(v.turns[0].plain && v.turns[0].links.is_empty());
        assert_eq!(mail.intent("turn:1/link:0", "open"), Act::Nothing);
        // No thread: nothing, and the model says so.
        let v = Chat::default().view();
        assert!(v.turns.is_empty() && !v.thread);
    }

    /// Spec 1049 5.7, AC-7 (owner, 20 December 2026): a click on a finished answer copies it and
    /// says "Copied"; a click on a question's, a thinking, streaming or failed turn, or an unknown
    /// one copies nothing; a click on a link opens it with its thread and copies nothing.
    #[test]
    fn only_a_done_answer_copies_and_a_link_opens() {
        let mut c = with(thread(
            9,
            vec![
                turn(
                    1,
                    "Where?",
                    Some("At https://a.b and http://c.d."),
                    Asked::Answered,
                ),
                turn(2, "When?", None, Asked::Failed),
                turn(3, "Why?", Some("Because https://e.f"), Asked::Asking),
                turn(4, "And?", Some(""), Asked::Answered),
            ],
        ));
        assert_eq!(
            c.intent("turn:1", "copy"),
            Act::Copy("At https://a.b and http://c.d.".into())
        );
        // Spec 922 R-14 (review of PR 1430): HyperMe's own lines show under the answer, not copied.
        let mut noted = turn(5, "Lunch?", Some("On Tuesday."), Asked::Answered);
        noted.said = Some("I could not read this calendar: work.".to_owned());
        let mut agents = with(thread(8, vec![noted]));
        assert_eq!(
            agents.view().turns[0].answer.as_deref(),
            Some("On Tuesday.\n\nI could not read this calendar: work.")
        );
        assert_eq!(
            agents.intent("turn:5", "copy"),
            Act::Copy("On Tuesday.".into())
        );
        for row in ["turn:2", "turn:3", "turn:4", "turn:99", PENDING] {
            assert_eq!(c.intent(row, "copy"), Act::Nothing, "{row}");
        }
        assert_eq!(
            c.intent("turn:1/link:1", "open"),
            Act::Open {
                href: "http://c.d".into(),
                thread: Some(9)
            }
        );
        for row in ["turn:1/link:2", "turn:1/link:x", "turn:3/link:0", "turn:1"] {
            assert_eq!(c.intent(row, "open"), Act::Nothing, "{row}");
        }
        c.copied();
        assert_eq!(c.info.as_deref(), Some(COPIED));
        c.shown();
        assert_eq!(c.info, None);
    }

    /// Spec 1049 5.7 (owner, 20 December 2026), spec 391 R-20: New empties the tab until the next
    /// question or the close; the question after it starts a thread; Older is always Home's Chat.
    /// New does nothing with no thread or while an answer comes.
    #[test]
    fn new_empties_the_tab_until_the_next_question_or_the_close() {
        let mut c = Chat::default();
        assert_eq!(c.intent("chat", "new"), Act::Nothing, "no thread");
        c.read(Ok(Some(thread(
            9,
            vec![turn(1, "Q", Some("A"), Asked::Answered)],
        ))));
        assert_eq!(c.continuing(), Some(9));
        assert_eq!(c.intent("chat", "new"), Act::Draw);
        let v = c.view();
        assert!(v.fresh && v.thread && v.turns.is_empty());
        assert_eq!(c.continuing(), None, "the next question starts a thread");
        assert_eq!(
            c.intent("turn:1", "copy"),
            Act::Nothing,
            "nothing shows to copy"
        );
        assert_eq!(c.intent("chat", "older"), Act::Older);
        c.asked("Fresh one", c.continuing());
        assert_eq!(c.view().turns.len(), 1, "only the new question shows");
        let n = c.next_read();
        c.answered(
            n,
            Ok(Some(thread(
                10,
                vec![turn(2, "Fresh one", Some("Yes"), Asked::Answered)],
            ))),
        );
        assert!(!c.fresh);
        assert_eq!(c.continuing(), Some(10));
        c.intent("chat", "new");
        c.closed();
        assert!(!c.fresh, "the next opening shows the newest thread again");
        c.asked("Still coming", Some(10));
        assert_eq!(
            c.intent("chat", "new"),
            Act::Nothing,
            "not while an answer comes"
        );
    }

    /// Spec 1049 AC-10 (5.5, spec 391 R-23): a question shows at once as the last turn, thinking,
    /// and the box empties; its answer streams there from `chat://progress` for its own thread
    /// only (a new thread takes the id of its first progress); once answered, the thread read
    /// after it replaces the pending turn in one step, and a still-asking turn of the same thread
    /// never shows twice.
    #[test]
    fn an_answer_streams_as_the_last_turn() {
        let mut c = with(thread(9, vec![turn(1, "Q", Some("A"), Asked::Answered)]));
        c.ask.edited("What now?".into(), 9);
        c.asked("What now?", Some(9));
        assert_eq!(
            (c.ask.text.as_str(), c.ask.caret, c.ask.sending),
            ("", 0, true)
        );
        let last = |c: &Chat| c.view().turns.last().cloned().unwrap();
        assert_eq!(
            (last(&c).id.as_str(), last(&c).state.as_str()),
            (PENDING, "thinking")
        );
        assert!(
            !c.progress(7, "Not ours"),
            "another thread's answer never lands here"
        );
        // Spec 922 R-30: a line still coming (a step of the agent's, before its new thread is
        // known as the agent's) is never a link.
        assert!(c.progress(9, "Looking at your calendar: https://a.b"));
        assert!(last(&c).links.is_empty() && !last(&c).plain);
        assert_eq!(c.intent("turn:pending/link:0", "open"), Act::Nothing);
        assert!(c.progress(9, "Lunch"));
        assert_eq!(last(&c).answer.as_deref(), Some("Lunch"));
        assert_eq!(last(&c).state, "streaming");
        // Read again while it streams (a reopening): its turn still being asked shows once.
        c.read(Ok(Some(thread(
            9,
            vec![
                turn(1, "Q", Some("A"), Asked::Answered),
                turn(2, "What now?", None, Asked::Asking),
            ],
        ))));
        assert_eq!(c.view().turns.len(), 2);
        let n = c.next_read();
        c.answered(
            n,
            Ok(Some(thread(
                9,
                vec![
                    turn(1, "Q", Some("A"), Asked::Answered),
                    turn(2, "What now?", Some("Lunch at noon"), Asked::Answered),
                ],
            ))),
        );
        assert!(!c.ask.sending);
        assert_eq!(last(&c).id, "turn:2");
        assert_eq!(last(&c).state, "done");
        // A new thread: the first progress names it.
        let mut fresh = Chat::default();
        fresh.asked("Hi", None);
        assert!(fresh.progress(12, "Hello"));
        assert!(!fresh.progress(13, "Other"));
    }

    /// #1329: why the box's microphone was refused is over once a question is sent.
    #[test]
    fn a_question_sent_clears_the_box_s_red_line() {
        let mut chat = Chat::default();
        chat.dictation_line("Dictation is not ready yet".into(), true);
        assert!(chat.ask.failure.is_some());
        chat.asked("Lunch?", None);
        assert_eq!(chat.ask.failure, None);
    }

    /// Spec 1049 5.5 (a failure is one red line with Retry): an ask that failed restores its
    /// words to an empty box and offers Retry, which asks the same words again in the same
    /// thread; a failed read offers Retry, which reads again; a failed copy or link has no Retry.
    #[test]
    fn a_failed_ask_or_read_offers_retry() {
        let mut c = with(thread(9, vec![]));
        c.asked("What now?", Some(9));
        c.ask_failed("What now?", Some(9), "No connection".into());
        assert_eq!(c.view().turns.len(), 0, "the pending turn goes");
        assert_eq!((c.note.as_deref(), c.retry), (Some("No connection"), true));
        assert_eq!((c.ask.text.as_str(), c.ask.caret), ("What now?", 9));
        assert_eq!(
            c.intent("ask", "retry"),
            Act::Ask {
                text: "What now?".into(),
                thread: Some(9)
            }
        );
        assert_eq!(c.intent("ask", "retry"), Act::Nothing, "once");
        // Words typed meanwhile are never overwritten.
        c.ask.edited("Other".into(), 5);
        c.ask_failed("What now?", Some(9), "No connection".into());
        assert_eq!(c.ask.text, "Other");
        // A question asked from To do, with thread 9 shown, is retried as a new thread.
        c.ask.clear();
        c.asked("Lunch?", None);
        c.ask_failed("Lunch?", None, "No connection".into());
        assert_eq!(
            c.intent("ask", "retry"),
            Act::Ask {
                text: "Lunch?".into(),
                thread: None
            }
        );
        // An ask that fails after the panel closed puts no words back with no reason beside them.
        c.asked("Later?", Some(9));
        c.closed();
        c.ask_failed("Later?", Some(9), "No connection".into());
        c.opened();
        assert_eq!((c.ask.text.as_str(), c.note.as_deref()), ("", None));
        c.read(Err(()));
        assert_eq!((c.note.as_deref(), c.retry), (Some(READ_FAILED), true));
        assert_eq!(c.intent("note", "retry"), Act::Read);
        c.read(Err(()));
        c.read(Ok(None));
        assert_eq!((c.note.as_deref(), c.retry), (None, false));
        c.failed("Only web links open from Chat".into());
        assert_eq!(c.note.as_deref(), Some("Only web links open from Chat"));
        assert!(!c.retry);
        assert_eq!(c.intent("ask", "retry"), Act::Nothing);
    }

    /// #1163, 5.5: the box's `rev` moves with each change Rust makes on its own (dictated words,
    /// the box emptied, a failed question back) and never with Swift's edits, nor with words that
    /// are only blanks, nor when a failed question finds the box already written in.
    #[test]
    fn the_box_rev_moves_only_with_rusts_own_changes() {
        let mut c = Chat::default();
        c.ask.edited("Hi".into(), 2);
        assert_eq!(c.ask.rev, 0);
        c.ask.insert("there");
        assert_eq!(c.ask.rev, 1);
        c.ask.insert("  ");
        assert_eq!(c.ask.rev, 1);
        c.ask.clear();
        assert_eq!(c.ask.rev, 2);
        c.ask_failed("Lunch?", None, "No connection".into());
        assert_eq!((c.ask.text.as_str(), c.ask.rev), ("Lunch?", 3));
        c.ask_failed("Again?", None, "No connection".into());
        assert_eq!((c.ask.text.as_str(), c.ask.rev), ("Lunch?", 3));
    }

    /// #1176, 5.5: an edit made on text Rust has changed since is left out, so the sent question
    /// does not come back with the letter typed after ↵, and dictated words are not lost to a
    /// letter on its way; the same letter on the new text is taken.
    #[test]
    fn an_edit_on_text_rust_changed_since_is_left_out() {
        let state = |b: &AskBox| (b.text.clone(), b.caret, b.rev, b.seen);
        let mut b = AskBox::default();
        b.typed("hello".into(), 5, 0, 5);
        b.clear();
        b.typed("hellox".into(), 6, 0, 6);
        assert_eq!(state(&b), (String::new(), 0, 1, 5));
        b.typed("x".into(), 1, 1, 7);
        assert_eq!(state(&b), ("x".into(), 1, 1, 7));
        b.insert("two words");
        b.typed("xy".into(), 2, 1, 8);
        assert_eq!(state(&b), ("x two words".into(), 11, 2, 7));
    }

    /// Spec 1049 5.5: dictated words go in at the caret (a UTF-16 offset), with a space between
    /// them and the words on either side, and the caret after them; an edit's caret past the end
    /// is the end, and one inside a surrogate pair moves past it.
    #[test]
    fn dictated_words_go_in_at_the_caret() {
        let mut b = AskBox::default();
        b.insert("Hello");
        assert_eq!((b.text.as_str(), b.caret), ("Hello", 5));
        b.edited("Ask about lunch".into(), 3);
        b.insert(" the team ");
        assert_eq!((b.text.as_str(), b.caret), ("Ask the team about lunch", 12));
        b.edited("😀x".into(), 99);
        assert_eq!(b.caret, 3);
        b.edited("😀x".into(), 1);
        b.insert("hi");
        assert_eq!(b.text, "😀 hi x");
        b.edited("end ".into(), 4);
        b.insert("now");
        assert_eq!((b.text.as_str(), b.caret), ("end now", 7));
        b.insert("   ");
        assert_eq!(b.text, "end now");
        b.clear();
        assert_eq!((b.text.as_str(), b.caret), ("", 0));
    }

    /// Spec 1049 5.7 (owner, 20 December 2026: "an answer keeps streaming after the close"): the
    /// close empties the box and forgets New, but keeps the question still coming, and its answer
    /// still streams into it; the next opening clears the lines and keeps it.
    #[test]
    fn an_answer_keeps_streaming_across_a_close() {
        let mut c = with(thread(9, vec![]));
        c.asked("Q", Some(9));
        c.ask.edited("draft".into(), 5);
        c.closed();
        assert_eq!(c.ask.text, "");
        assert!(c.progress(9, "Still coming"));
        c.copied();
        c.opened();
        assert_eq!(c.info, None);
        assert_eq!(
            c.view().turns.last().map(|t| t.state.clone()).as_deref(),
            Some("streaming")
        );
    }

    /// Spec 1049 5.7 (R-9, as To do's reads): a read that started earlier and ends later never
    /// replaces a newer one, so the thread shown is always the newest read's.
    #[test]
    fn a_stale_read_never_replaces_a_newer_one() {
        let mut c = Chat::default();
        let older = c.next_read();
        let newer = c.next_read();
        c.answered(newer, Ok(Some(thread(10, vec![]))));
        c.answered(older, Ok(Some(thread(9, vec![]))));
        assert_eq!(c.continuing(), Some(10), "the older read came last");
        let first = c.next_read();
        c.answered(first, Ok(Some(thread(11, vec![]))));
        let second = c.next_read();
        c.answered(second, Ok(Some(thread(12, vec![]))));
        assert_eq!(c.continuing(), Some(12), "reads taken in turn each show");
    }

    /// Spec 1049 5.5: a failed ask keeps its red line and Retry when the thread is read again
    /// meanwhile (a switch to Chat reads it); only a failed read's line goes with a good read.
    #[test]
    fn a_read_keeps_a_failed_ask_s_retry() {
        let mut c = with(thread(9, vec![]));
        c.asked("What now?", Some(9));
        c.ask_failed("What now?", Some(9), "No connection".into());
        c.read(Ok(Some(thread(9, vec![]))));
        assert_eq!((c.note.as_deref(), c.retry), (Some("No connection"), true));
        let mut c = with(thread(9, vec![]));
        c.failed("Couldn't copy.".into());
        c.read(Ok(Some(thread(9, vec![]))));
        assert_eq!(
            c.note.as_deref(),
            Some("Couldn't copy."),
            "a read clears only its own failure"
        );
    }

    /// Spec 1049 AC-7 (5.7): each turn's state, as Home's Chat names it (`chats::TurnView`), is
    /// the turn's state on the panel; a name this build does not know is none of them. macOS only:
    /// `chats` and the history store build only there.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_turn_s_state_is_the_one_home_s_chat_names() {
        use hyperme_platform::history::{Turn as Kept, TurnState};
        for (state, asked) in [
            (TurnState::Asking, Asked::Asking),
            (TurnState::Answered, Asked::Answered),
            (TurnState::Failed, Asked::Failed),
        ] {
            let view = crate::chats::TurnView::from(Kept {
                id: 1,
                asked_ms: 0,
                question: "Q".into(),
                answer: None,
                state,
                message: None,
                model: None,
                has_audio: false,
                used: Vec::new(),
                note: None,
            });
            assert_eq!(Asked::named(&view.state), Some(asked), "{}", view.state);
        }
        assert_eq!(Asked::named("stopped"), None);
    }

    /// Spec 1049 5.5 (spec 391 R-26): an opening clears the quiet line under the box only while
    /// no dictation into it runs; "Listening…" stays while one does.
    #[test]
    fn an_opening_keeps_a_running_dictation_s_line() {
        let mut c = Chat::default();
        c.dictation_line("Nothing heard".into(), false);
        c.opened();
        assert_eq!(c.ask.line, "");
        c.ask.phase = Phase::Listening;
        c.dictation_line("Listening…".into(), false);
        c.opened();
        assert_eq!(c.ask.line, "Listening…");
    }
}
