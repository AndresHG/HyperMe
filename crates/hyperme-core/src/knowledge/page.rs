//! One page of the knowledge base: a Markdown file the user may edit at any time (spec 12, R-1,
//! R-4). It is read a line at a time and changed a line at a time: no Markdown library writes a
//! file back as it was, so every byte a change does not concern is copied as it is.

use serde::{Deserialize, Serialize};

/// What a page is about: its folder, and `type` in its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[serde(alias = "Person")]
    Person,
    #[serde(alias = "Organisation")]
    Organisation,
    /// A project or a topic.
    #[serde(
        alias = "Context",
        alias = "project",
        alias = "Project",
        alias = "topic",
        alias = "Topic"
    )]
    Context,
    #[serde(alias = "Meeting")]
    Meeting,
    #[serde(alias = "Me")]
    Me,
}

/// The lines between the two `---` at the top of a page.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Header {
    /// Known by this when the file is renamed or moved (R-7).
    pub id: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    #[serde(default)]
    pub aliases: OneOrMany,
    #[serde(default)]
    pub email: OneOrMany,
    /// A company's mail domains, by which a new address is known to be of it (R-20).
    #[serde(default)]
    pub domain: OneOrMany,
}

/// `email: a@b.example` and `email: [a@b.example]` say the same.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    Many(Vec<String>),
    One(String),
    /// `aliases:` with nothing after it.
    #[default]
    None,
}

impl OneOrMany {
    pub fn as_slice(&self) -> &[String] {
        match self {
            Self::Many(all) => all,
            Self::One(one) => std::slice::from_ref(one),
            Self::None => &[],
        }
    }
}

/// The header cannot be read, so nothing is written to the page (R-4). Says no word of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrokenHeader;

/// The parts of a page HyperMe writes facts in. A line anywhere else is the user's own (R-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    Now,
    History,
    /// Inside Now, the lines of facts whose home is another page (R-10). They are not facts of this
    /// one: a fact counts once, on its home page.
    Others,
}

impl Section {
    fn heading(self) -> &'static str {
        match self {
            Self::Now => "## Now",
            Self::History => "## History",
            Self::Others => "### From other pages",
        }
    }

    /// As a person may write it: any case, closing `#`s.
    fn named(title: &str) -> Option<Self> {
        [Self::Now, Self::History]
            .into_iter()
            .find(|s| s.heading()[3..].eq_ignore_ascii_case(title))
    }
}

/// A fact's line and the part of the page it is in, without its line ending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub section: Section,
    pub line: String,
}

/// One fact's line on one page: what it was, and what it becomes. `None` is "not there". Because
/// it says both, applying it twice changes nothing the second time, which is how a change cut
/// short by a crash is finished (R-3), and a line the user edited meanwhile is never written over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineEdit {
    pub fact: String,
    pub from: Option<Placed>,
    pub to: Option<Placed>,
}

/// A part of a page that is not a fact, as a merge changes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// A key of the header with all its lines.
    Key(String),
    /// Text of its own after everything else.
    End,
    /// The heading a page did not have, with the empty lines round it. It is made with the first
    /// line under it, and here only to be taken away with the last (R-22).
    Heading(Section),
    /// The page's last line, which had no line ending until something came after it: here too only
    /// to be as it was again.
    LastLine,
}

/// As [`LineEdit`], for a [`Part`]: its exact text, line endings included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartEdit {
    pub part: Part,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// The page's new text.
    Changed(String),
    /// The page already says so.
    Already,
    /// The line is neither what it was nor what it becomes: the user changed it, and that wins.
    Theirs,
    /// The new line would not be read back as it is: it would fall inside a block of code that
    /// is never closed, or it is not one line with this fact's id.
    Hidden,
}

/// Reads a page's header. A fact's id and a page's id are never made up here.
pub fn header(text: &str) -> Result<Header, BrokenHeader> {
    let (inside, _) = split_header(text).ok_or(BrokenHeader)?;
    let header: Header = serde_saphyr::from_str(inside).map_err(|_| BrokenHeader)?;
    if header.id.trim().is_empty() {
        return Err(BrokenHeader);
    }
    Ok(header)
}

/// The header's own lines, and where the rest of the page starts.
fn split_header(text: &str) -> Option<(&str, usize)> {
    let mut lines = text.split_inclusive('\n');
    // Some editors on Windows put a byte order mark first.
    let first = lines
        .next()
        .filter(|l| bare(l.trim_start_matches('\u{feff}')) == "---")?;
    let mut at = first.len();
    for line in lines {
        if bare(line) == "---" {
            return Some((&text[first.len()..at], at + line.len()));
        }
        at += line.len();
    }
    None
}

