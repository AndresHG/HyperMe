//! Automatic quality signals for one output against the owner's corrected text (AC-1, AC-2).
//! Ported from `spikes/flowbench/src/quality.rs`, with the same definitions, so numbers compare
//! with Phase 0's. The owner's reading stays the judge.
//!
//! - **Zero-edit:** the output equals the gold text once spacing is normalised.
//! - **Edits per 100 characters:** character edit distance to the gold text.
//! - **Fillers left:** hesitations that carry no meaning in any context. Words that only
//!   sometimes are fillers (bueno, pues, like) are left out, so this undercounts.
//! - **Internal names:** names from the user's dictionary, counted in the gold and the output.

use std::ops::AddAssign;

/// Hesitations in English and Spanish that are never wanted in typed text.
const FILLERS: &[&str] = &[
    "um", "umm", "uh", "uhh", "uhm", "er", "erm", "hmm", "mm", "mmm", "eh", "ehh", "em", "ehm",
];
/// Filler phrases, matched as whole words.
const FILLER_PHRASES: &[&[&str]] = &[&["o", "sea"], &["you", "know"]];

/// Lower case, words only: punctuation dropped, so "Um," is the word "um".
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Filler words and phrases in `text`.
pub fn fillers(text: &str) -> usize {
    let words = words(text);
    let single = words
        .iter()
        .filter(|w| FILLERS.contains(&w.as_str()))
        .count();
    let phrases = FILLER_PHRASES
        .iter()
        .map(|phrase| {
            words
                .windows(phrase.len())
                .filter(|window| window.iter().zip(phrase.iter()).all(|(w, p)| w == p))
                .count()
        })
        .sum::<usize>();
    single + phrases
}

/// Spacing collapsed to single spaces, line breaks kept, ends trimmed.
pub fn normalise(text: &str) -> String {
    text.trim()
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The cleanup changed nothing but spacing.
pub fn unchanged(raw: &str, cleaned: &str) -> bool {
    normalise(raw) == normalise(cleaned)
}

/// Levenshtein distance over characters.
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(ca != cb);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// Comparison of one output with the gold text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AgainstGold {
    pub zero_edit: bool,
    /// Character edits per 100 characters of the gold text (of the output when the gold is
    /// empty).
    pub edits_per_100: f64,
}

pub fn against_gold(output: &str, gold: &str) -> AgainstGold {
    let (output, gold) = (normalise(output), normalise(gold));
    let distance = edit_distance(&output, &gold);
    // A gold text of nothing (only background voices were heard, spec 267): every character
    // typed is an edit, so the rate is over the output and any output is 100.
    let base = match gold.chars().count() {
        0 => output.chars().count(),
        n => n,
    };
    AgainstGold {
        zero_edit: distance == 0,
        edits_per_100: 100.0 * distance as f64 / base.max(1) as f64,
    }
}

/// The written names in a dictionary file in flowbench's format: one term per line, the
/// written form before an optional `:` and its sound-alikes, `#` for comments.
pub fn parse_names(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split(':').next().unwrap_or_default().trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// How often `name` appears in `text` as a whole word or phrase, case-sensitive.
pub fn occurrences(text: &str, name: &str) -> usize {
    if name.is_empty() {
        return 0;
    }
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(name)
        .filter(|(at, _)| {
            boundary(text[..*at].chars().next_back())
                && boundary(text[at + name.len()..].chars().next())
        })
        .count()
}

/// Internal names in one output, or summed over many.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NameScore {
    /// Occurrences of the names in the gold texts.
    pub expected: usize,
    /// Of those, how many the output has.
    pub right: usize,
    /// Occurrences in the output beyond the gold's: a name written where none was said.
    pub wrong: usize,
}

impl AddAssign for NameScore {
    fn add_assign(&mut self, other: Self) {
        self.expected += other.expected;
        self.right += other.right;
        self.wrong += other.wrong;
    }
}

/// Scores the names in one output against its gold text.
pub fn names(output: &str, gold: &str, names: &[String]) -> NameScore {
    let mut score = NameScore::default();
    for name in names {
        let (want, got) = (occurrences(gold, name), occurrences(output, name));
        score += NameScore {
            expected: want,
            right: want.min(got),
            wrong: got.saturating_sub(want),
        };
    }
    score
}

/// Hits of one layout mark against a reference: how many the output has right, how many it
/// placed, and how many the reference has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub right: usize,
    pub found: usize,
    pub expected: usize,
}

impl Counts {
    /// F1 of precision `right / found` and recall `right / expected`. Nothing expected and
    /// nothing found is a perfect 1.
    pub fn f1(&self) -> f64 {
        if self.found + self.expected == 0 {
            return 1.0;
        }
        2.0 * self.right as f64 / (self.found + self.expected) as f64
    }
}

impl AddAssign for Counts {
    fn add_assign(&mut self, other: Self) {
        self.right += other.right;
        self.found += other.found;
        self.expected += other.expected;
    }
}

/// Layout of one output against a reference text (issue 1179): paragraph breaks, and the
/// commas, full stops, question marks and capitals of the words both texts share. Words are
/// never scored: the reference keeps the raw words on purpose, so a word only one text has is
/// skipped, and its marks with it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Layout {
    /// A break of the output is right when a reference break is within one sentence of it.
    pub breaks: Counts,
    /// `,`, `;` or `:` after a word.
    pub commas: Counts,
    /// `.`, `!` or `…` after a word.
    pub stops: Counts,
    /// `?` after a word.
    pub questions: Counts,
    /// A word that starts with a capital letter.
    pub capitals: Counts,
}

