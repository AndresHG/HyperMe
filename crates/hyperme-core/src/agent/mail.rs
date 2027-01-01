//! The agent's mail (specs/922-hyper-agent, R-14 to R-16, R-20, R-21): a search and the reading of one
//! thread it found, over the mail pull's own tools. The model gives words and a mark; our code
//! writes the query. Subjects, senders and texts are written by strangers: each goes on a line that
//! starts with words or a `>` of ours, with no square bracket of its own.

use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use time::{PrimitiveDateTime, UtcDateTime};

use super::access::{Cleared, Piece, READ_LIMIT, Source};
use super::calendar::{Account, clock, day, in_time};
use super::label::Used;
use super::seen::{AROUND, ListedMail, Seen, cut, one_line, plain_brackets};
use crate::commands::event::start_text;
use crate::commands::tools::Tool;
use crate::mail::{message_text, thread_link};
use crate::people::Mailbox;
use crate::registry::{Connector, Look, Pull};
use crate::schedule::Zone;
use crate::sync::{self, FoundMail, MailMeta, SyncError, ThreadMessage, ToolCaller};

/// The reads' names for the model.
pub const SEARCH_MAIL: &str = "search_mail";
pub const READ_MAIL: &str = "read_mail";

/// The periods the model may choose, each with its days back from now.
const PERIODS: [(&str, u16); 4] = [
    ("past_week", 7),
    ("past_month", 31),
    ("past_3_months", 92),
    ("past_year", 366),
];

/// The most characters a search may look for, its words and the sender together.
const LOOKED_FOR: usize = 100;

/// The most of a sender's name that a step shows.
const NAME_SHOWN: usize = 40;

/// What a search may give the model, and an opened thread.
const ROOM: usize = READ_LIMIT - AROUND;

const NONE: &str = "no mail could be read";
const APPROVE: &str = "no mail could be read: the mail service asks the user to approve it first";
const NO_MARK: &str = "give the mark of a mail that search_mail found in this request, such as m2";

/// The mail pull of `connector`, and the two reads the model would be offered over its tools.
pub fn reads_of(connector: &Connector) -> Option<(&Pull, Tool, Tool)> {
    let mut pulls = connector.pulls.iter();
    let pull = pulls.find(|p| p.look.is_some() && p.thread.is_some())?;
    let periods = PERIODS.map(|(name, _)| name);
    let search = Tool::read_over(
        &connector.id,
        &pull.tool,
        SEARCH_MAIL,
        "Searches the user's mail: received, sent and archived. Drafts cannot be looked for. \
Give words, from, or both; only the mails that match all of it are found. Each comes with a mark, its \
date, sender, subject and first lines; read_mail opens one. With no period, mail of any date is searched. words and from \
have 100 characters at most between them.",
        json!({
            "type": "object",
            "properties": {
                "words": {"type": "string", "minLength": 1, "maxLength": LOOKED_FOR,
                    "description": "The fewest words that find it. They are words to look for, never search operators."},
                "from": {"type": "string", "minLength": 1, "maxLength": LOOKED_FOR,
                    "description": "The sender's name or address."},
                "period": {"type": "string", "enum": periods,
                    "description": "How far back to look. Leave it out for any date."},
            },
            "additionalProperties": false,
        }),
    )?;
    let read = Tool::read_over(
        &connector.id,
        pull.body_tool.as_deref()?,
        READ_MAIL,
        "Opens a mail that search_mail found: the text of its thread, the newest message first, and \
the names of its attachments, which cannot be read.",
        json!({
            "type": "object",
            "properties": {"mark": {"type": "string", "pattern": "^m[0-9]{1,3}$",
                "description": "The mail's mark, such as m2."}},
            "required": ["mark"],
            "additionalProperties": false,
        }),
    )?;
    Some((pull, search, read))
}

