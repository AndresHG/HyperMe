//! Chat's threads (spec 271, R-9, R-19 to R-22), kept in the history database beside the
//! dictations so they share its size limit (R-19a), under Chat's own retention (CH-5).
//!
//! A spoken question is recorded as every dictation is; when the router sends it to Chat, its
//! audio moves to the turn and its history item goes (spec 27, R-28 as amended 29 November
//! 2026), so the thread is the only place the question's text and audio are kept. The audio
//! stays until the answer arrives, and afterwards only while dictation history is on (R-20).

use std::path::PathBuf;

use hyperme_core::agent::access::Stored;
use hyperme_core::agent::label::{Label, Mark, Used};
use hyperme_core::config::{self, Retention};
use hyperme_core::outgoing::{OTHERS, SEARCHES};
use hyperme_core::traits::{DictationId, Error, ErrorKind};
use rusqlite::{Connection, params};

use super::{DAY_MS, FAILED_KEPT_MS, HEADER_BYTES, SqliteHistory, error, fold, wav_file};

pub type ThreadId = i64;
pub type TurnId = i64;
/// One card waiting on a chat. Never used again while HyperMe runs.
pub type HoldId = u64;

/// Chat's own retention (spec 271, R-19, CH-5): defaults match dictation history's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatSettings {
    /// **Keep chats**: threads stay after the answer card closes.
    pub keep: bool,
    pub retention: Retention,
}

impl Default for ChatSettings {
    fn default() -> Self {
        ChatSettings {
            keep: true,
            retention: Retention::Days(30),
        }
    }
}

impl ChatSettings {
    pub fn from_config(history: &config::History) -> Self {
        ChatSettings {
            keep: history.keep_chats,
            retention: history.chats_retention_days,
        }
    }
}

/// Where a turn stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnState {
    /// Asked, no answer yet.
    Asking,
    Answered,
    /// The answer failed or passed its deadline (R-24); the question stays.
    Failed,
}

impl TurnState {
    fn as_str(self) -> &'static str {
        match self {
            TurnState::Asking => "asking",
            TurnState::Answered => "answered",
            TurnState::Failed => "failed",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "answered" => TurnState::Answered,
            "failed" => TurnState::Failed,
            _ => TurnState::Asking,
        }
    }
}

/// One row of Chat's list (R-8): a thread with its first question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub id: ThreadId,
    pub started_ms: i64,
    /// When its last turn was asked: the list's order and the retention clock.
    pub updated_ms: i64,
    pub question: String,
    pub turns: usize,
    /// The sender and subject of the mail thread it is tied to (spec 381 R-22).
    pub title: Option<String>,
    /// Tied to a mail thread (spec 381): Chat shows it as plain text (R-27).
    pub mail: bool,
    /// The agent's (spec 922, R-22): plain text too (R-30).
    pub agent: bool,
}

/// The mail thread a Chat thread is tied to, because it started from its summary (spec 381,
/// R-22): the account (`google:personal`) and the thread's id. Never any mail text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailRef {
    pub account: String,
    pub thread: String,
}

/// How long a mail thread in Chat is kept at most: the mail cache's 14 days (spec 381, R-31).
pub const MAIL_KEPT_MS: i64 = 14 * DAY_MS;

/// One question and its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub id: TurnId,
    pub asked_ms: i64,
    pub question: String,
    pub answer: Option<String>,
    pub state: TurnState,
    pub message: Option<String>,
    /// The model that answered, for Switch model (R-12).
    pub model: Option<String>,
    pub has_audio: bool,
    /// What an answer of the agent's used (spec 922, R-21); empty for any other.
    pub used: Vec<Used>,
    /// What HyperMe says under an answer of the agent's, such as an account it could not read:
    /// shown with it, and never sent to a model with it (spec 922, R-14).
    pub note: Option<String>,
}

impl Turn {
    /// The answer as it shows, HyperMe's own note under it.
    pub fn shown_answer(&self) -> Option<String> {
        let answer = self.answer.as_ref()?;
        Some(with_note(answer, self.note.as_deref()))
    }
}

/// `answer` with `note` under it.
pub fn with_note(answer: &str, note: Option<&str>) -> String {
    match note {
        Some(note) => format!("{answer}\n\n{note}"),
        None => answer.to_owned(),
    }
}

