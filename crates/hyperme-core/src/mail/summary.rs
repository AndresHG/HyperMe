//! Summaries in Chat (specs/381-mail-triage, slice 5: R-21 to R-23b, R-27): the
//! `summarize_mail` tool and the `draft_reply` label, the local finder that names the thread
//! from the words said, and the one builder of the summary and follow-up requests.
//!
//! The model never picks a thread (P-3): the finder matches the words against the mail cache,
//! and a tie is shown to the user as choices. The request holds the thread's last messages,
//! each wrapped as data ([`crate::mail::wrap`]); it goes to the answers model alone, with no
//! tools ([`crate::chat::Answers::answer_mail`]).

use serde_json::json;
use time::{Date, Duration, UtcDateTime};

use crate::chat::Message;
use crate::commands::day::folded_words;
use crate::commands::tools::{ToolClass, ToolRegistry, object, text};
use crate::mail::{MailParts, draft, wrap};
use crate::people;
use crate::sync::MailMeta;

/// The built-in tool for "Hyper, summarize the mail from …" (R-21).
pub const SUMMARIZE_MAIL: &str = "summarize_mail";

/// The built-in tool and classifier label for a draft asked in a mail thread in Chat (R-23),
/// offered only there.
pub const DRAFT_REPLY: &str = "draft_reply";

/// The keyword row of "summarize the mail from …" in the commands config.
pub const SUMMARY_ROW: &str = "mail";

/// How far back the finder looks: the mail cache's two weeks (R-21).
pub const LOOKBACK: Duration = Duration::days(14);

/// The most threads a choice card shows (spec 27, R-24: 1, 2, 3).
pub const MAX_CHOICES: usize = 3;

/// Words of the request that name no thread: "summarize the mail from", "resume el correo
/// de", "give me a summary of the email about" (issue 644), so the whole request names its
/// thread when stage 3 gave no words.
const FILLER: [&str; 38] = [
    "the",
    "a",
    "an",
    "mail",
    "mails",
    "email",
    "emails",
    "e",
    "from",
    "about",
    "of",
    "on",
    "thread",
    "message",
    "my",
    "de",
    "del",
    "el",
    "la",
    "los",
    "las",
    "un",
    "una",
    "correo",
    "correos",
    "sobre",
    "hilo",
    "mi",
    "summarize",
    "summarise",
    "resume",
    "resumeme",
    "resumen",
    "hazme",
    "summary",
    "give",
    "me",
    "please",
];

/// What the finder found (R-21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found<'a> {
    /// No cached thread matches.
    None,
    One(&'a MailMeta),
    /// A tie: the choices, newest first, at most [`MAX_CHOICES`].
    Several(Vec<&'a MailMeta>),
}

/// Finds the thread `words` name among `threads`, the cached threads, as of `now` (R-21): every
/// word that is not filler must be a word of the sender's name or address, or of the subject,
/// with case, accents and punctuation folded as the people resolver folds them (#353). A
/// thread whose sender matches outranks one that matches by its subject alone; a tie among the
/// best gives the choices, newest first. Local and pure: no model, no read.
pub fn find<'a>(words: &str, threads: &'a [MailMeta], now: UtcDateTime) -> Found<'a> {
    let said: Vec<String> = folded_words(words)
        .into_iter()
        .filter(|w| names(w))
        .collect();
    if said.is_empty() {
        return Found::None;
    }
    let since = now - LOOKBACK;
    let mut matched: Vec<(&MailMeta, bool)> = threads
        .iter()
        .filter(|t| t.received_at >= since)
        .filter_map(|thread| {
            let sender = people::name_words(&thread.sender);
            let subject = folded_words(&thread.subject);
            let all = said
                .iter()
                .all(|w| sender.contains(w) || subject.contains(w));
            all.then(|| (thread, said.iter().any(|w| sender.contains(w))))
        })
        .collect();
    let best = matched.iter().any(|(_, by_sender)| *by_sender);
    matched.retain(|(_, by_sender)| *by_sender == best);
    matched.sort_by_key(|(t, _)| std::cmp::Reverse(t.received_at));
    let mut found: Vec<&MailMeta> = matched.into_iter().map(|(t, _)| t).collect();
    match found.len() {
        0 => Found::None,
        1 => Found::One(found.remove(0)),
        _ => {
            found.truncate(MAX_CHOICES);
            Found::Several(found)
        }
    }
}

/// Whether `folded`, one folded word of a request, may name a thread: not filler, and not a
/// lone letter ("Alex's" splits into "alex" and "s"), though a digit may.
fn names(folded: &str) -> bool {
    !FILLER.contains(&folded)
        && (folded.chars().count() > 1 || folded.chars().all(|c| c.is_ascii_digit()))
}

/// The words a mail search gets when nothing cached matches (issue 644, AC-8): the user's own
/// words that [`find`] would match, lower case with their accents, and nothing else, so no
/// filler and no search operator (`from:`, `-`, quotes; a lower-case "or" is a plain word).
pub fn search_words(words: &str) -> Vec<String> {
    words
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .filter(|w| folded_words(w).iter().all(|f| names(f)))
        .collect()
}

/// Where a summary's thread was found (R-21; issue 644, AC-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Located {
    /// Nothing matches; `gmail`: the mail service was searched too.
    None {
        gmail: bool,
    },
    One(MailMeta),
    /// The choices, newest first, at most [`MAX_CHOICES`].
    Several(Vec<MailMeta>),
}

