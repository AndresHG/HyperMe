//! How the page was read until #1689, every text at once, as it was: what the tests compare with. It goes
//! when Forget's card has left this way of reading too.

use std::collections::{HashMap, HashSet};

use hyperme_core::knowledge::change::{How, Open};
use hyperme_core::knowledge::copies::shown;
use hyperme_core::knowledge::fact::{self, Fact};
use hyperme_core::knowledge::page::{self, Section};

use super::*;
use crate::learned::Link;

/// What came in, the newest first.
fn list<D: Disk>(store: &KnowledgeStore<D>) -> Result<Vec<Row>, Why> {
    // Each fact as it came, and what was settled of its names since, the last word last.
    let mut born: Vec<(String, String, Detail)> = Vec::new();
    let mut later: HashMap<String, Vec<Detail>> = HashMap::new();
    // Which fact each one ended, when it came or when the user said so.
    let mut ended: HashMap<String, String> = HashMap::new();
    store.each_change(|change| {
        for detail in &change.details {
            let old = if detail.said.is_empty() {
                detail.against.clone()
            } else {
                fact::ended_by(&change, &detail.fact).map(str::to_owned)
            };
            ended.extend(old.map(|old| (detail.fact.clone(), old)));
        }
        for detail in change.details {
            // Only a fact that comes in has the words it came with.
            if detail.said.is_empty() {
                later.entry(detail.fact.clone()).or_default().push(detail);
            } else {
                born.push((change.id.clone(), change.at.clone(), detail));
            }
        }
    })?;
    with(store, |folder| {
        let name = |id: &str| {
            let known = folder.known.iter().find(|k| k.id == id);
            known.map_or_else(String::new, |k| k.name.clone())
        };
        let mut here: HashMap<String, (&str, Section, Fact)> = HashMap::new();
        for page in folder.pages {
            for (id, placed) in page::facts(page.text) {
                if let Some(fact) = Fact::read(&placed.line) {
                    here.insert(id, (page.id, placed.section, fact));
                }
            }
        }
        let row = |(change, at, detail): (String, String, Detail)| {
            let (page, section, fact) = here.get(&detail.fact)?;
            let since = later.get(&detail.fact).map_or(&[][..], Vec::as_slice);
            let settled = || since.iter().rev().chain([&detail]).flat_map(|d| &d.links);
            let links = folder.files.leads(&fact.words).into_iter();
            let links = links.map(|(said, page)| {
                let why = settled().find(|s| s.said == said && s.page == page);
                let why = why.filter(|s| s.how == How::Plain).map(|s| s.why.clone());
                Link {
                    page: (name(&page), page),
                    said,
                    why,
                }
            });
            let links: Vec<_> = links.collect();
            let words = shown(&fact.words);
            let is_open = |open: &&Open| {
                words.contains(&open.said) && !links.iter().any(|l| l.said == open.said)
            };
            let open = detail.open.iter().filter(is_open).cloned().collect();
            let against = detail.against.as_ref().and_then(|id| {
                let (_, section, other) = here.get(id)?;
                (*section == Section::Now).then(|| (id.clone(), shown(&other.words)))
            });
            let replaced = ended.get(&detail.fact).and_then(|id| {
                let (_, section, old) = here.get(id)?;
                (*section == Section::History).then(|| shown(&old.words))
            });
            let wrong = fact
                .dates
                .as_deref()
                .unwrap_or_default()
                .starts_with("wrong, ");
            let state = match section {
                Section::Now => State::Current,
                _ if wrong => State::Wrong,
                _ => State::Past,
            };
            let bare = words.strip_prefix("~~").and_then(|w| w.strip_suffix("~~"));
            Some(Row {
                words: bare.filter(|_| wrong).unwrap_or(&words).to_owned(),
                page: (name(page), (*page).to_owned()),
                state,
                told: fact.told,
                private: fact.private,
                said: detail.said.clone(),
                source: detail.source.clone(),
                links,
                open,
                against: against.filter(|_| state == State::Current),
                replaced,
                deleted: None,
                fact: detail.fact.clone(),
                change,
                at,
            })
        };
        // One whose page was locked came in twice: the last time is the one on its page.
        let mut seen = HashSet::new();
        let last = born.into_iter().rev();
        let last = last.filter(|(_, _, detail)| seen.insert(detail.fact.clone()));
        last.filter_map(row).collect()
    })
}

