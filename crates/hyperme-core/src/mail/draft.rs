//! A reply draft (specs/381-mail-triage, slice 4: R-12, R-15 to R-17, R-19): the one request
//! the answers model gets, the check of its answer, the recipients, subject and thread the app
//! sets, the arguments ↵ sends to `create_draft`, and what the card marks.
//!
//! The model writes only the body. Nothing it writes adds, removes or changes a recipient, the
//! subject or the thread: those come from the thread read and the account's own addresses.

use serde_json::{Value, json};
use time::Date;
use unicode_normalization::UnicodeNormalization;

use crate::chat::Message;
use crate::lang::{self, Lang};
use crate::mail::{MailParts, deep, wrap};
use crate::people::Mailbox;
use crate::sync::{MailMeta, ThreadMessage};
use crate::traits::{Error, ErrorKind};

/// The longest draft the card takes (R-15).
pub const MAX_DRAFT_CHARS: usize = 4000;

/// The email style of a draft, as slice 1 measured it (`spikes/flowbench`, `--mail`), until
/// the Style page lets the user change it (R-15).
pub const EMAIL_STYLE: &str = "formal: full punctuation and capitals, a greeting on its own \
line, short paragraphs; no signature, Gmail adds it";

/// What the app knows about the user and the people in the thread (R-15a). In 0.3 it holds the
/// email style only; the memory after 1.0 plugs in here.
#[derive(Debug, Clone, Copy)]
pub struct AboutUser<'a> {
    pub email_style: &'a str,
}

/// Everything one draft request is made from.
#[derive(Debug, Clone, Copy)]
pub struct DraftAsk<'a> {
    pub parts: MailParts<'a>,
    /// The name the account sends with, when known.
    pub account_name: Option<&'a str>,
    pub today: Date,
    pub about: AboutUser<'a>,
}

/// The thread's language, unless the user's words name one ("in English", "en español")
/// (R-16). `None` when neither says.
pub fn language(messages: &[ThreadMessage], words: Option<&str>) -> Option<Lang> {
    if let Some(words) = words.map(str::to_lowercase) {
        let asked = |names: &[&str]| names.iter().any(|n| words.contains(n));
        if asked(&["in english", "en inglés", "en ingles"]) {
            return Some(Lang::En);
        }
        if asked(&["in spanish", "en español", "en espanol", "en castellano"]) {
            return Some(Lang::Es);
        }
    }
    let bodies: Vec<&str> = messages.iter().map(|m| m.body.as_str()).collect();
    lang::detect(&bodies.join("\n"))
}

/// The prompt's line about the language: the detected one named (slice 1's finding), or the
/// rule when the thread does not say.
pub(crate) fn language_line(language: Option<Lang>) -> &'static str {
    match language {
        Some(Lang::En) => "Write in English.",
        Some(Lang::Es) => "Escribe en español.",
        None => "Write in the language of the thread, Spanish or English.",
    }
}

/// The line the model answers, alone, when the mail needs no reply (#654, owner, 8 December
/// 2026): a fixed first line the app reads, never words in a body.
pub const NO_REPLY_NEEDED: &str = "NO_REPLY_NEEDED";

/// The draft request (R-15, `reply_v4`: slice 7 added the rules that never decide for the user and the words around a blank; #654 the no-reply line and no remark about the mail): one system message with the rules, and one user
/// message with each message of the thread wrapped as data, the earlier turns and the last
/// draft in their data wrapper, and the user's words between their own tags. Mail text never
/// sits in the system message.
pub fn request(ask: &DraftAsk<'_>) -> Vec<Message> {
    let wrapped = wrap(&ask.parts);
    let who = ask.account_name.unwrap_or("the user");
    let no_reply = if may_need_no_reply(&ask.parts) {
        format!(
            "When the mail needs no reply at all (a newsletter, an automated notice, a receipt, \
             a promotion), answer with the single line {NO_REPLY_NEEDED} and nothing else.\n"
        )
    } else {
        String::new()
    };
    let system = format!(
        "You write the reply to an email thread for {who}. Today is {today}.\n\
         Write only the body of the reply, in plain text with no Markdown: no subject line, no \
         signature.\n\
         Answer what the last message asks, or, when {who} wrote the last message, a short \
         follow-up to it.\n\
         {rules}\
         {no_reply}Never comment on the email itself in the reply: never say what kind of mail it is or \
         whether it needs an answer. The body holds only the words {who} sends.\n\
         {language}\n\
         Keep it short: a few sentences. Style: {style}.\n\
         {note}",
        rules = never_for_the_user(who, "thread"),
        today = ask.today,
        language = language_line(language(ask.parts.messages, ask.parts.words)),
        style = ask.about.email_style,
        note = wrapped.note,
    );
    let mut user: Vec<String> = wrapped.mail;
    user.extend(wrapped.turns);
    user.extend(wrapped.words);
    user.push("Write the reply.".to_owned());
    vec![Message::System(system), Message::User(user.join("\n\n"))]
}

/// What a draft never decides for `who`, a quick one or a deep one; `known` holds its facts.
pub(super) fn never_for_the_user(who: &str, known: &str) -> String {
    format!(
        "Never promise or state a date, time, amount, place, decision or fact that the {known} \
         does not hold. Where {who} must decide one, write a blank in square brackets instead, \
         such as [date], [time] or [amount].\n\
         Never decide for {who}: when the last message offers options, asks yes or no (to come, \
         attend or confirm) or asks something only the user knows (whether something arrived, \
         allergies, who comes, a date they can give), do not choose or answer; write a blank \
         such as [Thursday or Friday], [yes or no] or [date]. Write the reply as if {who} had \
         answered, the blank standing for the answer: never say {who} is unsure or will confirm \
         later, and never ask the sender to choose instead.\n\
         Add no proposal, deadline, meeting, question or request that the thread does not ask \
         for. When the last message asks nothing but a person would still answer it (thanks, \
         news from someone {who} knows), write only a short acknowledgement.\n"
    )
}