pub(super) fn create(db: &Connection) -> Result<(), Error> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS chat_threads (
            id INTEGER PRIMARY KEY,
            started_ms INTEGER NOT NULL,
            updated_ms INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS chat_threads_updated ON chat_threads (updated_ms, id);
        CREATE TABLE IF NOT EXISTS chat_turns (
            id INTEGER PRIMARY KEY,
            thread_id INTEGER NOT NULL,
            asked_ms INTEGER NOT NULL,
            finished_ms INTEGER,
            question TEXT NOT NULL,
            answer TEXT,
            state TEXT NOT NULL CHECK (state IN ('asking', 'answered', 'failed')),
            message TEXT,
            model TEXT,
            audio_bytes INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS chat_turns_thread ON chat_turns (thread_id, id);",
    )
    .map_err(|e| error(format!("creating the chat tables: {e}")))?;
    // Spec 381 slice 5: a thread tied to a mail thread (R-22) and when it goes (R-31). Spec 922,
    // R-22: the agent's mark, the label and the accounts read, what an answer used and its note;
    // R-19: how many words not his have left, which, the accounts that gave text, and the searches made.
    // Additive, so tables made before them get them; old rows stay `NULL`.
    for (table, column, kind) in [
        ("chat_threads", "title", "TEXT"),
        ("chat_threads", "mail_account", "TEXT"),
        ("chat_threads", "mail_thread", "TEXT"),
        ("chat_threads", "expires_ms", "INTEGER"),
        ("chat_threads", "agent", "INTEGER"),
        ("chat_threads", "label", "TEXT"),
        ("chat_threads", "sources", "TEXT"),
        ("chat_threads", "others", "INTEGER"),
        ("chat_threads", "left_words", "TEXT"),
        ("chat_threads", "gave", "TEXT"),
        ("chat_threads", "searches", "INTEGER"),
        ("chat_turns", "used", "TEXT"),
        ("chat_turns", "note", "TEXT"),
    ] {
        let has: bool = db
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
                [table, column],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|e| error(format!("creating the chat tables: {e}")))?
            > 0;
        if !has {
            db.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"))
                .map_err(|e| error(format!("creating the chat tables: {e}")))?;
        }
    }
    Ok(())
}

const TURN_COLUMNS: &str =
    "id, asked_ms, question, answer, state, message, model, audio_bytes, used, note";

const THREAD_SELECT: &str = "SELECT t.id, t.started_ms, t.updated_ms,
        (SELECT question FROM chat_turns WHERE thread_id = t.id ORDER BY id LIMIT 1),
        (SELECT COUNT(*) FROM chat_turns WHERE thread_id = t.id),
        t.title, t.mail_thread IS NOT NULL, t.agent IS 1
     FROM chat_threads t";

/// A row of [`THREAD_SELECT`] as a [`Thread`].
fn thread_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Thread> {
    Ok(Thread {
        id: r.get(0)?,
        started_ms: r.get(1)?,
        updated_ms: r.get(2)?,
        question: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
        turns: r.get::<_, i64>(4)? as usize,
        title: r.get(5)?,
        mail: r.get(6)?,
        agent: r.get(7)?,
    })
}

impl SqliteHistory {
    fn turn_audio_path(&self, turn: TurnId) -> PathBuf {
        self.dir.join("audio").join(format!("q-{turn}.wav"))
    }

    /// Sets Chat's retention (R-19) and applies it at once.
    pub fn set_chat_settings(&mut self, chat: ChatSettings) -> Result<(), Error> {
        self.chat = chat;
        self.cleanup()
    }

    /// Adds a question to `thread`, or to a new thread. `from` is the dictation the question was
    /// spoken in: its audio moves to the turn and its history item goes (R-9). All or nothing:
    /// the rows change in one transaction and the audio file moves last, so a failure leaves the
    /// dictation as it was and no thread behind.
    pub fn ask(
        &mut self,
        thread: Option<ThreadId>,
        question: &str,
        from: Option<DictationId>,
    ) -> Result<(ThreadId, TurnId), Error> {
        self.add_turn(thread, question, from, None)
    }

    /// As [`ask`](Self::ask), with the answer already known: a question answered on the Mac,
    /// such as "what's on today?" (R-6). Question and answer are kept in the same step, so no
    /// turn is ever left waiting; with history off the audio goes at once (R-20).
    pub fn ask_answered(
        &mut self,
        thread: Option<ThreadId>,
        question: &str,
        from: Option<DictationId>,
        answer: &str,
    ) -> Result<(ThreadId, TurnId), Error> {
        let (thread, turn) = self.add_turn(thread, question, from, Some(answer))?;
        if !self.settings.enabled {
            self.drop_turn_audio(turn)?;
        }
        self.cleanup()?;
        Ok((thread, turn))
    }