pub(super) fn read<D: Disk>(
    chats: &HashSet<String>,
    store: &IntakeStore,
    folder: &mut KnowledgeStore<D>,
) -> Result<Page, Why> {
    let not_gone = folder.not_gone_before()?;
    let folder = &*folder;
    let now = Folder::read(folder)?;
    let mut waiting = store.waiting()?;
    // Stable: the oldest first among those that matter as much.
    waiting.sort_by_key(|(_, fact)| std::cmp::Reverse(fact.matters));
    let kept = store.kept()?;
    let unread = store.unreadable()? + now.unread().len();
    let rows = list(folder)?;
    let settled = folder.both_before()?;
    let missing = missing(folder, &now)?;
    let not_gone = not_gone.into_iter().map(|one| Still {
        again: rows.iter().any(|row| row.fact == one.fact),
        fact: one.fact,
        page: one.path.map(|path| file(&path)),
    });
    let not_gone = not_gone.collect();
    Ok(now.with(&HashSet::new(), &[], |base| {
        let known = base.known.iter().filter(|k| k.kind != Kind::Meeting);
        let mut pages: Vec<_> = known
            .map(|k| Named {
                id: k.id.clone(),
                name: k.name.clone(),
                kind: k.kind,
            })
            .collect();
        pages.sort_by_key(|page| page.name.to_lowercase());
        let not_yet = |(id, fact): &(String, Checked)| Waiting {
            asks: Asks::NotYet,
            ..waits(id, fact, base)
        };
        Page {
            closed: None,
            waiting: waiting
                .iter()
                .map(|(id, fact)| waits(id, fact, base))
                .collect(),
            kept: kept.iter().map(not_yet).collect(),
            disagree: disagree(&rows, &settled, base),
            learned: rows.into_iter().map(|row| in_list(row, chats)).collect(),
            more: false,
            pages,
            unread,
            no_text: Vec::new(),
            gone: 0,
            missing,
            not_gone,
        }
    }))
}

/// Pages the log knows and the folder does not have. One that a merge or an undo took away is not
/// missed, and one that cannot be read is counted as such.
fn missing<D: Disk>(folder: &KnowledgeStore<D>, now: &Folder) -> Result<Vec<String>, Why> {
    let (mut seen, mut gone) = (HashMap::new(), HashSet::new());
    let id = |text: &str| page::header(text).ok().map(|header| header.id);
    folder.each_change(|change| {
        for new in &change.new_pages {
            if let Some(id) = id(&new.text) {
                gone.remove(&id);
                seen.insert(id, new.path.clone());
            }
        }
        for edit in &change.edits {
            seen.insert(edit.page.clone(), edit.path.clone());
        }
        gone.extend(change.gone_pages.iter().filter_map(|gone| id(&gone.text)));
    })?;
    let ids = |base: &Base<'_>| base.pages.iter().map(|page| page.id.to_owned()).collect();
    let here: HashSet<String> = now.with(&HashSet::new(), &[], ids);
    let missing = seen.into_iter().filter(|(id, path)| {
        !here.contains(id) && !gone.contains(id) && !now.unread().contains(path)
    });
    let mut names: Vec<_> = missing.map(|(_, path)| file(&path)).collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// Those that do not agree and are both current, unless the user keeps both.
fn disagree(rows: &[Row], settled: &HashSet<[String; 2]>, base: &Base<'_>) -> Vec<[Side; 2]> {
    let side = |id: &str| {
        let row = rows.iter().find(|row| row.fact == id);
        base.pages.iter().find_map(|page| {
            let fact = page.current().into_iter().find(|f| f.id == id)?;
            let name = base.known.iter().find(|k| k.id == page.id);
            Some(Side {
                seen: Seen {
                    fact: id.to_owned(),
                    words: shown(&fact.words),
                    page: Some(page.id.to_owned()),
                    ends: None,
                    against: None,
                },
                page: name.map(|k| k.name.clone()).unwrap_or_default(),
                dates: fact.dates,
                told: fact.told,
                said: row.map(|row| row.said.clone()).unwrap_or_default(),
                source: row.and_then(|row| row.source.clone()),
            })
        })
    };
    let two = |row: &Row| {
        let (other, _) = row.against.as_ref()?;
        let two = pair(&row.fact, other);
        (!settled.contains(&two)).then_some(())?;
        Some([side(&row.fact)?, side(other)?])
    };
    rows.iter().filter_map(two).collect()
}