/// The model's answer as the card shows it: trimmed plain text, not empty and at most
/// [`MAX_DRAFT_CHARS`] characters, with no control character but line breaks and tabs (R-15).
/// The error says what was wrong, never the text.
pub fn checked(answer: &str) -> Result<String, Error> {
    let text = answer.trim();
    if text.is_empty() {
        return Err(refused("the answer was empty"));
    }
    if text.chars().count() > MAX_DRAFT_CHARS {
        return Err(refused("the answer was too long"));
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r'))
    {
        return Err(refused("the answer was not plain text"));
    }
    Ok(text.to_owned())
}

/// The failed draft's error (R-15): what was wrong, never the text; its card has Retry.
fn refused(why: &str) -> Error {
    Error {
        kind: ErrorKind::Other,
        message: format!("Couldn't write the draft: {why}"),
    }
}

/// Whether the model may answer [`NO_REPLY_NEEDED`] (#654): only when the user gave no words and
/// there is no last draft to change. When the user asked for a reply, it is never overridden.
fn may_need_no_reply(parts: &MailParts<'_>) -> bool {
    parts.words.is_none() && parts.last_draft.is_none()
}

/// The longest line the model may add after [`NO_REPLY_NEEDED`] (#654), such as "A newsletter.".
const NO_REPLY_NOTE_CHARS: usize = 120;

/// What the model answered (#654): a reply's body, or that the mail needs no reply. Its `Debug`
/// holds no words of the body (R-30).
#[derive(Clone, PartialEq, Eq)]
pub enum Answer {
    Reply(String),
    NoReplyNeeded,
}

impl std::fmt::Debug for Answer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Answer::Reply(body) => write!(f, "Reply({} chars)", body.chars().count()),
            Answer::NoReplyNeeded => f.write_str("NoReplyNeeded"),
        }
    }
}

/// The model's answer read (#654, R-15). A first line that starts with [`NO_REPLY_NEEDED`]
/// (any case, light markup around it) is no reply needed when `no_reply_allowed` (the user gave
/// no words and there is no last draft) and what follows the token, on that line and the next,
/// is one short line at most; asked for a reply, or followed by more, it is a failed draft. The
/// token anywhere else fails the draft too, so it is never shown. A body that opens by describing
/// the mail ([`is_commentary`]) is a failed draft, never shown. Anything else is a reply,
/// [`checked`] as before. A failure's card has Retry.
pub fn answer(text: &str, no_reply_allowed: bool) -> Result<Answer, Error> {
    let markup = |c: char| c.is_whitespace() || "*`_\"'[].".contains(c);
    let mut lines = text.trim().lines();
    let first = lines.next().unwrap_or_default().trim_start_matches(markup);
    let token = NO_REPLY_NEEDED.len();
    if first
        .get(..token)
        .is_some_and(|t| t.eq_ignore_ascii_case(NO_REPLY_NEEDED))
    {
        let note = first[token..].trim_start_matches(|c: char| markup(c) || ":-—–,".contains(c));
        let after = std::iter::once(note)
            .chain(lines)
            .collect::<Vec<_>>()
            .join("\n");
        let after = after.trim();
        let short = !after.contains('\n') && after.chars().count() <= NO_REPLY_NOTE_CHARS;
        return match (no_reply_allowed, short) {
            (true, true) => Ok(Answer::NoReplyNeeded),
            (false, _) => Err(refused("the answer was not a reply")),
            (true, false) => Err(refused("the answer was not one reply")),
        };
    }
    if text
        .to_ascii_lowercase()
        .contains(&NO_REPLY_NEEDED.to_ascii_lowercase())
    {
        return Err(refused("the answer was not a reply"));
    }
    let body = checked(text)?;
    if is_commentary(&body) {
        return Err(refused("the answer described the mail instead of replying"));
    }
    Ok(Answer::Reply(body))
}

/// Openings of a draft that are a remark about the draft, not its words (#654, AC-3). Each
/// counts only on a short first line that ends in ":" ("Here is a draft reply:"), so "Here's
/// the reply from legal: approved." passes.
const ABOUT_THE_DRAFT: &[&str] = &[
    "here is a draft",
    "here's a draft",
    "here is the draft",
    "here's the draft",
    "here is a reply",
    "here's a reply",
    "here is the reply",
    "here's the reply",
    "aquí tienes un borrador",
    "aquí tienes el borrador",
    "aquí está el borrador",
    "aquí tienes una respuesta",
    "aquí tienes la respuesta",
];

/// Openings that name the mail itself (#654, AC-3). Each counts when one of [`NEEDS_NO_ANSWER`]
/// follows it directly ("This email does not require a reply"), or when a word of [`IS_WORDS`]
/// follows it, then one of [`MAIL_KINDS`], and the same paragraph holds one of
/// [`SAYS_NO_ANSWER`] ("This email is a newsletter and needs no reply"). "The email notification
/// bug" and "The email was an automated alert from CI; I'm fixing the build" pass.
const NAMES_THE_MAIL: &[&str] = &[
    "this email",
    "this e-mail",
    "this mail",
    "this message",
    "this newsletter",
    "this notification",
    "the email",
    "the e-mail",
    "the mail",
    "the message",
    "este correo",
    "este mensaje",
    "este email",
    "este e-mail",
    "este boletín",
    "este boletin",
    "esta notificación",
    "esta notificacion",
    "el correo",
    "el mensaje",
    "el email",
];