    fn add_turn(
        &mut self,
        thread: Option<ThreadId>,
        question: &str,
        from: Option<DictationId>,
        answer: Option<&str>,
    ) -> Result<(ThreadId, TurnId), Error> {
        let now = (self.now)();
        if let Some(dictation) = from {
            self.finalize(dictation)?;
        }
        let tx = Self::sql(self.db.unchecked_transaction())?;
        let thread = match thread {
            Some(id) => {
                let changed = Self::sql(tx.execute(
                    "UPDATE chat_threads SET updated_ms = ?2 WHERE id = ?1",
                    params![id, now],
                ))?;
                if changed == 0 {
                    return Err(Error {
                        kind: ErrorKind::Device,
                        message: "Its chat was deleted".to_owned(),
                    });
                }
                id
            }
            None => {
                Self::sql(tx.execute(
                    "INSERT INTO chat_threads (id, started_ms, updated_ms)
                     SELECT max(?2, ifnull(max(id), 0)) + 1, ?1, ?1 FROM chat_threads",
                    params![now, self.last_chat],
                ))?;
                tx.last_insert_rowid()
            }
        };
        let state = if answer.is_some() {
            TurnState::Answered
        } else {
            TurnState::Asking
        };
        Self::sql(tx.execute(
            "INSERT INTO chat_turns (id, thread_id, asked_ms, question, state, answer, finished_ms)
             SELECT max(?6, ifnull(max(id), 0)) + 1, ?1, ?2, ?3, ?4, ?5,
             CASE WHEN ?5 IS NULL THEN NULL ELSE ?2 END FROM chat_turns",
            params![
                thread,
                now,
                question,
                state.as_str(),
                answer,
                self.last_turn
            ],
        ))?;
        let turn = tx.last_insert_rowid();
        let mut moved = None;
        if let Some(dictation) = from {
            let source = self.audio_path(dictation);
            let bytes = std::fs::metadata(&source).map_or(0, |m| m.len());
            if bytes > 0 {
                Self::sql(tx.execute(
                    "UPDATE chat_turns SET audio_bytes = ?2 WHERE id = ?1",
                    params![turn, bytes as i64],
                ))?;
            }
            Self::sql(tx.execute("DELETE FROM dictations WHERE id = ?1", params![dictation]))?;
            if bytes > 0 {
                let target = self.turn_audio_path(turn);
                // Dropping `tx` on this error rolls the rows back.
                std::fs::rename(&source, &target)
                    .map_err(|e| error(format!("moving the question's audio: {e}")))?;
                moved = Some((target, source));
            }
        }
        if let Err(e) = tx.commit() {
            if let Some((target, source)) = moved {
                let _ = std::fs::rename(target, source);
            }
            return Err(error(format!("index: {e}")));
        }
        self.last_chat = self.last_chat.max(thread);
        self.last_turn = turn;
        if let Some(dictation) = from {
            self.words_went();
            self.writers.remove(&dictation);
            // A dictation with no audio left a header-only file, if any.
            if moved.is_none() {
                self.remove_audio_file(self.audio_path(dictation))?;
            }
        }
        self.open_thread = Some(thread);
        // Spec 235, R-1: a question asked counts in today's totals; a failure to count never
        // fails the question.
        let _ = self.record_question();
        Ok((thread, turn))
    }

    /// The answer arrived (R-1). With history off, the question's audio goes now (R-20).
    pub fn answered(
        &mut self,
        turn: TurnId,
        answer: &str,
        model: Option<&str>,
    ) -> Result<(), Error> {
        let now = (self.now)();
        self.finish_turn(turn, TurnState::Answered, Some(answer), None, model, now)?;
        if !self.settings.enabled {
            self.drop_turn_audio(turn)?;
        }
        self.cleanup()
    }

    /// A question still being answered in an earlier run was cut off by a crash or a quit: it
    /// failed, and stays to be asked again (R-24).
    pub(super) fn recover_turns(&mut self) -> Result<(), Error> {
        let now = (self.now)();
        Self::sql(self.db.execute(
            "UPDATE chat_turns SET state = 'failed', finished_ms = ?1,
             message = 'HyperMe stopped while answering' WHERE state = 'asking'",
            params![now],
        ))?;
        Ok(())
    }

    /// The answer failed or passed its deadline (R-24): the question and the failure stay, and
    /// the audio stays for Retry.
    pub fn turn_failed(&mut self, turn: TurnId, message: &str) -> Result<(), Error> {
        let now = (self.now)();
        self.finish_turn(turn, TurnState::Failed, None, Some(message), None, now)?;
        self.cleanup()
    }

    fn finish_turn(
        &mut self,
        turn: TurnId,
        state: TurnState,
        answer: Option<&str>,
        message: Option<&str>,
        model: Option<&str>,
        now: i64,
    ) -> Result<(), Error> {
        let changed = Self::sql(self.db.execute(
            "UPDATE chat_turns SET state = ?2, answer = ?3, message = ?4, model = ?5, finished_ms = ?6
             WHERE id = ?1",
            params![turn, state.as_str(), answer, message, model, now],
        ))?;
        if changed == 0 {
            return Err(error(format!("no turn {turn}")));
        }
        Ok(())
    }

    /// Whether **Keep chats** is on.
    pub fn keeps_chats(&self) -> bool {
        self.chat.keep
    }