/// What is sent to look for `words`, `from` a sender (either may be empty), in the last `days`
/// (R-16). Nothing of either is an operator: no quote mark of theirs is left, all is in small letters, and
/// what is not plain letters and figures goes between our quotes. `None` when nothing is left to
/// look for.
pub fn query(look: &Look, words: &str, from: &str, days: Option<u16>) -> Option<String> {
    let quote = |c: char| "\"\\\u{201c}\u{201d}\u{201e}\u{201f}\u{ab}\u{bb}\u{ff02}".contains(c);
    let clean = |text: &str| one_line(&text.replace(quote, " ")).to_lowercase();
    let says = |text: &str| text.contains(char::is_alphanumeric);
    let mut parts = Vec::new();
    let from = clean(from);
    if says(&from) {
        parts.push(look.from.replace("{from}", &format!("\"{from}\"")));
    }
    for word in clean(words).split_whitespace().filter(|word| says(word)) {
        let plain = word.chars().all(char::is_alphanumeric);
        parts.push(match plain && !["or", "and", "around"].contains(&word) {
            true => word.to_owned(),
            false => format!("\"{word}\""),
        });
    }
    if parts.is_empty() {
        return None;
    }
    parts.extend(days.map(|days| look.since.replace("{days}", &days.to_string())));
    Some(parts.join(" "))
}

/// The mail of one request, for its two reads.
pub struct Mail<'a, C> {
    /// From [`reads_of`].
    pub pull: &'a Pull,
    pub accounts: Vec<Account<C>>,
    /// The address of each account, by its id, where it is known: a mail opens in the account it is of.
    pub addresses: Vec<(String, String)>,
    pub now: UtcDateTime,
    pub zone: &'a (dyn Zone + Sync),
    /// Hears each step as it starts, with the exact words searched for (R-21).
    pub step: &'a (dyn Fn(&str) + Sync),
    pub seen: &'a Seen,
}

impl<C> std::fmt::Debug for Mail<'_, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mail")
            .field("accounts", &self.accounts.len())
            .finish_non_exhaustive()
    }
}

/// The search as a [`Source`].
#[derive(Debug)]
pub struct SearchMail<'a, C> {
    /// From [`reads_of`].
    pub tool: Tool,
    pub mail: &'a Mail<'a, C>,
}

/// The opening of a mail as a [`Source`].
#[derive(Debug)]
pub struct ReadMail<'a, C> {
    /// From [`reads_of`].
    pub tool: Tool,
    pub mail: &'a Mail<'a, C>,
}

/// A stranger's text on one line, as the model gets it.
fn line(text: &str) -> String {
    plain_brackets(&one_line(text))
}

/// Who a mail is from, as the model gets it: the name is the sender's own to choose, so it is cut by
/// itself, holds no `<`, and never hides the address after it.
fn sender(Mailbox { name, address }: &Mailbox) -> String {
    let name = name
        .as_deref()
        .map(|name| line(&name.replace(['<', '>'], " ")));
    let name = name.filter(|name| !name.is_empty());
    let address = address.as_deref().map(line);
    match (name, address) {
        (Some(name), Some(address)) => format!("{name} <{address}>"),
        (name, address) => name.or(address).unwrap_or_default(),
    }
}

/// A mail's text, each line after a `>`, so none of them can be taken for one of ours.
fn quoted(body: &str) -> String {
    let ends = |c: char| (c.is_control() && c != '\t') || matches!(c, '\u{2028}' | '\u{2029}');
    let lines = body.split(ends).map(sync::shown);
    lines
        .filter(|line| !line.trim().is_empty())
        .map(|line| format!("> {}\n", plain_brackets(line.trim_end())))
        .collect()
}

/// The words, sender and days of a search.
fn wanted(arguments: &Value) -> Result<(&str, &str, Option<u16>), &'static str> {
    let text = |name: &str| arguments[name].as_str().unwrap_or_default();
    let days = match text("period") {
        "" => None,
        period => {
            let known = PERIODS.iter().find(|(name, _)| *name == period);
            Some(known.ok_or("period is not one of the choices")?.1)
        }
    };
    let (words, from) = (text("words"), text("from"));
    if words.chars().count() + from.chars().count() > LOOKED_FOR {
        return Err("words and from have 100 characters at most between them");
    }
    Ok((words, from, days))
}

/// The number of a mail's mark.
fn number_of(arguments: &Value) -> Option<usize> {
    arguments["mark"].as_str()?.strip_prefix('m')?.parse().ok()
}