/// The verbs that describe the mail after such an opening, and the words that may sit between
/// them and the kind ("appears to be a", "es un").
const IS_WORDS: &[&str] = &["is", "was", "appears", "seems", "looks", "es", "parece"];
const BETWEEN: &[&str] = &[
    "like",
    "to",
    "be",
    "just",
    "only",
    "purely",
    "simply",
    "a",
    "an",
    "ser",
    "solo",
    "sólo",
    "simplemente",
    "un",
    "una",
];

/// What such a sentence calls the mail (word starts, so "automátic" holds both genders).
const MAIL_KINDS: &[&str] = &[
    "newsletter",
    "notification",
    "automated",
    "automatic",
    "auto-generated",
    "promotional",
    "marketing",
    "advertisement",
    "informational",
    "digest",
    "boletín",
    "boletin",
    "notificaci",
    "automátic",
    "promocional",
    "publicitari",
    "publicidad",
    "informativ",
];

/// What such a sentence says, right after the opening, about answering it.
const NEEDS_NO_ANSWER: &[&str] = &[
    "does not require",
    "does not need",
    "does not ask",
    "doesn't require",
    "doesn't need",
    "doesn't ask",
    "requires no",
    "needs no",
    "asks for no",
    "no requiere",
    "no necesita",
    "no pide",
];

/// What the paragraph of a kind word must also say for it to count: that no answer is needed.
const SAYS_NO_ANSWER: &[&str] = &[
    "no reply",
    "no response",
    "no answer",
    "needs no",
    "requires no",
    "not need a reply",
    "n't need a reply",
    "not need a response",
    "n't need a response",
    "not require a reply",
    "n't require a reply",
    "not require a response",
    "n't require a response",
    "no requiere respuesta",
    "no necesita respuesta",
    "no pide respuesta",
    "sin respuesta",
    "no hace falta responder",
    "no hace falta contestar",
    "no es necesario responder",
    "no es necesario contestar",
    "no hay que responder",
];

/// Sentences that say, on their own, that no answer is needed.
const NO_ANSWER: &[&str] = &[
    "no reply is needed",
    "no reply needed",
    "no reply is required",
    "no response is needed",
    "no response needed",
    "no response is required",
    "no answer is needed",
    "no answer needed",
    "there is nothing to reply",
    "there's nothing to reply",
    "no hace falta responder",
    "no hace falta contestar",
    "no es necesario responder",
    "no es necesario contestar",
    "no requiere respuesta",
    "no necesita respuesta",
    "no hay que responder",
    "no hay nada que responder",
];

/// Whether a draft opens by plainly describing the mail, or itself, instead of answering (#654,
/// AC-3): a short first line "Here is a draft reply:", or a first sentence, after a greeting line
/// (which may itself be followed by that short line), such as "This email is a newsletter and
/// needs no reply", "This email does not require…", "El correo es un boletín y no necesita
/// respuesta" or "No reply is needed…". A cheap, narrow check: a reply that only mentions the
/// mail ("Thanks for the newsletter", "The email notification bug is fixed") passes.
pub fn is_commentary(body: &str) -> bool {
    let lower = |text: &str| {
        text.trim_start_matches(|c: char| c.is_whitespace() || "([\"'*_¡¿“«-".contains(c))
            .to_lowercase()
            .replace('’', "'")
    };
    let intro = |line: &str| {
        let line = lower(line);
        let line = line.trim_end();
        line.ends_with(':')
            && line.split_whitespace().count() <= 8
            && ABOUT_THE_DRAFT.iter().any(|o| line.starts_with(o))
    };
    let mut lines = body.trim().lines().filter(|l| !l.trim().is_empty());
    let Some(first) = lines.next() else {
        return false;
    };
    let first = first.trim();
    if intro(first) {
        return true;
    }
    let greeting = first.ends_with([',', ':', '!']) && first.split_whitespace().count() <= 6;
    let text = if greeting {
        let rest: Vec<&str> = lines.collect();
        if rest.first().is_some_and(|l| intro(l)) {
            return true;
        }
        lower(&rest.join("\n"))
    } else {
        lower(body)
    };
    let sentence = text
        .split(['.', '!', '?', '\n', '…'])
        .next()
        .unwrap_or_default();
    if NO_ANSWER.iter().any(|s| sentence.starts_with(s)) {
        return true;
    }
    let paragraph = text.split("\n\n").next().unwrap_or_default();
    let says_no_answer = SAYS_NO_ANSWER.iter().any(|s| paragraph.contains(s));
    NAMES_THE_MAIL.iter().any(|opening| {
        let Some(rest) = sentence.strip_prefix(opening) else {
            return false;
        };
        if !rest.starts_with(' ') {
            return false;
        }
        let rest = rest.trim_start();
        if NEEDS_NO_ANSWER.iter().any(|s| rest.starts_with(s)) {
            return true;
        }
        let mut words = rest.split_whitespace().peekable();
        if !words.next().is_some_and(|w| IS_WORDS.contains(&w)) {
            return false;
        }
        while words.next_if(|w| BETWEEN.contains(w)).is_some() {}
        says_no_answer
            && words
                .next()
                .is_some_and(|w| MAIL_KINDS.iter().any(|k| w.starts_with(k)))
    })
}