/// The heading of one of the two parts, which HyperMe makes when a fact needs it.
pub(super) fn is_part(line: &str) -> bool {
    [Section::Now, Section::History, Section::Others]
        .iter()
        .any(|part| part.heading() == bare(line))
}

/// A page without its header.
pub(super) fn body(text: &str) -> &str {
    split_header(text).map_or(text, |(_, at)| &text[at..])
}

/// A line without its ending and without spaces after it.
fn bare(line: &str) -> &str {
    line.trim_end()
}

/// The id at the end of a fact's line: `- words ^f3k9p2x7qa`.
pub fn fact_id(line: &str) -> Option<&str> {
    let (words, id) = bare(line).rsplit_once(" ^")?;
    let ours = id.len() == 10
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    (ours && words.starts_with("- ")).then_some(id)
}

struct Line<'a> {
    start: usize,
    /// With its ending.
    text: &'a str,
    /// The part this line is in, under a heading of the user's own inside it too; `None` in any
    /// other part and inside a block of code.
    section: Option<Section>,
    heading: bool,
}

/// The run of backticks or tildes that opens or closes a block of code, and what follows it.
fn fence(line: &str) -> Option<(&str, &str)> {
    let line = bare(line).trim_start();
    let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let long = line.len() - line.trim_start_matches(mark).len();
    (long >= 3).then(|| line.split_at(long))
}

/// A heading's level and title: `### From other pages ###`.
fn heading(line: &str) -> Option<(usize, &str)> {
    let line = bare(line);
    let line = line
        .strip_prefix("   ")
        .or(line.strip_prefix("  "))
        .or(line.strip_prefix(' '))
        .unwrap_or(line);
    let title = line.trim_start_matches('#');
    let level = line.len() - title.len();
    let ours = (1..=6).contains(&level) && (title.is_empty() || title.starts_with([' ', '\t']));
    let title = title.trim();
    let open = title.trim_end_matches('#');
    let title = if open.is_empty() || open.ends_with([' ', '\t']) {
        open.trim_end()
    } else {
        title
    };
    ours.then_some((level, title))
}

fn lines(text: &str) -> Vec<Line<'_>> {
    scan(text).0
}

/// The page's lines after its header, and the mark of a block of code that is never closed.
fn scan(text: &str) -> (Vec<Line<'_>>, Option<&str>) {
    let mut at = split_header(text).map_or(0, |(_, rest)| rest);
    // The part, and whether the lines here are copies from other pages, which are not facts of it.
    let (mut part, mut copies, mut open) = (None, false, None::<&str>);
    let mut all = Vec::new();
    for line in text[at..].split_inclusive('\n') {
        // As CommonMark has it: a block ends with at least as many of the same mark and nothing
        // after them, and ```x``` on one line is no block.
        let code = match (open, fence(line)) {
            (Some(mark), found) => {
                if found.is_some_and(|(m, after)| m.starts_with(mark) && after.is_empty()) {
                    open = None;
                }
                true
            }
            (None, Some((mark, after))) if mark.starts_with('~') || !after.contains('`') => {
                open = Some(mark);
                true
            }
            (None, _) => false,
        };
        let heading = if code { None } else { heading(line) };
        match heading {
            Some((1, _)) => part = None,
            Some((2, title)) => (part, copies) = (Section::named(title), false),
            Some((3, title)) => {
                copies = title.eq_ignore_ascii_case(&Section::Others.heading()[4..]);
            }
            // A smaller heading belongs to the one it is under.
            Some(_) | None => {}
        }
        all.push(Line {
            start: at,
            text: line,
            section: match part.filter(|_| !code) {
                Some(Section::Now) if copies => Some(Section::Others),
                Some(_) if copies => None,
                part => part,
            },
            heading: heading.is_some(),
        });
        at += line.len();
    }
    (all, open)
}

/// Every fact whose home this page is, in order, with its id.
pub fn facts(text: &str) -> Vec<(String, Placed)> {
    let mut all = known(text);
    all.retain(|(_, placed)| placed.section != Section::Others);
    all
}

/// The same with the lines from other pages: all HyperMe has to know of a page to tell later what
/// the user did to it.
pub fn known(text: &str) -> Vec<(String, Placed)> {
    lines(text)
        .iter()
        .filter_map(|l| {
            let id = fact_id(l.text)?;
            let line = bare(l.text).to_owned();
            Some((
                id.to_owned(),
                Placed {
                    section: l.section?,
                    line,
                },
            ))
        })
        .collect()
}

/// Every line of a list in the two parts, with its id if it has one: a line without is one the user
/// typed (R-16).
pub fn lines_of_facts(text: &str) -> Vec<(Option<String>, Placed)> {
    let mut all = lists(text);
    all.retain(|(_, placed)| placed.section != Section::Others);
    all
}

