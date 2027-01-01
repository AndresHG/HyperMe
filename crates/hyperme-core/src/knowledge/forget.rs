//! Forget (spec 12, R-18, and `forget.md`): what is looked for, and what is cut from the log. Nothing
//! here writes, and nothing it keeps has a word of a fact.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::change::Change;
use super::copies::shown;
use super::fact::Fact;
use super::page::{self, Applied, LineEdit, Part, Placed};
use super::who::words;

/// In the place of the source's words of a fact that stays. Not empty: that is how a fact that came
/// in is told from one that was changed later.
pub const FORGOTTEN: &str = "(forgotten)";

/// Fewer words than these are in too many places to say whose they are.
const FEWEST: usize = 3;

/// All that Forget erases, decided before the user's yes: after it nothing is searched for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forgot {
    pub fact: String,
    /// The same fact from before, taken back since: only the log has it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<String>,
    /// Its lines on the pages.
    pub lines: Vec<Mark>,
    /// Other facts whose source's words go.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Came>,
    /// Other facts whose source's title goes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub titles: Vec<Came>,
}

/// One line of one page, exactly as it was: its page's id and a hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub page: String,
    pub line: String,
}

impl Mark {
    pub fn of(page: &str, placed: &Placed) -> Self {
        let hash = Sha256::digest(format!("{:?} {}", placed.section, placed.line));
        Self {
            page: page.to_owned(),
            line: hash.iter().map(|b| format!("{b:02x}")).collect(),
        }
    }
}

/// A fact as one change brought it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Came {
    pub change: String,
    pub fact: String,
}

impl Forgot {
    pub fn has(&self, fact: &str) -> bool {
        self.fact == fact || self.before.iter().any(|id| id == fact)
    }

    /// A change as the log keeps it from now on. `None` when it has nothing of the fact.
    pub fn cut(&self, change: &Change) -> Option<Change> {
        let mut left = change.clone();
        // In its place and without its lines: a merge is known by its first edit, and the fact that
        // another one ended by the edit before it.
        for edit in left.edits.iter_mut().filter(|e| self.has(&e.edit.fact)) {
            (edit.edit.from, edit.edit.to) = (None, None);
        }
        left.details.retain(|detail| !self.has(&detail.fact));
        for page in left.new_pages.iter_mut().chain(&mut left.gone_pages) {
            page.text = self.without(&page.text);
        }
        for part in left.parts.iter_mut().map(|part| &mut part.edit) {
            let ours = |line: &Option<String>| {
                let id = line.as_deref().and_then(page::fact_id);
                id.is_some_and(|id| self.has(id))
            };
            if part.part == Part::LastLine && (ours(&part.from) || ours(&part.to)) {
                (part.from, part.to) = (None, None);
            }
        }
        for detail in &mut left.details {
            let is = |came: &Came| came.change == change.id && came.fact == detail.fact;
            if self.said.iter().any(is) {
                FORGOTTEN.clone_into(&mut detail.said);
            }
            if let Some(source) = &mut detail.source
                && self.titles.iter().any(is)
            {
                FORGOTTEN.clone_into(&mut source.title);
            }
        }
        (left != *change).then_some(left)
    }

    /// A page's text without the lines of the fact.
    pub fn without(&self, text: &str) -> String {
        let mut left = text.to_owned();
        for (fact, placed) in page::known(text) {
            if self.has(&fact)
                && let Ok(Applied::Changed(new)) = page::apply(&left, &taken(fact, placed))
            {
                left = new;
            }
        }
        left
    }
}

/// The edit that takes a line away.
pub fn taken(fact: String, placed: Placed) -> LineEdit {
    LineEdit {
        fact,
        from: Some(placed),
        to: None,
    }
}

/// The words that are looked for: each a run of whole words, folded.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Words {
    all: Vec<Vec<String>>,
    /// Every word of them, of the short ones too, for what is kept word by word.
    each: Vec<String>,
    /// Some were too few to look for, and the card says so.
    pub short: bool,
}

/// Says none of them (R-79).
impl std::fmt::Debug for Words {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Words({})", self.all.len())
    }
}

impl Words {
    /// Each of `texts` that is long enough to look for.
    pub fn of<'a>(texts: impl IntoIterator<Item = &'a str>) -> Self {
        let mut all: Vec<_> = texts.into_iter().map(fold).collect();
        let short = all.iter().any(|run| (1..FEWEST).contains(&run.len()));
        let mut each = all.concat();
        each.sort();
        each.dedup();
        all.retain(|run| run.len() >= FEWEST);
        all.sort();
        all.dedup();
        Self { all, each, short }
    }

    /// Whether a text has any single word of them.
    pub fn share_one(&self, text: &str) -> bool {
        fold(text).iter().any(|word| self.each.contains(word))
    }

    pub fn are_in(&self, text: &str) -> bool {
        self.run_in(text).is_some()
    }

    fn run_in(&self, text: &str) -> Option<&[String]> {
        if self.all.is_empty() {
            return None;
        }
        let text = fold(text);
        let there = |run: &&Vec<String>| text.windows(run.len()).any(|w| w == run.as_slice());
        self.all.iter().find(there).map(Vec::as_slice)
    }

    /// The lines of a text that hold them, as a person reads them. Where they go over the end of a
    /// line, the words themselves.
    pub fn lines(&self, text: &str) -> Vec<String> {
        if !self.are_in(text) {
            return Vec::new();
        }
        let (mut all, mut between) = (Vec::new(), String::new());
        let over = |between: &str| self.run_in(between).map(|run| run.join(" "));
        for line in text.lines() {
            if self.are_in(line) {
                all.extend(over(&std::mem::take(&mut between)));
                let fact = Fact::read(line);
                all.push(fact.map_or_else(|| shown(line.trim()), |fact| shown(&fact.words)));
            } else {
                between.push_str(line);
                between.push('\n');
            }
        }
        all.extend(over(&between));
        all
    }

    /// The same for every text inside a value, so that no field is passed over.
    pub fn lines_of(&self, value: &Value) -> Vec<String> {
        match value {
            Value::String(text) => self.lines(text),
            Value::Array(all) => all.iter().flat_map(|v| self.lines_of(v)).collect(),
            Value::Object(all) => all.values().flat_map(|v| self.lines_of(v)).collect(),
            _ => Vec::new(),
        }
    }
}

/// Whether two texts are the same words.
pub fn same(one: &str, other: &str) -> bool {
    fold(one) == fold(other)
}

fn fold(text: &str) -> Vec<String> {
    words(&shown(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 12, AC-8i: the words looked for are whole runs of three or more, and a shorter one is said. What is
    /// kept word by word is known by any word of them, of a short one too, however it is written.
    #[test]
    fn a_word_to_forget_is_known_alone_and_another_is_not() {
        let words = Words::of(["Ana keeps the Bicycle", "Calle Mayor"]);
        assert!(words.short);
        assert!(words.are_in("Yesterday ana keeps the bicycle again"));
        for apart in ["Ana has the bicycle", "Calle Mayor", "umbrella"] {
            assert!(!words.are_in(apart), "{apart}");
        }
        for word in ["bicycle", "BICYCLE", "mayor", "my bicycle"] {
            assert!(words.share_one(word), "{word}");
        }
        for word in ["umbrella", "bicycles", "may", ""] {
            assert!(!words.share_one(word), "{word}");
        }
        assert!(!Words::of([]).share_one("bicycle"));
    }
}