/// The account's own addresses (R-17): those Gmail marks it sent from with the pull's done
/// label (`SENT`), which are its sign-in address and the "send as" aliases it used, and the
/// name it sends with. Gmail's MCP server reports no profile or alias list, so they are read
/// from what the app already holds: the mail cache and the thread read. Compared without case.
/// The one source of an account's addresses, for Reply's account link too (#452).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnAddresses {
    addresses: Vec<String>,
    /// How often each address was seen, by its place in `addresses`.
    uses: Vec<usize>,
    name: Option<String>,
}

impl OwnAddresses {
    /// Known addresses, as given.
    pub fn new<'a>(addresses: impl IntoIterator<Item = &'a str>) -> Self {
        let mut own = OwnAddresses::default();
        for address in addresses {
            own.add(&Mailbox {
                address: Some(address.to_owned()),
                name: None,
            });
        }
        own
    }

    /// From the cached threads of one account: the sender of each whose last message carries
    /// `done_label`. No done label, nothing known.
    pub fn from_cache(threads: &[MailMeta], done_label: Option<&str>) -> Self {
        let mut own = OwnAddresses::default();
        if let Some(label) = done_label {
            for thread in threads
                .iter()
                .filter(|t| t.labels.iter().any(|l| l == label))
            {
                own.add(&thread.sender);
            }
        }
        own
    }

    /// Adds the sender of each message of a thread read that carries `done_label`.
    pub fn add_thread(&mut self, messages: &[ThreadMessage], done_label: Option<&str>) {
        let Some(label) = done_label else {
            return;
        };
        for message in messages
            .iter()
            .filter(|m| m.labels.iter().any(|l| l == label))
        {
            self.add(&Mailbox::parse(&message.sender));
        }
    }

    fn add(&mut self, mailbox: &Mailbox) {
        let Some(address) = mailbox.address.as_deref() else {
            return;
        };
        if self.name.is_none() {
            self.name.clone_from(&mailbox.name);
        }
        match self
            .addresses
            .iter()
            .position(|a| a.eq_ignore_ascii_case(address.trim()))
        {
            Some(i) => self.uses[i] += 1,
            None => {
                self.addresses.push(address.to_owned());
                self.uses.push(1);
            }
        }
    }

    /// Whether `address` is one of the account's, in any case.
    pub fn contains(&self, address: &str) -> bool {
        let address = address.trim();
        self.addresses
            .iter()
            .any(|a| a.eq_ignore_ascii_case(address))
    }

    /// The name the account sends with, the first one seen.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The addresses, in the order first seen.
    pub fn addresses(&self) -> &[String] {
        &self.addresses
    }

    /// The address the account sends from most, the first seen on a tie: its sign-in address
    /// rather than a "send as" alias used once. Reply's account link (R-5, #452).
    pub fn main(&self) -> Option<&str> {
        let most = *self.uses.iter().max()?;
        let i = self.uses.iter().position(|&n| n == most)?;
        self.addresses.get(i).map(String::as_str)
    }
}

/// What the app sets on a draft (R-17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyFields {
    /// Plain addresses: Gmail's `to` takes no display names.
    pub to: Vec<String>,
    pub subject: String,
    /// The last message, the draft's place in the thread.
    pub reply_to_message_id: Option<String>,
    /// The Reply-To of the last message, when it is another than its sender: the card says so while it is
    /// in To.
    pub reply_to_differs: Option<String>,
}

/// "Re: " and the subject, unless it already starts with "Re:" in any case (R-17).
pub fn re_subject(subject: &str) -> String {
    let subject = subject.trim();
    let has_re = subject
        .get(..3)
        .is_some_and(|start| start.eq_ignore_ascii_case("re:"));
    if has_re {
        subject.to_owned()
    } else {
        format!("Re: {subject}").trim_end().to_owned()
    }
}

/// The address of a header, `Name <a@b>` or bare, only when it is one plain address: a header
/// such as `Alice <a@x.test,b@evil.test>` gives none, never two recipients (security review of
/// PR 470).
fn address_of(header: &str) -> Option<String> {
    Mailbox::parse(header).address.filter(|a| is_address(a))
}

/// The recipients, subject and thread of a reply to `messages`, the thread's last ones (R-17):
/// To is the last sender, or its Reply-To when given, or the last message's To when the account
/// wrote it; the account's own addresses are taken out and each address kept once; Cc is never
/// set. The subject is the read's (the earliest message that has one), else `fallback`.
pub fn reply_fields(
    messages: &[ThreadMessage],
    own: &OwnAddresses,
    done_label: Option<&str>,
    fallback: &str,
) -> ReplyFields {
    let subject = messages
        .iter()
        .find_map(|m| m.subject.as_deref().filter(|s| !s.trim().is_empty()))
        .unwrap_or(fallback);
    let Some(last) = messages.last() else {
        return ReplyFields {
            to: Vec::new(),
            subject: re_subject(subject),
            reply_to_message_id: None,
            reply_to_differs: None,
        };
    };
    let sender = address_of(&last.sender);
    // Gmail's done label (SENT) alone says the account wrote it: a mail can forge its From
    // with the account's own address. Only without a done label does the address decide
    // (security review of PR 470).
    let by_account = match done_label {
        Some(label) => last.labels.iter().any(|x| x == label),
        None => sender.as_deref().is_some_and(|a| own.contains(a)),
    };
    let reply_to = last.reply_to.as_deref().and_then(address_of);
    let mut reply_to_differs = None;
    let candidates: Vec<String> = if by_account {
        last.to.iter().filter_map(|t| address_of(t)).collect()
    } else if let Some(reply_to) = reply_to {
        let differs = |s: &str| !s.eq_ignore_ascii_case(&reply_to);
        reply_to_differs = (sender.as_deref().is_none_or(differs)).then(|| reply_to.clone());
        vec![reply_to]
    } else {
        sender.into_iter().collect()
    };
    let mut to: Vec<String> = Vec::new();
    for address in candidates {
        if !own.contains(&address) && !to.iter().any(|a| a.eq_ignore_ascii_case(&address)) {
            to.push(address);
        }
    }
    ReplyFields {
        to,
        subject: re_subject(subject),
        reply_to_message_id: last.id.clone(),
        reply_to_differs,
    }
}