/// The same for the lines from other pages.
pub fn copies(text: &str) -> Vec<(Option<String>, Placed)> {
    let mut all = lists(text);
    all.retain(|(_, placed)| placed.section == Section::Others);
    all
}

fn lists(text: &str) -> Vec<(Option<String>, Placed)> {
    let line = |l: &Line<'_>| {
        let line = bare(l.text).to_owned();
        let section = l.section.filter(|_| line.starts_with("- "))?;
        Some((fact_id(l.text).map(str::to_owned), Placed { section, line }))
    };
    lines(text).iter().filter_map(line).collect()
}

/// Whether a fact's line is still in the file with words of its own, where it is not read as one.
/// The one from another page is: it says nothing of whether the fact is still at home.
pub fn still_has(text: &str, id: &str) -> bool {
    let copy = |l: &Line<'_>| l.section == Some(Section::Others) && bare(l.text).starts_with("- ");
    let all = lines(text);
    all.iter().any(|l| !copy(l) && says(l.text, id))
}

/// Whether any line of the page has this id after words, wherever it is. A reference to the line,
/// `[[Alex#^id]]`, is not it.
pub fn names_fact(text: &str, id: &str) -> bool {
    text.lines().any(|line| says(line, id))
}

fn says(line: &str, id: &str) -> bool {
    let mark = format!("^{id}");
    let mut words = line.match_indices(&mark).map(|(at, _)| &line[..at]);
    words.any(|w| !w.ends_with('#') && w.contains(char::is_alphanumeric))
}

/// Whether the line at `placed` has words of the user's under it, further in or right on the next
/// line, which Markdown reads as part of it: without it they would be under another fact.
pub fn has_notes(text: &str, placed: &Placed) -> bool {
    let all = lines(text);
    let is = |l: &Line<'_>| l.section == Some(placed.section) && bare(l.text) == bare(&placed.line);
    (0..all.len()).filter(|n| is(&all[*n])).any(|n| {
        let mut below = all[n + 1..].iter();
        let item = |l: &Line<'_>| ["- ", "* ", "+ "].iter().any(|m| l.text.starts_with(m));
        let right_below = below
            .clone()
            .next()
            .is_some_and(|l| !bare(l.text).is_empty() && !item(l) && heading(l.text).is_none());
        let next = below.find(|l| !bare(l.text).is_empty());
        right_below || next.is_some_and(|l| l.text.starts_with([' ', '\t']))
    })
}

/// Applies one edit to a page's text. The header must be readable (R-4).
pub fn apply(text: &str, edit: &LineEdit) -> Result<Applied, BrokenHeader> {
    header(text)?;
    let all = lines(text);
    let is =
        |l: &Line<'_>, p: &Placed| l.section == Some(p.section) && bare(l.text) == bare(&p.line);
    // A line the user typed has no id until this edit gives it one: it is known by its words.
    let typed = edit
        .from
        .as_ref()
        .filter(|from| fact_id(&from.line).is_none());
    // A page may have a fact and, until it is taken away, its line from another page.
    let ends = [&edit.from, &edit.to].map(|p| p.as_ref().map(|p| p.section == Section::Others));
    let mut there = all
        .iter()
        .filter(|l| {
            let copy = l.section.map(|s| s == Section::Others);
            copy.is_some() && ends.contains(&copy)
        })
        .filter(|l| fact_id(l.text) == Some(&edit.fact) || typed.is_some_and(|from| is(l, from)))
        .peekable();
    let done = match &edit.to {
        // With a copy of the old line still there, the edit is that copy's.
        Some(to) => {
            let copy = |from: &Placed| typed.is_none() && from != to;
            there.clone().any(|l| is(l, to))
                && !edit
                    .from
                    .as_ref()
                    .is_some_and(|from| copy(from) && there.clone().any(|l| is(l, from)))
        }
        None => there.peek().is_none(),
    };
    if done {
        return Ok(Applied::Already);
    }
    let old = match &edit.from {
        Some(from) => match there.find(|l| is(l, from)) {
            Some(line) => Some(line),
            None => return Ok(Applied::Theirs),
        },
        None if there.peek().is_some() => return Ok(Applied::Theirs),
        None => None,
    };
    let ending = ending(text);
    let new = match (old, &edit.to) {
        // In its place, with the line ending it had.
        (Some(old), Some(to)) if old.section == Some(to.section) => {
            let words = bare(old.text).len();
            splice(text, old.start, words, &to.line)
        }
        (old, to) => {
            // With every copy of it there: a fact that leaves Now is not current in another line.
            let copies = |l: &&Line<'_>| match (old, &edit.from) {
                (Some(old), _) if old.start == l.start => true,
                (Some(_), Some(from)) => typed.is_none() && is(l, from),
                _ => false,
            };
            let mut cut = text.to_owned();
            for line in all.iter().rev().filter(copies) {
                cut = splice(&cut, line.start, line.text.len(), "");
            }
            match to {
                Some(to) if !lines(&cut).iter().any(|l| is(l, to)) => insert(&cut, to, ending),
                _ => cut,
            }
        }
    };
    let read_back = |to: &Placed| {
        known(&new)
            .iter()
            .any(|(id, p)| *id == edit.fact && p.section == to.section && p.line == bare(&to.line))
    };
    if edit.to.as_ref().is_some_and(|to| !read_back(to)) {
        return Ok(Applied::Hidden);
    }
    Ok(Applied::Changed(new))
}