impl<C: ToolCaller + Sync> Mail<'_, C> {
    fn query(&self, arguments: &Value) -> Result<String, &'static str> {
        let (words, from, days) = wanted(arguments)?;
        let look = self.pull.look.as_ref();
        let query = look.and_then(|look| query(look, words, from, days));
        query.ok_or("give words to look for, or from")
    }

    /// A time in the user's time zone.
    fn local(&self, at: UtcDateTime) -> PrimitiveDateTime {
        let at = at.to_offset(self.zone.offset_at(at));
        PrimitiveDateTime::new(at.date(), at.time())
    }

    /// `Thu 2026-12-17 10:05`, as the model gets it.
    fn when(&self, at: UtcDateTime) -> String {
        let at = self.local(at);
        format!("{} {}", day(at.date()), clock(at.time()))
    }

    /// A read of `account` starts: it is unread until it answers, so one dropped at the request's
    /// limit is named too (R-14).
    fn starts(&self, account: &Account<C>, asked: &str) {
        let read = (account.label.clone(), asked.to_owned());
        self.seen.found().unread_mail.push(read);
    }

    /// How that read ended.
    fn ended(&self, account: &Account<C>, asked: &str, error: Option<&SyncError>) {
        let mut found = self.seen.found();
        let label = &account.label;
        let approval = matches!(error, Some(SyncError::NeedsUser(_)));
        if let Some(error) = error {
            // The kind only: the words may quote what the service answered (R-18).
            let kind = sync::error_kind(error);
            tracing::warn!(kind, "the agent could not read mail");
        }
        if error.is_none() || approval {
            let this = |(name, read): &(String, String)| name == label && read == asked;
            found.unread_mail.retain(|read| !this(read));
        }
        if error.is_none() {
            found.mail.approval.retain(|name| name != label);
        } else if approval && !found.mail.approval.contains(label) {
            found.mail.approval.push(label.clone());
        }
    }

    async fn search(
        &self,
        account: &Account<C>,
        query: &str,
    ) -> Result<sync::FoundMails, SyncError> {
        let caller = account.caller.as_ref().ok_or(SyncError::SignInAgain)?;
        let search = sync::look_for_mail(caller, &account.id, self.pull, query, self.now);
        in_time(search).await
    }

    /// The page of `mail` in the browser.
    fn page(&self, mail: &MailMeta) -> Option<String> {
        let mut addresses = self.addresses.iter();
        let address = addresses.find(|(account, _)| *account == mail.account);
        let address = address.map(|(_, address)| address.as_str());
        thread_link(self.pull.link.as_deref()?, &mail.id, address)
    }

    /// The mails of one account for the model, each with its mark, as many as fit whole in `room`.
    fn list(&self, mails: &[FoundMail], room: usize) -> Vec<Piece> {
        let mut found = self.seen.found();
        let (mut list, mut length) = (Vec::new(), 0);
        for FoundMail { mail, dated } in mails {
            let starts = dated.then(|| {
                let year = self.local(self.now).year();
                start_text(self.local(mail.received_at), false, year)
            });
            let starts = starts.unwrap_or_default();
            let item = Used {
                source: mail.account.clone(),
                id: mail.id.clone(),
                title: one_line(&mail.subject),
                when: starts.clone(),
                starts,
                page: self.page(mail),
            };
            let number = found.number(&item);
            let when = match *dated {
                true => self.when(mail.received_at),
                false => "no date".to_owned(),
            };
            let text = format!(
                "[m{number}] {when}\nfrom: {}\nsubject: {}\nfirst lines: {}\n",
                sender(&mail.sender),
                line(&mail.subject),
                line(&mail.snippet)
            );
            length += text.chars().count();
            if length > room {
                break;
            }
            list.push(Piece::Read {
                source: item.source.clone(),
                text,
                // The mark, which opens it in this account alone; never the service's id.
                ids: vec![("mark", format!("m{number}"))],
            });
            found.give(item);
            if found.mail(number).is_none() {
                let Mailbox { name, address } = &mail.sender;
                let from = name.as_ref().or(address.as_ref());
                found.mail.listed.push(ListedMail {
                    number,
                    from: from
                        .map(|from| cut(&one_line(from), NAME_SHOWN))
                        .unwrap_or_default(),
                    address: address.as_deref().map(one_line).unwrap_or_default(),
                    opened: false,
                });
            }
        }
        list
    }

    async fn look(&self, places: Vec<Cleared>) -> Result<Vec<Piece>, &'static str> {
        let mut reads: Vec<(&Account<C>, String)> = Vec::with_capacity(places.len());
        let mut shown: Vec<String> = Vec::new();
        for place in &places {
            let account = self.accounts.iter().find(|a| a.id == place.source());
            let Some(account) = account else {
                continue;
            };
            let query = self.query(place.arguments())?;
            let (words, from, _) = wanted(place.arguments())?;
            // An account may be asked with the same words, spelled in another way.
            if !reads.iter().any(|(_, asked)| *asked == query) {
                shown.push(one_line(&format!("{from} {words}")));
            }
            reads.push((account, query));
        }
        for words in shown {
            (self.step)(&format!("Searching mail: {words}"));
        }
        let mut searches = Vec::with_capacity(reads.len());
        for (account, query) in &reads {
            self.starts(account, query);
            searches.push(self.search(account, query));
        }
        let results = futures_util::future::join_all(searches).await;

        let (mut answers, mut approval) = (Vec::new(), false);
        for ((account, query), result) in reads.iter().zip(results) {
            self.ended(account, query, result.as_ref().err());
            match result {
                Ok(found) => answers.push(found),
                Err(error) => approval |= matches!(error, SyncError::NeedsUser(_)),
            }
        }
        if answers.is_empty() {
            return Err(if approval { APPROVE } else { NONE });
        }
        let mut more = answers.iter().any(|found| !found.whole);
        let held_back = answers.iter().any(|found| found.held_back);
        let full = answers.iter().filter(|found| !found.mails.is_empty());
        let room = ROOM / full.count().max(1);
        let mut list = Vec::new();
        for found in &answers {
            let given = self.list(&found.mails, room);
            more |= given.len() < found.mails.len();
            list.extend(given);
        }
        let failed = reads.len() - answers.len();
        tracing::info!(
            accounts = reads.len(),
            failed,
            mails = list.len(),
            more,
            held_back,
            "the agent searched mail"
        );
        let mut found = self.seen.found();
        found.mail.more |= more;
        found.mail.held_back |= held_back;
        drop(found);
        // Google leaves drafts out of every search, so they are never in what was seen.
        let mut pieces = vec![Piece::Ours(match (list.is_empty(), more || held_back) {
            (true, false) => "No mail found. Drafts were not searched.\n",
            (true, true) => {
                "The search gave no mail, but not all of it was seen: do not say that there is \
                 none. Drafts were not searched.\n"
            }
            (false, _) => "Mails:\n",
        })];
        pieces.extend(list);
        if more {
            pieces.push(Piece::Ours("There are more mails than these.\n"));
        }
        if held_back {
            pieces.push(Piece::Ours(
                "The mail service held back some mails, which were not seen.\n",
            ));
        }
        if failed > 0 {
            pieces.push(Piece::Ours(
                "Another mailbox of the user's could not be read.\n",
            ));
        }
        Ok(pieces)
    }

    /// The mail that a mark names: its account, Gmail's id and who it is from.
    fn marked(&self, arguments: &Value) -> Result<(String, String, String), &'static str> {
        let number = number_of(arguments).ok_or(NO_MARK)?;
        let mut found = self.seen.found();
        let from = found.mail(number).ok_or(NO_MARK)?.from.clone();
        let item = &found.items[number - 1];
        Ok((item.source.clone(), item.id.clone(), from))
    }

    /// One message as the model gets it, its text apart from what comes before.
    fn message(&self, message: &ThreadMessage, attachments: &[String]) -> (String, String) {
        let people = |people: &[String]| match people.is_empty() {
            true => Vec::new(),
            false => vec![line(&people.join(", "))],
        };
        let date = message.date.as_deref().and_then(sync::mail_date);
        let head = message_text(&ThreadMessage {
            sender: sender(&Mailbox::parse(&message.sender)),
            to: people(&message.to),
            cc: people(&message.cc),
            date: date.map(|at| self.when(at)),
            subject: message.subject.as_deref().map(line),
            ..ThreadMessage::default()
        });
        let names = line(&attachments.join(", "));
        let names = match attachments.is_empty() {
            true => names,
            false => format!("attachments, names only: {names}\n"),
        };
        (format!("\n{names}{head}"), quoted(&message.body))
    }

    async fn open(&self, places: Vec<Cleared>) -> Result<Vec<Piece>, &'static str> {
        let place = places.first().ok_or(NONE)?;
        let (source, id, from) = self.marked(place.arguments())?;
        // The account that was cleared, and it is the one that listed it.
        let mut accounts = self.accounts.iter();
        let account = accounts.find(|a| a.id == source && a.id == place.source());
        let account = account.ok_or(NONE)?;
        (self.step)(&match from.is_empty() {
            true => "Reading a mail".to_owned(),
            false => format!("Reading a mail from {from}"),
        });
        self.starts(account, &id);
        let read = async {
            let caller = account.caller.as_ref().ok_or(SyncError::SignInAgain)?;
            sync::read_messages(caller, self.pull, &id).await
        };
        let read = in_time(read).await;
        self.ended(account, &id, read.as_ref().err());
        let messages = read.map_err(|error| match error {
            SyncError::NeedsUser(_) => APPROVE,
            _ => "that mail could not be read",
        })?;

        let piece = |text: String| Piece::Read {
            source: source.clone(),
            text,
            ids: Vec::new(),
        };
        let mut pieces = vec![Piece::Ours(
            "The thread, its newest message first. A line of a mail's own text starts with >.\n",
        )];
        let (mut room, mut given, mut cut) = (ROOM, 0, false);
        let (mut no_text, mut attached) = (false, false);
        for (message, attachments) in messages.iter().rev() {
            let (head, body) = self.message(message, attachments);
            let length = head.chars().count() + body.chars().count();
            // Only the newest is given in part.
            if length > room && given > 0 {
                break;
            }
            given += 1;
            attached |= !attachments.is_empty();
            if length > room {
                cut = true;
                let left = room.saturating_sub(head.chars().count());
                let body: String = body.chars().take(left).collect();
                pieces.push(piece(format!("{head}{body}\n")));
                pieces.push(Piece::Ours("The rest of this message is left out.\n"));
                break;
            }
            room -= length;
            let empty = body.is_empty();
            pieces.push(piece(head + &body));
            if empty {
                no_text = true;
                pieces.push(Piece::Ours("This message has no text that can be read.\n"));
            }
        }
        let older = messages.len() - given;
        if older > 0 {
            let text = format!("Older messages of the thread left out: {older}\n");
            pieces.push(piece(text));
        }
        tracing::info!(given, older, cut, "the agent opened a mail");
        let mut found = self.seen.found();
        found.mail.cut |= cut || older > 0;
        found.mail.no_text |= no_text;
        found.mail.attachments |= attached;
        if let Some(number) = number_of(place.arguments())
            && let Some(mail) = found.mail(number)
        {
            mail.opened = true;
        }
        Ok(pieces)
    }
}