/// What the user typed in To on the card's Edit form (R-17, owner, 4 December 2026), as plain
/// addresses: entries apart by commas or semicolons (not those inside a quoted name), each
/// `Name <address>` or a bare address, read by `people::Mailbox`. The user's own choice, so
/// nothing is taken out; each address kept once. An entry that is not an address is refused
/// with its words.
pub fn parse_to(text: &str) -> Result<Vec<String>, String> {
    let mut to: Vec<String> = Vec::new();
    for mailbox in Mailbox::parse_list(text) {
        let address = mailbox
            .address
            .clone()
            .filter(|a| is_address(a))
            .ok_or_else(|| {
                let said = mailbox.name.or(mailbox.address).unwrap_or_default();
                let shown = deep::shown_exactly(&said);
                format!("\"{shown}\" is not an email address")
            })?;
        if !to.iter().any(|a| a.eq_ignore_ascii_case(&address)) {
            to.push(address);
        }
    }
    Ok(to)
}

/// A sender's name as a card shows it. The sender chose it, so it is cleaned as a deep draft's texts
/// are, and one that holds an address is none: the card's address says who it is. It is looked for in the
/// whole name, since a long one is cut.
pub fn shown_name(name: &str) -> Option<String> {
    let shown = deep::shown(name);
    (!shown.is_empty() && !name.contains(['@', '\u{FF20}', '\u{FE6B}'])).then_some(shown)
}

/// A plain address: something, an @, and a domain with a dot, with no space or bracket, and every
/// character of it seen.
fn is_address(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !text.contains(|c: char| c.is_whitespace() || "<>,;\"()[]".contains(c))
        && deep::shown_exactly(text) == text.nfc().collect::<String>()
}

/// The fields after the user's Edit (owner, 4 December 2026): their To, their subject on one
/// line, the same thread. The Reply-To warning goes once that address is out of To.
pub fn edited(fields: &ReplyFields, to: Vec<String>, subject: &str) -> ReplyFields {
    let subject = subject.split_whitespace().collect::<Vec<_>>().join(" ");
    let differs = fields.reply_to_differs.clone();
    ReplyFields {
        reply_to_differs: differs.filter(|its| to.iter().any(|a| a.eq_ignore_ascii_case(its))),
        to,
        subject,
        reply_to_message_id: fields.reply_to_message_id.clone(),
    }
}

/// Whether ↵ may save: only with someone in To (R-17).
pub fn may_save(fields: &ReplyFields) -> bool {
    !fields.to.is_empty()
}

/// The arguments ↵ sends to `create_draft` (design.md, names read on Google's server in slice
/// 1): To, subject, the body, the last message's id and Gmail's signature. No Cc, Bcc, HTML or
/// attachment, whatever the body says.
pub fn arguments(fields: &ReplyFields, body: &str) -> Value {
    let mut args = json!({
        "to": fields.to,
        "subject": fields.subject,
        "body": body,
        "includeSignature": true,
    });
    if let Some(id) = &fields.reply_to_message_id {
        args["replyToMessageId"] = Value::String(id.clone());
    }
    args
}

/// The square-bracket blanks in a draft, such as "[date]", for the card to highlight (R-12).
pub fn blanks(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            break;
        };
        let inside = &after[..close];
        if !inside.trim().is_empty() && !inside.contains(['[', '\n']) {
            found.push(format!("[{inside}]"));
            rest = &after[close + 1..];
        } else {
            rest = after;
        }
    }
    found
}

/// Where a link, address or phone number in a draft came from (R-19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    FromMail,
    NotFromYouOrMail,
}

impl Origin {
    /// The card's words.
    pub fn words(self) -> &'static str {
        match self {
            Origin::FromMail => "from the mail",
            Origin::NotFromYouOrMail => "not from you or the mail",
        }
    }
}

/// A link, address or phone number the card marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub text: String,
    pub origin: Origin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Link,
    Address,
    Phone,
}

/// Punctuation a sentence puts after a link or an address.
const TRAILING: &[char] = &['.', ',', ';', ':', '!', '?', ')', ']', '"', '\''];

/// The links, addresses and phone numbers in `text`, in order (a plain scan, design.md).
fn found(text: &str) -> Vec<(Kind, String)> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let word = word.trim_start_matches(['(', '[', '<', '"', '\'']);
        let word = word.trim_end_matches(TRAILING).trim_end_matches('>');
        let lower = word.to_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("www.")
        {
            out.push((Kind::Link, word.to_owned()));
        } else if let Some((local, domain)) = word.split_once('@')
            && !local.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
        {
            out.push((Kind::Address, word.to_owned()));
        }
    }
    out.extend(phones(text).into_iter().map(|p| (Kind::Phone, p)));
    out
}