/// Whether two pages say the same, but for empty lines and the headings HyperMe makes: a fact taken
/// off a new page leaves its heading there.
pub fn same_but_headings(one: &str, other: &str) -> bool {
    let says = |text: &'_ str| -> Vec<String> {
        let lines = text.lines().filter(|l| !bare(l).is_empty() && !is_part(l));
        lines.map(|l| bare(l).to_owned()).collect()
    };
    says(one) == says(other)
}

/// The line ending the page uses.
pub(super) fn ending(text: &str) -> &'static str {
    let first = text.split_inclusive('\n').next();
    if first.is_some_and(|l| l.ends_with("\r\n")) {
        "\r\n"
    } else {
        "\n"
    }
}

/// A key of the header as it is written: its line, and the ones below that belong to it.
pub fn key<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (inside, _) = split_header(text)?;
    key_at(inside, name).map(|at| &inside[at])
}

/// Where a key is in a header's text.
fn key_at(inside: &str, name: &str) -> Option<std::ops::Range<usize>> {
    let mut at = 0;
    let mut found = None;
    for line in inside.split_inclusive('\n') {
        let end = at + line.len();
        let own = line.strip_prefix(name).is_some_and(|l| l.starts_with(':'));
        match found {
            None if own => found = Some((at, end)),
            Some((start, _)) if line.starts_with([' ', '\t', '-']) => found = Some((start, end)),
            Some(_) => break,
            None => {}
        }
        at = end;
    }
    found.map(|(start, end)| start..end)
}

/// Applies one edit to a part of a page; what it gives means the same as for [`apply`].
pub fn apply_part(text: &str, edit: &PartEdit) -> Result<Applied, BrokenHeader> {
    header(text)?;
    let (_, rest) = split_header(text).ok_or(BrokenHeader)?;
    if let Part::Heading(section) = edit.part {
        let empty = edit.from.as_deref().filter(|_| edit.to.is_none());
        let without = empty.and_then(|made| without_heading(text, section, made));
        return Ok(without.map_or(Applied::Already, Applied::Changed));
    }
    if matches!(edit.part, Part::LastLine) {
        let (Some(from), Some(to)) = (&edit.from, &edit.to) else {
            return Ok(Applied::Already);
        };
        let last = text.split_inclusive('\n').next_back();
        let back = last == Some(from.as_str()) && from.trim_end_matches(['\r', '\n']) == to;
        return Ok(if back {
            Applied::Changed(format!("{}{to}", &text[..text.len() - from.len()]))
        } else {
            Applied::Already
        });
    }
    // What was added to a page of a header alone begins with the ending of its last line.
    let body = text[..rest].trim_end_matches(['\r', '\n']).len();
    let now = match (&edit.part, &edit.from, &edit.to) {
        (Part::Key(name), ..) => key(text, name),
        (Part::End, from, to) => {
            let there = |t: &&String| text[body..].contains(t.as_str());
            let found = to.as_ref().filter(there);
            found.or(from.as_ref().filter(there)).map(String::as_str)
        }
        (Part::Heading(_) | Part::LastLine, ..) => None,
    };
    if now == edit.to.as_deref() {
        return Ok(Applied::Already);
    }
    if now != edit.from.as_deref() {
        return Ok(Applied::Theirs);
    }
    let at = match (now, &edit.part) {
        // The last one, where the edit put it.
        (Some(now), Part::End) => text.rfind(now),
        (Some(now), Part::Key(_)) => Some(now.as_ptr() as usize - text.as_ptr() as usize),
        (None, Part::End) => Some(text.len()),
        (None, Part::Key(_)) => text[..rest].trim_end().rfind("---"),
        (_, Part::Heading(_) | Part::LastLine) => None,
    };
    let new = edit.to.as_deref().unwrap_or_default();
    let (at, len) = (at.unwrap_or(rest), now.map_or(0, str::len));
    let new = match edit.part {
        Part::End if new.is_empty() => cut(text, at, len),
        _ => splice(text, at, len, new),
    };
    let hidden = matches!(edit.part, Part::End) && now.is_none() && scan(text).1.is_some();
    if hidden || header(&new).is_err() {
        return Ok(Applied::Hidden);
    }
    Ok(Applied::Changed(new))
}