/// Finds the thread `words` name (R-21; issue 644, AC-8): first among `cached` with [`find`];
/// when nothing there matches, once in the mail service with [`search_words`], through
/// `search`, which answers `None` when it could not search. Its threads are taken as found
/// there (sender, subject or text), newest first. Asks no model.
pub async fn locate<F, Fut>(
    words: &str,
    cached: &[MailMeta],
    now: UtcDateTime,
    search: F,
) -> Located
where
    F: FnOnce(Vec<String>) -> Fut,
    Fut: std::future::Future<Output = Option<Vec<MailMeta>>>,
{
    match find(words, cached, now) {
        Found::One(thread) => return Located::One(thread.clone()),
        Found::Several(threads) => {
            return Located::Several(threads.into_iter().cloned().collect());
        }
        Found::None => {}
    }
    let said = search_words(words);
    if said.is_empty() {
        return Located::None { gmail: false };
    }
    let Some(mut found) = search(said).await else {
        return Located::None { gmail: false };
    };
    found.sort_by_key(|t| std::cmp::Reverse(t.received_at));
    found.truncate(MAX_CHOICES);
    match found.len() {
        0 => Located::None { gmail: true },
        1 => Located::One(found.remove(0)),
        _ => Located::Several(found),
    }
}

/// The line when nothing matches (R-21; issue 644, AC-8, AC-10): what was searched, Gmail's
/// inbox for two weeks, or only this Mac when Gmail could not be searched.
pub fn no_match_line(words: &str, gmail: bool) -> String {
    let words = words.trim();
    if gmail {
        format!("No mail matches \u{2018}{words}\u{2019} in your inbox in the last two weeks")
    } else {
        format!(
            "No mail matches \u{2018}{words}\u{2019} on this Mac, and Gmail couldn\u{2019}t be searched"
        )
    }
}

/// A thread as the Chat list and the choice card name it: the sender (the address when it has
/// no name) and the subject (R-22).
pub fn title(thread: &MailMeta) -> String {
    let sender = thread
        .sender
        .name
        .clone()
        .or_else(|| thread.sender.address.clone())
        .unwrap_or_default();
    format!("{sender} · {}", thread.subject)
}

/// What a mail request in Chat is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The first turn: a short summary (R-22).
    Summary,
    /// A question in the mail thread, answered from the thread read again (R-23).
    FollowUp,
}

/// Everything one summary or follow-up request is made from.
#[derive(Debug, Clone, Copy)]
pub struct SummaryAsk<'a> {
    /// The thread's last messages; the earlier turns of the chat; the words said or typed in
    /// this command or follow-up (never a summary or answer the model wrote).
    pub parts: MailParts<'a>,
    pub kind: Kind,
    pub today: Date,
}

/// The summary or follow-up request (R-22, R-23, R-25, R-16, R-27): one system message with the
/// rules and no mail, and one user message with each message wrapped as data, the earlier turns
/// in their data wrapper and the user's words between their own tags.
pub fn request(ask: &SummaryAsk<'_>) -> Vec<Message> {
    let wrapped = wrap(&ask.parts);
    let language = draft::language_line(draft::language(ask.parts.messages, ask.parts.words));
    let (task, ending) = match ask.kind {
        Kind::Summary => (
            "You summarize an email thread for the user. Write a short summary: who wrote, what \
             they ask or tell, and any date, amount, place or decision the thread holds. Never \
             add a fact the thread does not hold. A few sentences.",
            "Summarize the thread.",
        ),
        Kind::FollowUp => (
            "You answer the user's question about an email thread, only from the thread and the \
             earlier turns of this chat. When they do not say, say so. A few sentences.",
            "Answer the question.",
        ),
    };
    let system = format!(
        "{task} Today is {today}.\n\
         Write plain text: no Markdown, no HTML, no links as markup.\n\
         You cannot send, change or create anything: never say you did.\n\
         {language}\n\
         {note}",
        today = ask.today,
        note = wrapped.note,
    );
    let mut user: Vec<String> = wrapped.mail;
    user.extend(wrapped.turns);
    user.extend(wrapped.words);
    user.push(ending.to_owned());
    vec![Message::System(system), Message::User(user.join("\n\n"))]
}

impl ToolRegistry {
    /// Adds `summarize_mail` while the 0.3 preview is on (R-1, R-21). Stage 3 fills only the
    /// words that name the thread and the language: never a thread id (P-3).
    pub fn with_mail(self, v0_3: bool) -> ToolRegistry {
        if !v0_3 {
            return self;
        }
        let schema = object(
            vec![
                text(
                    "thread",
                    "Who or what the mail is about, as said: the sender's name or the subject's \
                     words.",
                ),
                (
                    "language".to_owned(),
                    json!({"type": "string", "enum": ["en", "es"], "description": "Only when the user named the summary's language."}),
                ),
            ],
            &["thread"],
        );
        self.with_built_in(
            SUMMARIZE_MAIL,
            "Summarize one email thread in Chat.",
            schema,
            ToolClass::Read,
        )
    }

    /// Adds `draft_reply`, only for a follow-up in a mail thread in Chat (R-23). It has no
    /// fields: the thread is the chat's, and the words are the follow-up's.
    pub fn with_draft_reply(self) -> ToolRegistry {
        self.with_built_in(
            DRAFT_REPLY,
            "Write a reply draft to this chat's email thread, shown for review.",
            object(vec![], &[]),
            ToolClass::Outside,
        )
    }
}