/// Runs of digits, spaces, dashes and brackets, with a leading "+", that hold seven to fifteen
/// digits: phone numbers. Dots are left out (amounts such as 1.250.000), and so is a date
/// written 2026-12-04.
fn phones(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let starts = chars[i].is_ascii_digit()
            || ((chars[i] == '+' || chars[i] == '(')
                && chars.get(i + 1).is_some_and(char::is_ascii_digit));
        let after_word = i == 0 || !chars[i - 1].is_alphanumeric() && chars[i - 1] != '/';
        if !(starts && after_word) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && (chars[j].is_ascii_digit() || " -()+".contains(chars[j])) {
            j += 1;
        }
        let run: String = chars[i..j].iter().collect();
        let run = run.trim_end_matches([' ', '-', '(']).to_owned();
        let digits = run.chars().filter(char::is_ascii_digit).count();
        if (7..=15).contains(&digits) && !is_date(&run) {
            i += run.chars().count();
            out.push(run);
        } else {
            i = j.max(i + 1);
        }
    }
    out
}

/// `2026-12-04`, a date rather than a phone number.
fn is_date(run: &str) -> bool {
    let parts: Vec<&str> = run.split('-').collect();
    parts.len() == 3
        && [4, 2, 2]
            .iter()
            .zip(&parts)
            .all(|(n, p)| p.len() == *n && p.chars().all(|c| c.is_ascii_digit()))
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// Whether `item` of `kind` is written in `source`: a link or address in any case, a phone
/// number by its digits, the country code aside.
fn holds(source: &str, kind: Kind, item: &str) -> bool {
    match kind {
        Kind::Link | Kind::Address => {
            let item = item.to_lowercase();
            found(source)
                .iter()
                .any(|(k, f)| *k == kind && f.to_lowercase() == item)
        }
        Kind::Phone => {
            let wanted = digits(item);
            phones(source).iter().any(|p| {
                let have = digits(p);
                have.ends_with(&wanted) || wanted.ends_with(&have)
            })
        }
    }
}

/// The marks of a draft (R-19): every link, address and phone number that is not in the user's
/// own words (every turn they said or typed); "from the mail" when the thread holds it, "not
/// from you or the mail" otherwise. A summary or answer the model wrote is not the user's.
pub fn marks(draft: &str, user_words: &[&str], thread: &[ThreadMessage]) -> Vec<Mark> {
    let thread_text: Vec<String> = thread
        .iter()
        .map(|m| {
            let mut text = vec![m.sender.clone(), m.body.clone()];
            text.extend(m.to.iter().cloned());
            text.extend(m.cc.iter().cloned());
            text.extend(m.reply_to.iter().cloned());
            text.extend(m.subject.iter().cloned());
            text.join("\n")
        })
        .collect();
    found(draft)
        .into_iter()
        .filter(|(kind, item)| !user_words.iter().any(|w| holds(w, *kind, item)))
        .map(|(kind, item)| Mark {
            origin: if thread_text.iter().any(|t| holds(t, kind, &item)) {
                Origin::FromMail
            } else {
                Origin::NotFromYouOrMail
            },
            text: item,
        })
        .collect()
}

/// The tool that saves a draft.
pub const CREATE_DRAFT: &str = "create_draft";

/// Why a Draft ends before anything is read (R-13, R-14b, R-20, R-20a).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The account's drafts switch is off (spec 97 G-2): "Turn on drafts for <account>", and ↵
    /// opens the account's page.
    DraftsOff,
    /// The user's switch for the thread read is off.
    ReadingOff,
    /// `create_draft` refused by the gate: switched off, never run, or not in this version.
    Refused(String),
}

impl Refusal {
    /// The card's words, for `account` (its label).
    pub fn words(&self, account: &str) -> String {
        match self {
            Refusal::DraftsOff => format!("Turn on drafts for {account}"),
            Refusal::ReadingOff => format!("Reading mail is off for {account}"),
            Refusal::Refused(why) => format!("Nothing was created: {why}"),
        }
    }
}

/// The checks a Draft passes before it reads anything (R-13, R-20, R-20a, R-14b), in order:
/// the drafts switch, `actions::gate` for `create_draft` (a user's Read is treated as Confirm:
/// the card always shows), then the switch for the thread read `read_tool`. Returns whether
/// the read asks first (the user set it to Ask).
pub fn checks(
    connector: &crate::registry::Connector,
    account: &crate::connector_settings::AccountEntry,
    read_tool: &str,
) -> Result<crate::actions::Gate, Refusal> {
    draft_check(connector, account)?;
    read_check(connector, read_tool)
}

/// The drafts half of [`checks`]: the account's drafts switch, then `actions::gate` for
/// `create_draft`. What Save itself needs, without the thread read.
fn draft_check(
    connector: &crate::registry::Connector,
    account: &crate::connector_settings::AccountEntry,
) -> Result<crate::actions::Gate, Refusal> {
    use crate::actions::gate;
    let needs = connector
        .actions
        .iter()
        .find(|a| a.tool == CREATE_DRAFT)
        .and_then(|a| a.needs.as_deref());
    if let Some(needs) = needs
        && crate::connector_setup::offered(connector, needs)
        && !crate::connector_setup::may_use(connector, account, needs)
    {
        return Err(Refusal::DraftsOff);
    }
    gate(connector, account, CREATE_DRAFT).map_err(Refusal::Refused)
}

/// Whether the account `account` (`google:personal`) may still draft (issue 639, spec 577
/// R-15b): connected and switched on among `accounts`, and passing the drafts half of
/// [`checks`]. From the saved settings and the registry alone: no server is asked.
pub fn may_draft(
    registry: &crate::registry::Registry,
    accounts: &[crate::connector_settings::AccountEntry],
    account: &str,
) -> bool {
    accounts
        .iter()
        .find(|a| a.enabled && a.id() == account)
        .and_then(|a| Some((registry.get(&a.connector)?, a)))
        .is_some_and(|(connector, a)| draft_check(connector, a).is_ok())
}