impl<C: ToolCaller + Sync> Source for SearchMail<'_, C> {
    fn tool(&self) -> &Tool {
        &self.tool
    }

    fn goes_to(&self, arguments: &Value) -> Result<Vec<String>, &'static str> {
        self.mail.query(arguments)?;
        let accounts = self.mail.accounts.iter();
        Ok(accounts.map(|account| account.id.clone()).collect())
    }

    /// Before it is sent, whatever it finds.
    fn holds_mail(&self, _account: &str, _arguments: &Value) -> bool {
        true
    }

    fn read(&self, places: Vec<Cleared>) -> BoxFuture<'_, Result<Vec<Piece>, &'static str>> {
        Box::pin(self.mail.look(places))
    }
}

impl<C: ToolCaller + Sync> Source for ReadMail<'_, C> {
    fn tool(&self) -> &Tool {
        &self.tool
    }

    /// The one account that listed it (R-19).
    fn goes_to(&self, arguments: &Value) -> Result<Vec<String>, &'static str> {
        Ok(vec![self.mail.marked(arguments)?.0])
    }

    fn holds_mail(&self, _account: &str, _arguments: &Value) -> bool {
        true
    }

    fn read(&self, places: Vec<Cleared>) -> BoxFuture<'_, Result<Vec<Piece>, &'static str>> {
        Box::pin(self.mail.open(places))
    }
}