    /// The answer card closed (R-4). With Keep chats off, its thread goes (R-20).
    pub fn card_closed(&mut self, thread: ThreadId) -> Result<(), Error> {
        if self.open_thread == Some(thread) {
            self.open_thread = None;
        }
        if self.chat.keep || self.holds(thread) {
            return Ok(());
        }
        self.delete_thread(thread)
    }

    /// Holds the chat of the agent's `turn` while the card of the change it prepared waits (spec 922,
    /// R-22). `None` when the turn is gone: then there is nothing to show a card for.
    pub fn hold_chat(&mut self, thread: ThreadId, turn: TurnId) -> Result<Option<HoldId>, Error> {
        let found = self.ids(
            "SELECT t.thread_id FROM chat_turns t JOIN chat_threads c ON c.id = t.thread_id
             WHERE t.id = ?1 AND t.state = 'answered' AND c.agent = 1",
            turn,
        )?;
        if found != [thread] {
            return Ok(None);
        }
        self.last_hold += 1;
        self.held.insert(self.last_hold, (thread, turn));
        Ok(Some(self.last_hold))
    }

    /// Whether the chat held as `hold` was not deleted since.
    pub fn still_holds(&self, hold: HoldId) -> bool {
        self.held.contains_key(&hold)
    }

    fn holds(&self, thread: ThreadId) -> bool {
        self.held.values().any(|(held, _)| *held == thread)
    }

    /// Puts `said`, how its change ended, in place of what the turn of `hold` says. Nothing when its chat
    /// was deleted, or Regenerate took the turn.
    pub fn say_ended(&mut self, hold: HoldId, said: &str) -> Result<(), Error> {
        let Some((thread, turn)) = self.held.get(&hold) else {
            return Ok(());
        };
        Self::sql(self.db.execute(
            "UPDATE chat_turns SET answer = ?3 WHERE id = ?1 AND thread_id = ?2",
            params![turn, thread, said],
        ))?;
        Ok(())
    }

    /// Puts `note` under the newest answer of the chat of `hold`, once, when the turn that would say how its
    /// change ended is gone: Regenerate took it meanwhile.
    pub fn note_ended(&mut self, hold: HoldId, note: &str) -> Result<(), Error> {
        let Some((thread, turn)) = self.held.get(&hold) else {
            return Ok(());
        };
        let noted = self.db.execute(
            "UPDATE chat_turns SET note = coalesce(note || char(10, 10), '') || ?3
             WHERE id = (SELECT max(id) FROM chat_turns WHERE thread_id = ?2 AND state = 'answered')
             AND ?1 NOT IN (SELECT id FROM chat_turns WHERE thread_id = ?2) AND ifnull(instr(note, ?3), 0) = 0",
            params![turn, thread, note],
        );
        Self::sql(noted).map(|_| ())
    }

    /// [`say_ended`](Self::say_ended), with the card gone for good: whether or not that could be written,
    /// nothing holds the chat for it any more. With Keep chats off, the chat goes with the last card of it,
    /// or when its answer card closes, if that is still open.
    pub fn let_go(&mut self, hold: HoldId, said: &str) -> Result<(), Error> {
        let said = self.say_ended(hold, said);
        let Some((thread, _)) = self.held.remove(&hold) else {
            return said;
        };
        if self.chat.keep || self.holds(thread) || self.open_thread == Some(thread) {
            return said;
        }
        said.and(self.delete_thread(thread))
    }

    /// Ties `thread` to the mail thread `mail` it summarises, titled with the sender and
    /// subject (spec 381, R-22). It goes [`MAIL_KEPT_MS`] after it started, or sooner under
    /// Chat's own days (R-31).
    pub fn tie_mail(&mut self, thread: ThreadId, mail: &MailRef, title: &str) -> Result<(), Error> {
        let changed = Self::sql(self.db.execute(
            "UPDATE chat_threads SET title = ?2, mail_account = ?3, mail_thread = ?4,
             expires_ms = started_ms + ?5 WHERE id = ?1",
            params![thread, title, mail.account, mail.thread, MAIL_KEPT_MS],
        ))?;
        if changed == 0 {
            return Err(error(format!("no thread {thread}")));
        }
        Ok(())
    }