/// A Draft's thread reader or model that stops at its next step once `go_on` answers false
/// (issue 639, spec 577 R-15b): a Draft whose account's drafts went off while it was being
/// written reads no more mail and sends nothing more to the model. A step already under way
/// finishes; its result is dropped when it arrives.
pub struct WhileAllowed<'a, T> {
    inner: &'a T,
    go_on: &'a (dyn Fn() -> bool + Sync),
}

impl<T> std::fmt::Debug for WhileAllowed<'_, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WhileAllowed").finish_non_exhaustive()
    }
}

impl<'a, T> WhileAllowed<'a, T> {
    pub fn new(inner: &'a T, go_on: &'a (dyn Fn() -> bool + Sync)) -> Self {
        Self { inner, go_on }
    }
}

const STOPPED: &str = "drafts were switched off";

impl<T: crate::sync::ToolCaller + Sync> crate::sync::ToolCaller for WhileAllowed<'_, T> {
    async fn call(
        &self,
        server: &str,
        tool: &str,
        args: Value,
    ) -> Result<Value, crate::sync::SyncError> {
        if !(self.go_on)() {
            return Err(crate::sync::SyncError::Failed(STOPPED.to_owned()));
        }
        self.inner.call(server, tool, args).await
    }
}

impl<T: crate::chat::AnswerModel + Sync> crate::chat::AnswerModel for WhileAllowed<'_, T> {
    fn model(&self) -> &str {
        self.inner.model()
    }

    async fn stream(
        &self,
        messages: &[Message],
        tools: &[&crate::commands::tools::Tool],
        events: tokio::sync::mpsc::UnboundedSender<crate::chat::AnswerEvent>,
    ) -> Result<(), crate::traits::Error> {
        self.go_on()?;
        self.inner.stream(messages, tools, events).await
    }

    async fn stream_last(
        &self,
        messages: &[Message],
        tools: &[&crate::commands::tools::Tool],
        events: tokio::sync::mpsc::UnboundedSender<crate::chat::AnswerEvent>,
    ) -> Result<(), crate::traits::Error> {
        self.go_on()?;
        self.inner.stream_last(messages, tools, events).await
    }
}

impl<T> WhileAllowed<'_, T> {
    fn go_on(&self) -> Result<(), crate::traits::Error> {
        if (self.go_on)() {
            return Ok(());
        }
        Err(crate::traits::Error {
            kind: ErrorKind::Other,
            message: STOPPED.to_owned(),
        })
    }
}

/// The user's switch for the thread read `read_tool` (R-14b), for a Draft and a summary alike:
/// Off or forbidden refuses with "Reading mail is off"; Ask answers `Confirm` (the card asks
/// first); Read answers `Run`.
pub fn read_check(
    connector: &crate::registry::Connector,
    read_tool: &str,
) -> Result<crate::actions::Gate, Refusal> {
    use crate::actions::Gate;
    use crate::registry::ToolAccess;
    if connector
        .forbidden_tools
        .iter()
        .any(|p| crate::registry::glob(p, read_tool))
        || connector.access(read_tool) == ToolAccess::Off
    {
        return Err(Refusal::ReadingOff);
    }
    Ok(match connector.access(read_tool) {
        ToolAccess::Ask => Gate::Confirm,
        _ => Gate::Run,
    })
}

/// What one draft is made from, besides the thread read and the model.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    pub thread: &'a str,
    /// The cached thread's subject, used when the read gives none.
    pub fallback_subject: &'a str,
    /// The account's cached threads, for its own addresses (R-17).
    pub cached: &'a [MailMeta],
    pub today: Date,
    pub about: AboutUser<'a>,
    /// Only what the user said or typed for this draft (Chat, slice 5); `None` for the button.
    pub words: Option<&'a str>,
    pub earlier: &'a [crate::chat::Earlier],
    pub last_draft: Option<&'a str>,
}

/// A draft ready for its card: the fields the app set, the model's answer (a body, or no reply
/// needed, #654), and the thread read, kept in memory for the marks until the card ends (R-14).
/// Its `Debug` holds no mail text.
#[derive(Clone, PartialEq, Eq)]
pub struct Prepared {
    pub fields: ReplyFields,
    pub answer: Answer,
    pub thread: Vec<ThreadMessage>,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared")
            .field("to", &self.fields.to.len())
            .field("answer", &self.answer)
            .field("thread", &self.thread.len())
            .finish()
    }
}

/// Why a draft could not be prepared. Its words hold no mail text and no provider's or
/// server's error body (R-30).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrepareError {
    /// The server waits for the user: the approval was not given (Esc on its card), refused or
    /// blocked. Nothing was read.
    NotApproved(crate::health::ServerState),
    SignInAgain,
    /// The read failed; the kind only.
    Read,
    /// The model failed or answered badly: the error's kind, and words that name the model and
    /// the kind only.
    Model(ErrorKind, String),
}

impl PrepareError {
    /// The card's words.
    pub fn words(&self, account: &str) -> String {
        match self {
            PrepareError::NotApproved(state) => {
                format!("Nothing was read: {}", state.words().to_lowercase())
            }
            PrepareError::SignInAgain => format!("Sign in again to {account}"),
            PrepareError::Read => "Couldn't read the thread".to_owned(),
            PrepareError::Model(_, words) => words.clone(),
        }
    }