/// Whether the text has a header, even one that cannot be read. A note of the user's has none.
pub fn has_header(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').starts_with("---")
}

/// The page's title: its first heading of the first level.
pub fn title(text: &str) -> Option<&str> {
    let all = lines(text);
    let heads = all.iter().filter(|l| l.heading);
    let mut titles = heads.filter_map(|l| heading(l.text));
    titles
        .find(|(level, _)| *level == 1)
        .map(|(_, title)| title)
}

/// The lines of a header without those of the keys in `known`, but for the ones with a comment.
pub fn own_keys(text: &str, known: &[&str]) -> String {
    let Some((inside, _)) = split_header(text) else {
        return String::new();
    };
    let mut own = inside.to_owned();
    for name in known {
        if let Some(at) = key_at(&own, name).filter(|at| comments(&own[at.clone()]).is_empty()) {
            own.replace_range(at, "");
        }
    }
    closed(own.trim_end())
}

/// The user's comments in the lines of a header: from a # after a space, outside quotes.
pub fn comments(lines: &str) -> Vec<&str> {
    let comment = |line: &'_ str| {
        let (mut quote, mut last, mut before) = (None, ' ', ':');
        for (at, c) in line.char_indices() {
            match (quote, c) {
                (None, '#') if last.is_whitespace() => return Some(at + 1),
                // Only where a value begins: the apostrophe of "Rock 'n Roll" opens nothing.
                (None, '"' | '\'') if matches!(before, ':' | '[' | ',' | '-') => quote = Some(c),
                (Some(q), c) if c == q => quote = None,
                _ => {}
            }
            last = c;
            if !c.is_whitespace() {
                before = c;
            }
        }
        None
    };
    let all = lines.lines();
    all.filter_map(|line| Some(line[comment(line)?..].trim()))
        .collect()
}

/// The user's text with a block of code they left open closed, so that it takes in nothing below.
fn closed(own: &str) -> String {
    match scan(own).1 {
        Some(mark) => format!("{own}{}{mark}", ending(own)),
        None => own.to_owned(),
    }
}

/// What is on a page besides its header, its title, its facts and the headings of its two parts: the
/// user's own text. Empty when there is none.
pub fn own_text(text: &str) -> String {
    let (all, open) = scan(text);
    let mut title = true;
    let ours = |l: &&Line<'_>| {
        let fact = l.section.is_some() && fact_id(l.text).is_some();
        let named = heading(l.text).filter(|_| l.heading);
        let copies = l.section == Some(Section::Others);
        let part = named.is_some_and(|(level, t)| match level {
            2 => Section::named(t).is_some(),
            3 => copies,
            _ => false,
        });
        let first = named.is_some_and(|(level, _)| level == 1) && std::mem::take(&mut title);
        !(fact || part || first)
    };
    let own: String = all.iter().filter(ours).map(|l| l.text).collect();
    let own = own.trim_matches(['\r', '\n']).trim_end();
    match open {
        Some(mark) => format!("{own}{}{mark}", ending(text)),
        None => own.to_owned(),
    }
}

fn splice(text: &str, at: usize, len: usize, new: &str) -> String {
    [&text[..at], new, &text[at + len..]].concat()
}

/// The page without a heading that was `made`, when nothing is under it. The lines above and below
/// stay two lines, whatever the user did there since.
fn without_heading(text: &str, section: Section, made: &str) -> Option<String> {
    let all = lines(text);
    let mut same = (0..all.len()).filter(|n| all[*n].heading && all[*n].section == Some(section));
    // With one of the user's own beside it, which is which cannot be told.
    let (Some(at), None) = (same.next(), same.next()) else {
        return None;
    };
    // A smaller heading is under it too.
    let under = |l: &&Line<'_>| !l.heading || heading(l.text).is_some_and(|(level, _)| level > 2);
    let below = all[at + 1..].iter().take_while(under);
    let start = all[at].start.checked_sub(made.rfind(section.heading())?)?;
    let empty = below.into_iter().all(|l| bare(l.text).is_empty());
    if !empty || !text.get(start..)?.starts_with(made) {
        return None;
    }
    Some(cut(text, start, made.len()))
}

/// The text without a part of it. The lines above and below stay two lines: what goes may begin with
/// the ending of the line above.
fn cut(text: &str, at: usize, len: usize) -> String {
    let after = &text[at + len..];
    let ended = text[..at].ends_with('\n') || after.is_empty() || after.starts_with(['\r', '\n']);
    splice(text, at, len, if ended { "" } else { ending(text) })
}