    /// The mail thread `thread` is tied to, if any (spec 381, R-23a).
    pub fn mail_ref(&self, thread: ThreadId) -> Result<Option<MailRef>, Error> {
        let found = self.db.query_row(
            "SELECT mail_account, mail_thread FROM chat_threads WHERE id = ?1",
            params![thread],
            |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?,
                    r.get::<_, Option<String>>(1)?,
                ))
            },
        );
        match found {
            Ok((Some(account), Some(thread))) => Ok(Some(MailRef { account, thread })),
            Ok(_) | Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(error(format!("index: {e}"))),
        }
    }

    /// Makes `thread` the agent's (spec 922, R-22), before anything is read in it: clean, with no
    /// account read, no text given and no word of its own sent (R-19).
    pub fn mark_agent(&mut self, thread: ThreadId) -> Result<(), Error> {
        let changed = Self::sql(self.db.execute(
            "UPDATE chat_threads SET agent = 1, label = ?2, sources = '[]', others = 0,
                 left_words = '[]', gave = '[]', searches = 0
             WHERE id = ?1",
            params![thread, Label::Clean.as_str()],
        ))?;
        if changed == 0 {
            return Err(error(format!("no thread {thread}")));
        }
        Ok(())
    }

    /// What the agent's `thread` has sent and holds (spec 922, R-19): the words he did not say, the
    /// searches and the accounts that gave text, each `None` when it cannot be told, which counts as all
    /// it may send; and every question.
    pub fn stored(&self, thread: ThreadId) -> Result<Stored, Error> {
        type Row = (Option<i64>, Option<String>, Option<i64>, Option<String>);
        let found = self.db.query_row(
            "SELECT others, left_words, searches, gave FROM chat_threads
             WHERE id = ?1 AND agent = 1",
            params![thread],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        );
        let (others, words, searches, gave): Row = match found {
            Err(rusqlite::Error::QueryReturnedNoRows) => Row::default(),
            found => Self::sql(found)?,
        };
        let list = |json: Option<String>| -> Option<Vec<String>> {
            json.and_then(|json| serde_json::from_str(&json).ok())
        };
        Ok(Stored {
            words: list(words).filter(|words| others == Some(words.len() as i64)),
            searches: searches.and_then(|made| usize::try_from(made).ok()),
            questions: self.questions(thread)?,
            gave: list(gave),
        })
    }

    /// Forgets the words that left each of the agent's chats where `gone` says so of one of them (spec 12,
    /// R-19). What left can then not be told, so that chat sends no more words of its own; no count changes.
    pub fn forget_left_words(&mut self, gone: impl Fn(&str) -> bool) -> Result<(), Error> {
        let mut chats = Self::sql(self.db.prepare(
            "SELECT id, left_words FROM chat_threads WHERE left_words IS NOT NULL AND left_words <> '[]'",
        ))?;
        let chats = Self::sql(chats.query_map([], |r| Ok((r.get(0)?, r.get(1)?))))?
            .collect::<Result<Vec<(ThreadId, String)>, _>>();
        for (thread, words) in Self::sql(chats)? {
            let kept: Option<Vec<String>> = serde_json::from_str(&words).ok();
            if kept.is_none_or(|kept| kept.iter().any(|word| gone(word))) {
                Self::sql(self.db.execute(
                    "UPDATE chat_threads SET left_words = NULL WHERE id = ?1",
                    params![thread],
                ))?;
            }
        }
        Ok(())
    }

    /// Counts a search, and its `new` words as sent, before it is (spec 922, R-19). `saw`: those that had
    /// left when they were checked. False, and nothing changes, when others have left since, or when the
    /// words or the search are more than a chat may send in its life. No count is ever lowered.
    pub fn reserve_words(
        &mut self,
        thread: ThreadId,
        saw: &[String],
        new: &[String],
    ) -> Result<bool, Error> {
        let json = |words: &[String]| {
            serde_json::to_string(words).map_err(|e| error(format!("the words: {e}")))
        };
        // One statement, so that two answers of one chat never count from the same words.
        let changed = Self::sql(self.db.execute(
            "UPDATE chat_threads SET searches = searches + 1, others = others + ?2,
                 left_words = CASE WHEN ?2 = 0 THEN left_words ELSE ?3 END
             WHERE id = ?1 AND agent = 1 AND searches < ?6
                 AND (?2 = 0 OR (others + ?2 <= ?4 AND left_words = ?5))",
            params![
                thread,
                new.len() as i64,
                json(&[saw, new].concat())?,
                OTHERS as i64,
                json(saw)?,
                SEARCHES as i64,
            ],
        ))?;
        Ok(changed == 1)
    }

    /// Every question of `thread`, oldest first, whatever became of its answer.
    pub fn questions(&self, thread: ThreadId) -> Result<Vec<String>, Error> {
        let mut query = Self::sql(
            self.db
                .prepare("SELECT question FROM chat_turns WHERE thread_id = ?1 ORDER BY id"),
        )?;
        let rows = Self::sql(query.query_map(params![thread], |r| r.get(0)))?;
        Self::sql(rows.collect())
    }

    /// Something of `source` is about to be read in the agent's `thread` (spec 922, R-22): it is
    /// private from here on, and `source` is one of its accounts; accounts that are not known stay so.
    /// `from_mail`: it goes [`MAIL_KEPT_MS`] after the first such read. Refused in the same statement when
    /// an account of it was signed in again ([`signed_in_again`](Self::signed_in_again)): an answer may
    /// have been under way.
    pub fn read_from(
        &mut self,
        thread: ThreadId,
        source: &str,
        from_mail: bool,
    ) -> Result<(), Error> {
        let goes = from_mail.then(|| (self.now)() + MAIL_KEPT_MS);
        let changed = Self::sql(self.db.execute(
            "UPDATE chat_threads SET label = ?2, expires_ms = COALESCE(expires_ms, ?4),
                 sources = CASE
                     WHEN NOT json_valid(sources) THEN sources
                     WHEN EXISTS (SELECT 1 FROM json_each(sources) WHERE value = ?3) THEN sources
                     ELSE json_insert(sources, '$[#]', ?3)
                 END
             WHERE id = ?1 AND agent = 1 AND COALESCE(sources, '') NOT LIKE '%#earlier\"%'",
            params![thread, Label::Private.as_str(), source, goes],
        ))?;
        if changed == 0 {
            return Err(error(format!("nothing can be read in thread {thread}")));
        }
        Ok(())
    }

    /// Text of `source` is about to reach the model in the agent's `thread` (spec 922, R-19). A list that
    /// is not known stays so.
    pub fn gave(&mut self, thread: ThreadId, source: &str) -> Result<(), Error> {
        let changed = Self::sql(self.db.execute(
            "UPDATE chat_threads SET gave = CASE
                 WHEN NOT json_valid(gave) THEN gave
                 WHEN EXISTS (SELECT 1 FROM json_each(gave) WHERE value = ?2) THEN gave
                 ELSE json_insert(gave, '$[#]', ?2)
             END WHERE id = ?1 AND agent = 1",
            params![thread, source],
        ))?;
        if changed == 0 {
            return Err(error(format!("thread {thread} is not the agent's")));
        }
        Ok(())
    }

    /// Whose `thread` is and what it holds (spec 922, R-22). A thread from before the mark, like
    /// one that is not there, is not the agent's, is private, and its accounts are not known.
    pub fn mark(&self, thread: ThreadId) -> Result<Mark, Error> {
        let found = self.db.query_row(
            "SELECT agent, label, sources FROM chat_threads WHERE id = ?1",
            params![thread],
            |r| {
                Ok(Mark {
                    agent: r.get::<_, Option<bool>>(0)?.unwrap_or(false),
                    label: Label::stored(r.get::<_, Option<String>>(1)?.as_deref()),
                    sources: r
                        .get::<_, Option<String>>(2)?
                        .and_then(|json| serde_json::from_str(&json).ok()),
                })
            },
        );
        match found {
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Mark {
                agent: false,
                label: Label::Private,
                sources: None,
            }),
            found => Self::sql(found),
        }
    }

    /// The agent's answer arrived, with the items it used and HyperMe's `note` (spec 922, R-14,
    /// R-21): as [`answered`](Self::answered).
    pub fn agent_answered(
        &mut self,
        turn: TurnId,
        answer: &str,
        model: &str,
        used: &[Used],
        note: Option<&str>,
    ) -> Result<(), Error> {
        let used = serde_json::to_string(used).map_err(|e| error(format!("the items: {e}")))?;
        // Never written into a thread not the agent's.
        let changed = Self::sql(self.db.execute(
            "UPDATE chat_turns SET used = ?2, note = ?3 WHERE id = ?1
             AND thread_id IN (SELECT id FROM chat_threads WHERE agent = 1)",
            params![turn, used, note],
        ))?;
        if changed == 0 {
            return Err(error(format!("turn {turn} is not the agent's")));
        }
        self.answered(turn, answer, Some(model))
    }

    /// `account` is being signed in again, perhaps to another one under the same name (spec 922,
    /// R-19): each of the agent's threads that read it also holds `<account>#earlier` from here on.
    /// That is never an account in use, so such a thread is not gone on with
    /// ([`Mark::read_only_from`]); it keeps the account's own entry, for a disconnect.
    pub fn signed_in_again(&mut self, account: &str) -> Result<(), Error> {
        Self::sql(self.db.execute(
            "UPDATE chat_threads SET sources = json_insert(sources, '$[#]', ?2)
             WHERE agent = 1 AND CASE WHEN json_valid(sources) THEN
                 EXISTS (SELECT 1 FROM json_each(sources) WHERE value = ?1)
                 AND NOT EXISTS (SELECT 1 FROM json_each(sources) WHERE value = ?2)
             ELSE 0 END",
            params![account, format!("{account}#earlier")],
        ))?;
        Ok(())
    }

    /// The account was disconnected: its mail threads in Chat go now (spec 381, R-31), and the
    /// agent's threads that read it or a to-do that came from it (spec 922, R-22), one whose accounts are
    /// not known included.
    pub fn delete_account_threads(&mut self, account: &str) -> Result<(), Error> {
        let mut threads: Vec<ThreadId> = {
            let mut query = Self::sql(
                self.db
                    .prepare("SELECT id FROM chat_threads WHERE mail_account = ?1"),
            )?;
            let rows = Self::sql(query.query_map(params![account], |r| r.get(0)))?;
            Self::sql(rows.collect())?
        };
        for thread in self.ids("SELECT id FROM chat_threads WHERE agent = ?1", 1)? {
            let sources = self.mark(thread)?.sources;
            let its = |s: &String| s.strip_prefix("#todos:").unwrap_or(s) == account;
            if sources.is_none_or(|sources| sources.iter().any(its)) {
                threads.push(thread);
            }
        }
        for thread in threads {
            self.delete_thread(thread)?;
        }
        Ok(())
    }

    /// A spoken question's audio, while it is kept, for Retry.
    pub fn question_audio(&self, turn: TurnId) -> Result<Vec<i16>, Error> {
        let bytes = std::fs::read(self.turn_audio_path(turn))
            .map_err(|e| error(format!("no audio for question {turn}: {e}")))?;
        Ok(wav_file::samples(&bytes))
    }

    /// The turns of a thread, oldest first; empty for an unknown thread.
    pub fn turns(&self, thread: ThreadId) -> Result<Vec<Turn>, Error> {
        let mut query = Self::sql(self.db.prepare(&format!(
            "SELECT {TURN_COLUMNS} FROM chat_turns WHERE thread_id = ?1 ORDER BY id"
        )))?;
        let rows = Self::sql(query.query_map(params![thread], |r| {
            Ok(Turn {
                id: r.get(0)?,
                asked_ms: r.get(1)?,
                question: r.get(2)?,
                answer: r.get(3)?,
                state: TurnState::parse(&r.get::<_, String>(4)?),
                message: r.get(5)?,
                model: r.get(6)?,
                has_audio: r.get::<_, i64>(7)? as u64 > HEADER_BYTES,
                used: r
                    .get::<_, Option<String>>(8)?
                    .and_then(|json| serde_json::from_str(&json).ok())
                    .unwrap_or_default(),
                note: r.get(9)?,
            })
        }))?;
        let turns: Vec<Turn> = Self::sql(rows.collect())?;
        Ok(turns
            .into_iter()
            .map(|mut t| {
                t.has_audio = t.has_audio && self.turn_audio_path(t.id).exists();
                t
            })
            .collect())
    }

    /// Threads newest first, older than `before` (its `updated_ms` and id), up to `limit` (R-8).
    pub fn threads(
        &self,
        before: Option<(i64, ThreadId)>,
        limit: usize,
    ) -> Result<Vec<Thread>, Error> {
        self.scan_threads(before, limit, |_| Ok(true))
    }

    /// As [`threads`](Self::threads), only those whose questions or answers hold every word of
    /// `query`, ignoring case and accents (R-13).
    pub fn search_threads(
        &self,
        query: &str,
        before: Option<(i64, ThreadId)>,
        limit: usize,
    ) -> Result<Vec<Thread>, Error> {
        let folded = fold(query);
        let words: Vec<&str> = folded.split_whitespace().collect();
        self.scan_threads(before, limit, |thread| {
            let text: String = self
                .turns(thread.id)?
                .iter()
                .map(|t| format!("{} {} ", t.question, t.shown_answer().unwrap_or_default()))
                .collect();
            let text = fold(&text);
            Ok(words.iter().all(|w| text.contains(w)))
        })
    }

    /// One thread by its id, as the list shows it, however old; `None` once deleted (issue 400:
    /// Chat opens an answer card's thread even when it is past the page of 200).
    pub fn thread(&self, thread: ThreadId) -> Result<Option<Thread>, Error> {
        let mut query = Self::sql(self.db.prepare(&format!("{THREAD_SELECT} WHERE t.id = ?1")))?;
        let mut rows = Self::sql(query.query(params![thread]))?;
        match Self::sql(rows.next())? {
            Some(r) => Ok(Some(Self::sql(thread_row(r))?)),
            None => Ok(None),
        }
    }

    fn scan_threads(
        &self,
        before: Option<(i64, ThreadId)>,
        limit: usize,
        mut keep: impl FnMut(&Thread) -> Result<bool, Error>,
    ) -> Result<Vec<Thread>, Error> {
        let (ms, id) = before.unwrap_or((i64::MAX, ThreadId::MAX));
        let mut query = Self::sql(self.db.prepare(&format!(
            "{THREAD_SELECT} WHERE t.updated_ms < ?1 OR (t.updated_ms = ?1 AND t.id < ?2)
             ORDER BY t.updated_ms DESC, t.id DESC"
        )))?;
        let mut rows = Self::sql(query.query(params![ms, id]))?;
        let mut threads = Vec::new();
        while threads.len() < limit {
            let Some(r) = Self::sql(rows.next())? else {
                break;
            };
            let thread = Self::sql(thread_row(r))?;
            if keep(&thread)? {
                threads.push(thread);
            }
        }
        Ok(threads)
    }

    /// Deletes a thread, its turns and their audio (R-21).
    pub fn delete_thread(&mut self, thread: ThreadId) -> Result<(), Error> {
        let turns = self.ids("SELECT id FROM chat_turns WHERE thread_id = ?1", thread)?;
        for turn in turns {
            self.remove_audio_file(self.turn_audio_path(turn))?;
        }
        self.take_away(
            "DELETE FROM chat_turns WHERE thread_id = ?1",
            params![thread],
        )?;
        self.take_away("DELETE FROM chat_threads WHERE id = ?1", params![thread])?;
        self.held.retain(|_, (held, _)| *held != thread);
        Ok(())
    }

    /// Takes one turn back with its audio, for Regenerate (R-12); a thread left with no turn
    /// goes too.
    pub fn delete_turn(&mut self, turn: TurnId) -> Result<(), Error> {
        let thread = self.ids("SELECT thread_id FROM chat_turns WHERE id = ?1", turn)?;
        self.remove_audio_file(self.turn_audio_path(turn))?;
        self.take_away("DELETE FROM chat_turns WHERE id = ?1", params![turn])?;
        for thread in thread {
            let left = self.ids("SELECT id FROM chat_turns WHERE thread_id = ?1", thread)?;
            if left.is_empty() {
                self.delete_thread(thread)?;
            }
        }
        Ok(())
    }

    /// **Clear chats**: every thread and its audio; dictations stay (R-19a).
    pub fn clear_chats(&mut self) -> Result<(), Error> {
        for thread in self.ids("SELECT id FROM chat_threads WHERE ?1 = ?1", 0)? {
            self.delete_thread(thread)?;
        }
        Ok(())
    }

    fn drop_turn_audio(&mut self, turn: TurnId) -> Result<(), Error> {
        self.remove_audio_file(self.turn_audio_path(turn))?;
        Self::sql(self.db.execute(
            "UPDATE chat_turns SET audio_bytes = 0 WHERE id = ?1",
            params![turn],
        ))?;
        Ok(())
    }

    /// The bytes of the questions' audio, counted toward the history's size limit (R-19a).
    pub(super) fn chat_audio_bytes(&self) -> Result<u64, Error> {
        let total: i64 = Self::sql(self.db.query_row(
            "SELECT COALESCE(SUM(audio_bytes), 0) FROM chat_turns",
            [],
            |r| r.get(0),
        ))?;
        Ok(total as u64)
    }

    /// Threads the size limit may remove, oldest first: those holding audio, not waiting for
    /// an answer and not on the open card (R-19a). A thread of text alone frees nothing.
    pub(super) fn threads_by_age(&self) -> Result<Vec<(i64, ThreadId)>, Error> {
        let mut query = Self::sql(self.db.prepare(
            "SELECT t.updated_ms, t.id FROM chat_threads t
             WHERE t.id != ?1
               AND (SELECT COALESCE(SUM(audio_bytes), 0) FROM chat_turns WHERE thread_id = t.id) > 0
               AND NOT EXISTS (SELECT 1 FROM chat_turns WHERE thread_id = t.id AND state = 'asking')
             ORDER BY t.updated_ms, t.id",
        ))?;
        let open = self.open_thread.unwrap_or(-1);
        let rows = Self::sql(query.query_map(params![open], |r| Ok((r.get(0)?, r.get(1)?))))?;
        Self::sql(rows.collect())
    }

    /// Chat's part of the cleanup: Keep chats off leaves no thread but the one whose card is
    /// open and those held for the card of a change, Chat's days apply, and with history off answered
    /// questions keep no audio and failed ones keep it 24 hours, as dictations do.
    pub(super) fn cleanup_chats(&mut self, now: i64) -> Result<(), Error> {
        if !self.chat.keep {
            for thread in self.ids(
                "SELECT id FROM chat_threads WHERE id != ?1",
                self.open_thread.unwrap_or(-1),
            )? {
                if self.holds(thread) {
                    continue;
                }
                self.delete_thread(thread)?;
            }
        } else if let Retention::Days(days) = self.chat.retention {
            let cutoff = now - i64::from(days) * DAY_MS;
            for thread in self.ids("SELECT id FROM chat_threads WHERE updated_ms < ?1", cutoff)? {
                self.delete_thread(thread)?;
            }
        }
        // Spec 381 R-31: a mail thread goes at its own expiry, whatever Chat's days.
        for thread in self.ids(
            "SELECT id FROM chat_threads WHERE expires_ms IS NOT NULL AND expires_ms <= ?1",
            now,
        )? {
            self.delete_thread(thread)?;
        }
        if !self.settings.enabled {
            let expired = self.ids(
                "SELECT id FROM chat_turns WHERE audio_bytes > 0 AND (state = 'answered'
                 OR (state = 'failed' AND finished_ms < ?1))",
                now - FAILED_KEPT_MS,
            )?;
            for turn in expired {
                self.drop_turn_audio(turn)?;
            }
        }
        Ok(())
    }
}