    /// What the log and the trace keep of it (R-30, R-33): a short name of its kind, never
    /// words of a server, a provider or the mail.
    pub fn kind(&self) -> &'static str {
        match self {
            PrepareError::NotApproved(_) => "not_approved",
            PrepareError::SignInAgain => "sign_in_again",
            PrepareError::Read => "read",
            PrepareError::Model(kind, _) => match kind {
                ErrorKind::Auth => "model_auth",
                ErrorKind::Network => "model_network",
                ErrorKind::Busy => "model_busy",
                ErrorKind::Limited => "model_limited",
                ErrorKind::TooLong | ErrorKind::Device | ErrorKind::CutOff | ErrorKind::Other => {
                    "model"
                }
            },
        }
    }

    /// Whether Retry makes sense on its card.
    pub fn retry(&self) -> bool {
        matches!(self, PrepareError::Read | PrepareError::Model(..))
    }
}

/// Reads the thread with `pull`'s thread read through `caller` (whose approver shows Gmail's
/// cards), asks the answers model for the reply with no tools, checks the answer and sets the
/// recipients, subject and thread (R-11, R-14, R-15, R-17). Writes nothing anywhere.
///
/// Run inside a [`crate::trace::DRAFT`] span, it records the read and the answer as spans, the
/// outcome and the model on the root, and a failure in the warnings file by its kind alone
/// (R-30, R-33).
pub async fn prepare<C, M>(
    caller: &C,
    model: &M,
    pull: &crate::registry::Pull,
    inputs: Inputs<'_>,
) -> Result<Prepared, PrepareError>
where
    C: crate::sync::ToolCaller,
    M: crate::chat::AnswerModel + Sync,
{
    let root = tracing::Span::current();
    root.record("task_model", model.model());
    let result = read_and_write(caller, model, pull, inputs).await;
    match &result {
        Ok(Prepared {
            answer: Answer::NoReplyNeeded,
            ..
        }) => root.record("outcome", "no_reply"),
        Ok(_) => root.record("outcome", "card"),
        Err(error) => {
            root.record("error_kind", error.kind());
            tracing::warn!("draft: {}", error.kind());
            root.record("outcome", "failed")
        }
    };
    result
}

/// A thread read for a reply: what the app sets by itself, and what the writer is given. Its
/// `Debug` holds no mail text.
#[derive(Clone, PartialEq, Eq)]
pub struct ReadForReply {
    pub fields: ReplyFields,
    pub thread: Vec<ThreadMessage>,
    /// The name the account sends with, when known.
    pub account_name: Option<String>,
}

impl std::fmt::Debug for ReadForReply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadForReply")
            .field("to", &self.fields.to.len())
            .field("thread", &self.thread.len())
            .finish_non_exhaustive()
    }
}

/// The read half of [`prepare`], shared with a deep draft (spec 507, R-8): reads the thread once
/// with `pull`'s thread read through `caller` and sets the recipients, subject and thread
/// (R-11, R-17). `cached` is the account's cached threads, for its own addresses and name.
/// Records the read as a span. Asks no model and writes nothing.
pub async fn read_for_reply<C: crate::sync::ToolCaller>(
    caller: &C,
    pull: &crate::registry::Pull,
    thread: &str,
    fallback_subject: &str,
    cached: &[MailMeta],
) -> Result<ReadForReply, PrepareError> {
    use crate::sync::SyncError;
    use tracing::Instrument;
    let read = tracing::info_span!(crate::trace::MAIL_READ, messages = tracing::field::Empty);
    let thread = crate::sync::read_thread(caller, pull, thread)
        .instrument(read.clone())
        .await
        .map_err(|e| match e {
            SyncError::NeedsUser(state) => PrepareError::NotApproved(state),
            SyncError::SignInAgain => PrepareError::SignInAgain,
            SyncError::Failed(_)
            | SyncError::ScopeMissing(_)
            | SyncError::NotFound
            | SyncError::Withheld => PrepareError::Read,
        })?;
    read.record("messages", thread.len() as u64);
    drop(read);
    let done = pull.done_label.as_deref();
    let mut own = OwnAddresses::from_cache(cached, done);
    own.add_thread(&thread, done);
    Ok(ReadForReply {
        fields: reply_fields(&thread, &own, done, fallback_subject),
        account_name: own.name().map(str::to_owned),
        thread,
    })
}

async fn read_and_write<C, M>(
    caller: &C,
    model: &M,
    pull: &crate::registry::Pull,
    inputs: Inputs<'_>,
) -> Result<Prepared, PrepareError>
where
    C: crate::sync::ToolCaller,
    M: crate::chat::AnswerModel + Sync,
{
    use crate::trace::ANSWER;
    use tracing::Instrument;
    let ReadForReply {
        fields,
        thread,
        account_name,
    } = read_for_reply(
        caller,
        pull,
        inputs.thread,
        inputs.fallback_subject,
        inputs.cached,
    )
    .await?;
    let ask = DraftAsk {
        parts: MailParts {
            messages: &thread,
            words: inputs.words,
            earlier: inputs.earlier,
            last_draft: inputs.last_draft,
        },
        account_name: account_name.as_deref(),
        today: inputs.today,
        about: inputs.about,
    };
    let answer_span = tracing::info_span!(
        ANSWER,
        tokens_in = tracing::field::Empty,
        tokens_out = tracing::field::Empty,
    );
    let answer = crate::mail::ask(model, &request(&ask))
        .instrument(answer_span)
        .await
        .map_err(|e| PrepareError::Model(e.kind, e.message))?;
    let answer = self::answer(&answer, may_need_no_reply(&ask.parts))
        .map_err(|e| PrepareError::Model(e.kind, e.message))?;
    Ok(Prepared {
        fields,
        answer,
        thread,
    })
}