/// The heading that `edit` makes on this page, if it makes one, as [`Part::Heading`] keeps it.
pub fn made_heading(text: &str, edit: &LineEdit) -> Option<PartEdit> {
    let section = edit.to.as_ref()?.section;
    let is = |l: &Line<'_>| l.heading && l.section == Some(section);
    if lines(text).iter().any(is) {
        return None;
    }
    let back = LineEdit {
        from: edit.to.clone(),
        to: None,
        ..edit.clone()
    };
    let Ok(Applied::Changed(with)) = apply(text, edit) else {
        return None;
    };
    let Ok(Applied::Changed(with)) = apply(&with, &back) else {
        return None;
    };
    let heading = lines(&with).iter().find(|l| is(l))?.start;
    let more = with.len().checked_sub(text.len())?;
    // Where taking that much out gives the page as it was, from the start of a line: a heading made
    // above one of the user's begins as theirs does, and must not end in the middle of it.
    let starts =
        |at: usize| at == 0 || with[..at].ends_with('\n') || with[at..].starts_with(['\r', '\n']);
    let start = (0..=heading).rev().find(|at| {
        with.get(..*at) == text.get(..*at)
            && with.get(at + more..) == text.get(*at..)
            && starts(*at)
    })?;
    Some(PartEdit {
        part: Part::Heading(section),
        from: None,
        to: with.get(start..start + more).map(str::to_owned),
    })
}

/// Puts a line after the last one of its part; a part that is not there yet is made: Now before
/// History, and the lines from other pages at the end of Now.
fn insert(text: &str, placed: &Placed, ending: &str) -> String {
    let all = lines(text);
    let line = bare(&placed.line);
    let head = all
        .iter()
        .position(|l| l.heading && l.section == Some(placed.section));
    let (at, new) = if let Some(head) = head {
        let end = all[head + 1..]
            .iter()
            .position(|l| l.heading)
            .map_or(all.len(), |n| head + 1 + n);
        // After its last line with words; the empty lines before the next heading stay below.
        let last = all[head..end]
            .iter()
            .rfind(|l| !bare(l.text).is_empty())
            .unwrap_or(&all[head]);
        (last.start + last.text.len(), format!("{line}{ending}"))
    } else if let Some(end) = end_of_now(&all).filter(|_| placed.section == Section::Others) {
        let head = placed.section.heading();
        (end, format!("{ending}{head}{ending}{line}{ending}"))
    } else {
        let now = Section::Now.heading();
        let mut part = format!("{}{ending}{line}{ending}", placed.section.heading());
        if placed.section == Section::Others {
            part = format!("{now}{ending}{part}");
        }
        let history = all
            .iter()
            .find(|l| l.heading && l.section == Some(Section::History));
        match history {
            Some(history) => (history.start, format!("{part}{ending}")),
            None => {
                let gap = all.last().is_some_and(|l| !bare(l.text).is_empty());
                let gap = if gap { ending } else { "" };
                (text.len(), format!("{gap}{part}"))
            }
        }
    };
    // The file's last line may have no ending.
    let join = if at > 0 && !text[..at].ends_with('\n') {
        ending
    } else {
        ""
    };
    splice(text, at, 0, &format!("{join}{new}"))
}