impl AddAssign for Layout {
    fn add_assign(&mut self, other: Self) {
        self.breaks += other.breaks;
        self.commas += other.commas;
        self.stops += other.stops;
        self.questions += other.questions;
        self.capitals += other.capitals;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    None,
    Comma,
    Stop,
    Question,
}

/// One word with the layout around it.
#[derive(Debug)]
struct Token {
    word: String,
    capital: bool,
    mark: Mark,
    /// The first word of a paragraph other than the first.
    starts_paragraph: bool,
}

/// A line that is a list item: its break is the list's, not a paragraph's.
fn list_item(line: &str) -> bool {
    let line = line.trim_start();
    if ["- ", "* ", "• "].iter().any(|m| line.starts_with(m)) {
        return true;
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && matches!(line[digits..].chars().next(), Some('.' | ')'))
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let mut new_paragraph = false;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let item = list_item(line);
        // Any line that is not a list item starts a paragraph, after a blank line or not.
        new_paragraph |= !out.is_empty() && !item;
        for (n, chunk) in line.split_whitespace().enumerate() {
            let core = chunk.trim_matches(|c: char| !c.is_alphanumeric());
            if core.is_empty() || (n == 0 && item && chunk.ends_with(['.', ')'])) {
                // A list marker ("-", "1.") or a lone dash.
                continue;
            }
            let start = chunk.len()
                - chunk
                    .trim_start_matches(|c: char| !c.is_alphanumeric())
                    .len();
            let tail = &chunk[start + core.len()..];
            let mark = if tail.contains('?') {
                Mark::Question
            } else if tail.contains(['.', '!', '…']) {
                Mark::Stop
            } else if tail.contains([',', ';', ':']) {
                Mark::Comma
            } else {
                Mark::None
            };
            out.push(Token {
                word: core.to_lowercase(),
                capital: core.chars().next().is_some_and(char::is_uppercase),
                mark,
                starts_paragraph: std::mem::take(&mut new_paragraph),
            });
        }
    }
    out
}

/// The pairs of positions of a longest common subsequence of two word lists.
fn align(a: &[Token], b: &[Token]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len(), b.len());
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if a[i].word == b[j].word {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut pairs) = (0, 0, Vec::new());
    while i < n && j < m {
        if a[i].word == b[j].word {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

/// Scores the layout of `output` against `reference` (see [`Layout`]).
pub fn layout(output: &str, reference: &str) -> Layout {
    let (out, re) = (tokens(output), tokens(reference));
    let pairs = align(&out, &re);
    let mut score = Layout::default();
    for &(i, j) in &pairs {
        let (o, r) = (&out[i], &re[j]);
        for (counts, mark) in [
            (&mut score.commas, Mark::Comma),
            (&mut score.stops, Mark::Stop),
            (&mut score.questions, Mark::Question),
        ] {
            *counts += Counts {
                right: usize::from(o.mark == mark && r.mark == mark),
                found: usize::from(o.mark == mark),
                expected: usize::from(r.mark == mark),
            };
        }
        score.capitals += Counts {
            right: usize::from(o.capital && r.capital),
            found: usize::from(o.capital),
            expected: usize::from(r.capital),
        };
    }
    // A position in the reference, in half sentences: 2k at the start of its sentence k, 2k + 1
    // inside it. Two breaks match when they are at most one sentence apart.
    let mut sentence = Vec::with_capacity(re.len() + 1);
    let mut k = 0;
    for (j, token) in re.iter().enumerate() {
        let start = j == 0 || matches!(re[j - 1].mark, Mark::Stop | Mark::Question);
        sentence.push(2 * k + usize::from(!start));
        if matches!(token.mark, Mark::Stop | Mark::Question) {
            k += 1;
        }
    }
    sentence.push(2 * k);
    let expected: Vec<usize> = (0..re.len())
        .filter(|&j| re[j].starts_paragraph)
        .map(|j| sentence[j])
        .collect();
    // An output break before a word the reference lacks counts at the next shared word.
    let found: Vec<usize> = (0..out.len())
        .filter(|&i| out[i].starts_paragraph)
        .map(|i| {
            let j = pairs
                .iter()
                .find(|&&(oi, _)| oi >= i)
                .map_or(re.len(), |&(_, rj)| rj);
            sentence[j]
        })
        .collect();
    let mut candidates: Vec<(usize, usize, usize)> = Vec::new();
    for (a, &f) in found.iter().enumerate() {
        for (b, &e) in expected.iter().enumerate() {
            let distance = f.abs_diff(e);
            if distance <= 2 {
                candidates.push((distance, a, b));
            }
        }
    }
    candidates.sort_unstable();
    let (mut used_found, mut used_expected) =
        (vec![false; found.len()], vec![false; expected.len()]);
    let mut right = 0;
    for (_, a, b) in candidates {
        if !used_found[a] && !used_expected[b] {
            used_found[a] = true;
            used_expected[b] = true;
            right += 1;
        }
    }
    score.breaks = Counts {
        right,
        found: found.len(),
        expected: expected.len(),
    };
    score
}