/// Where the last line with words of Now ends, under the user's own headings in it too.
fn end_of_now(all: &[Line<'_>]) -> Option<usize> {
    let head = all
        .iter()
        .position(|l| l.heading && l.section == Some(Section::Now))?;
    let next = |l: &Line<'_>| l.heading && heading(l.text).is_some_and(|(level, _)| level < 3);
    let end = all[head + 1..].iter().position(next);
    let end = end.map_or(all.len(), |n| head + 1 + n);
    let last = all[head..end].iter().rfind(|l| !bare(l.text).is_empty())?;
    Some(last.start + last.text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "---\nid: 7f3k2m9q\ntype: person\naliases: [Alex, Lexi]\nemail: alex@acme.example\ncolour:   'mine'\n---\n# Alex  Example\n\n*My own words*  \n\n## Now\n- works at [[Acme]] (2024-03 →) ^f3k9p2x7qa\n*  a star of mine\n- prefers a call to email (2026-11-12) · told ^f8d1x0m4rt\n\n\n## Notes\n- mine, not a fact\n```\n## Now\n- in code ^faaaaaaaaa\n```\n\n## History\n- worked at [[Globex]] ^f1a4c6h3vy";

    fn at(section: Section, line: &str) -> Option<Placed> {
        Some(Placed {
            section,
            line: line.into(),
        })
    }

    fn edit(fact: &str, from: Option<Placed>, to: Option<Placed>) -> LineEdit {
        LineEdit {
            fact: fact.into(),
            from,
            to,
        }
    }

    const OLD: &str = "- prefers a call to email (2026-11-12) · told ^f8d1x0m4rt";
    const NEW: &str = "- prefers email (2026-12-23) · told ^f8d1x0m4rt";
    const ADDED: &str = "- plays chess ^f0q7r4c9ze";

    /// The page after an edit, which must be all it takes: a second time changes nothing (AC-1).
    #[track_caller]
    fn applied(text: &str, edit: &LineEdit) -> String {
        let Applied::Changed(new) = apply(text, edit).unwrap() else {
            panic!("nothing changed")
        };
        assert_eq!(apply(&new, edit), Ok(Applied::Already));
        new
    }

    /// AC-3: each kind of edit changes its line and no other byte, with either line ending.
    #[test]
    fn only_the_line_changes() {
        let cases = [
            (
                edit("f8d1x0m4rt", at(Section::Now, OLD), at(Section::Now, NEW)),
                PAGE.replace(OLD, NEW),
            ),
            (
                edit("f8d1x0m4rt", at(Section::Now, OLD), None),
                PAGE.replace(&format!("{OLD}\n"), ""),
            ),
            (
                edit("f0q7r4c9ze", None, at(Section::Now, ADDED)),
                PAGE.replace(OLD, &format!("{OLD}\n{ADDED}")),
            ),
            // The last line has no ending: it gets one, and only it.
            (
                edit(
                    "f8d1x0m4rt",
                    at(Section::Now, OLD),
                    at(Section::History, OLD),
                ),
                PAGE.replace(&format!("{OLD}\n"), "") + "\n" + OLD + "\n",
            ),
        ];
        for (edit, want) in cases {
            assert_eq!(applied(PAGE, &edit), want);
            let windows = |s: &str| s.replace('\n', "\r\n");
            assert_eq!(applied(&windows(PAGE), &edit), windows(&want));
        }
    }

    /// AC-3: a part that is missing is made, Now above History.
    #[test]
    fn a_missing_part_is_made() {
        let head = "---\nid: a\ntype: me\n---\n";
        let now = edit("f0q7r4c9ze", None, at(Section::Now, ADDED));
        assert_eq!(applied(head, &now), format!("{head}## Now\n{ADDED}\n"));
        let text = format!("{head}# Me\n\n## History\n{OLD}\n");
        assert_eq!(
            applied(&text, &now),
            format!("{head}# Me\n\n## Now\n{ADDED}\n\n## History\n{OLD}\n")
        );
        let text = format!("{head}# Me");
        assert_eq!(
            applied(&text, &now),
            format!("{head}# Me\n\n## Now\n{ADDED}\n")
        );
    }

    /// R-16: headings as people write them are the same parts, and their own headings inside Now
    /// hide nothing.
    #[test]
    fn headings_as_people_write_them() {
        let head = "\u{feff}---\nid: a\ntype: Person\n---\n";
        for now in ["## now", "  ## Now ##", "##\tNOW", "## Now\n### Work"] {
            let text = format!(
                "{head}{now}\n{OLD}\n### From other pages\n#### 2026\n- a copy ^f5t2w8k1nb\n### Mine\n{ADDED}\n"
            );
            let ids: Vec<_> = facts(&text).into_iter().map(|(id, _)| id).collect();
            assert_eq!(ids, ["f8d1x0m4rt", "f0q7r4c9ze"], "{now}");
            let add = edit("fnewnewnew", None, at(Section::Now, "- new ^fnewnewnew"));
            assert_eq!(
                applied(&text, &add).matches("\n##").count(),
                text.matches("\n##").count(),
                "{now}"
            );
        }
    }

    /// AC-3: blocks of code end where Markdown ends them, and a line that would be hidden in one,
    /// or would not be read back, is not written.
    #[test]
    fn a_line_is_written_only_where_it_is_read_back() {
        let head = "---\nid: a\ntype: me\n---\n## Now\n";
        let add = edit("f0q7r4c9ze", None, at(Section::Now, ADDED));
        for closed in [
            "```x``` is a command",
            "````\n```\n````",
            "~~~\n```\n~~~",
            "```\n``` no\n```",
        ] {
            let text = format!("{head}{closed}\n{OLD}\n");
            assert_eq!(facts(&text).len(), 1, "{closed}");
            applied(&text, &add);
        }
        let open = format!("{head}```\nnever closed\n");
        assert_eq!(apply(&open, &add), Ok(Applied::Hidden));
        for line in [
            "- one\n## History\n- said ^f0q7r4c9ze",
            "- another id ^f8d1x0m4rt",
            "no list ^f0q7r4c9ze",
        ] {
            let add = edit("f0q7r4c9ze", None, at(Section::Now, line));
            assert_eq!(apply(head, &add), Ok(Applied::Hidden), "{line}");
        }
    }

    /// AC-3, R-16: a line the user changed, moved or deleted is not written over.
    #[test]
    fn the_users_line_wins() {
        let change = edit("f8d1x0m4rt", at(Section::Now, OLD), at(Section::Now, NEW));
        let theirs = [
            PAGE.replace("a call to email", "a letter"),
            PAGE.replace(&format!("{OLD}\n"), ""),
            PAGE.replace(&format!("{OLD}\n"), "") + "\n" + OLD,
        ];
        for text in theirs {
            assert_eq!(apply(&text, &change), Ok(Applied::Theirs), "{text}");
        }
        let add = edit("f8d1x0m4rt", None, at(Section::Now, NEW));
        assert_eq!(apply(PAGE, &add), Ok(Applied::Theirs));
    }

    /// R-16: only lines with an id under Now and History are facts; code and other parts are not.
    #[test]
    fn facts_are_read_from_their_two_parts() {
        let found: Vec<_> = facts(PAGE)
            .into_iter()
            .map(|(id, p)| (id, p.section))
            .collect();
        let want = [
            ("f3k9p2x7qa", Section::Now),
            ("f8d1x0m4rt", Section::Now),
            ("f1a4c6h3vy", Section::History),
        ];
        assert_eq!(found, want.map(|(id, s)| (id.to_owned(), s)));
    }

    #[test]
    fn a_header_is_read_as_the_user_may_write_it() {
        let read = header(PAGE).unwrap();
        assert_eq!((read.id.as_str(), read.kind), ("7f3k2m9q", Kind::Person));
        assert_eq!(read.aliases.as_slice(), ["Alex", "Lexi"]);
        assert_eq!(read.email.as_slice(), ["alex@acme.example"]);
        let read = header("---\r\nid: '12345'\r\ntype: project\r\naliases:\r\n---").unwrap();
        assert_eq!((read.id.as_str(), read.kind), ("12345", Kind::Context));
        assert!(read.aliases.as_slice().is_empty());
        // An id of digits alone, unquoted, is still the user's id.
        assert_eq!(
            header("---\nid: 12345\ntype: me\n---\n").unwrap().id,
            "12345"
        );
    }

    /// AC-3: nothing is written to a page whose header cannot be read.
    #[test]
    fn a_broken_header_is_left_alone() {
        let add = edit("f0q7r4c9ze", None, at(Section::Now, ADDED));
        for head in [
            "",
            "# Alex\n",
            "---\nid: a\ntype: person\n",
            "---\nid: [a\ntype: person\n---\n",
            "---\ntype: person\n---\n",
            "---\nid: ''\ntype: person\n---\n",
            "---\nid: a\ntype: starship\n---\n",
            "---\nid: a\nid: b\ntype: person\n---\n",
        ] {
            assert_eq!(apply(head, &add), Err(BrokenHeader), "{head}");
        }
    }

    /// R-10: the lines from other pages go at the end of Now, below the user's own headings in it and
    /// above the next part.
    #[test]
    fn lines_from_other_pages_go_last_in_now() {
        let now = "---\nid: k\ntype: person\n---\n## Now\n- plays chess ^faaaaaaaaa\n### Work\n- sells tea ^fbbbbbbbbb\n";
        let line = "- knows [[Alex]] ^fccccccccc";
        let new = edit("fccccccccc", None, at(Section::Others, line));
        assert_eq!(
            applied(&format!("{now}## Notes\n- mine\n"), &new),
            format!("{now}\n### From other pages\n{line}\n## Notes\n- mine\n")
        );
    }

    /// AC-10: a heading made above History is kept as it was put there, from the start of its line.
    #[test]
    fn a_heading_made_above_history() {
        let text = "---\nid: k\ntype: person\n---\nmine\n\n## History\n- plays chess ^faaaaaaaaa\n";
        let new = edit("f0q7r4c9ze", None, at(Section::Now, ADDED));
        let made = made_heading(text, &new).unwrap();
        assert_eq!(made.to.as_deref(), Some("## Now\n\n"));
    }

    /// AC-10: the heading of the lines from other pages is not the user's text; one of theirs is.
    #[test]
    fn own_text_has_only_their_headings() {
        let text = "## Now\n### From other pages\n- plays chess ^faaaaaaaaa\n### Work\n";
        assert_eq!(own_text(text), "### Work");
    }

    /// R-16: notes are of the line they are under, not of another in the same part.
    #[test]
    fn notes_are_of_the_line_above_them() {
        let (one, two) = ("- plays chess ^faaaaaaaaa", "- sells tea ^fbbbbbbbbb");
        let text = format!("## Now\n{one}\n{two}\n  on Mondays\n");
        let noted = [one, two].map(|line| has_notes(&text, &at(Section::Now, line).unwrap()));
        assert_eq!(noted, [false, true]);
    }
}
