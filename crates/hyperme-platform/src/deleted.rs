//! What the user deleted by hand, or put back, since HyperMe last looked at the folder (spec 12,
//! `by-hand.md`): one look, made before anything else reads or writes the knowledge. It has one text in
//! memory at a time, and the words of those facts only (#1689).

use std::collections::{BTreeMap, HashMap, HashSet};

use hyperme_core::knowledge::change::Change;
use hyperme_core::knowledge::copies::Names;
use hyperme_core::knowledge::deleted::{
    Is, Key, Places, back, deleted, own_lines, private_on, showed,
};
use hyperme_core::knowledge::fact::{Page, fingerprint};
use hyperme_core::knowledge::page::{self, Placed};

use crate::knowledge_store::{Disk, KnowledgeStore, StoreError, is_the_pages_own};

/// A fact that is not where the log says, or that is back.
struct Found {
    /// The id of its page, and its last line there.
    page: String,
    line: Placed,
    /// For one that is back, the change that saw it deleted and the pages that showed it then.
    seen: Option<(String, Vec<(String, bool)>)>,
    /// The pages with its id anywhere.
    on: Vec<String>,
}

/// Finishes what a stop cut short, and then follows the user's hand: a fact whose line is gone goes
/// from the other pages and is not learned again, and one that is back is whole again. A private mark of
/// theirs is said in the log. Nothing is written when nothing changed, nor on a Mac that only reads, and
/// while a page cannot be read no more than the marks (R-143).
pub fn look<D: Disk>(store: &mut KnowledgeStore<D>, at: &str) -> Result<(), StoreError> {
    store.recover()?;
    if !store.writable()? {
        return Ok(());
    }
    let mut places = Places::default();
    let (mut names, mut here, mut pages) = (Names::default(), HashSet::new(), HashMap::new());
    let mut unread = false;
    for path in store.pages()? {
        // A line may have been moved there, so none is gone; a mark that was read is there.
        let Ok(text) = store.read(&path) else {
            unread = true;
            continue;
        };
        names.add(&path, Some(&text));
        if let Ok(header) = page::header(&text) {
            here.extend(page::facts(&text).iter().map(|(fact, _)| places.key(fact)));
            places.are_private(private_on(&text));
            pages.entry(header.id).or_insert(path);
        }
    }
    store.each_made(|line, change, left| {
        places.add(line, &change, left, |fact| here.contains(&fact));
    })?;
    let marked = places.marked();
    if !marked.is_empty() {
        // Which facts, and no word of them.
        let id = format!("{at} marked {}", marked.join(" "));
        let change = Change {
            id: fingerprint(&id)[..10].to_owned(),
            at: at.to_owned(),
            marked,
            ..Change::default()
        };
        make(store, &change)?;
    }
    if unread {
        return Ok(());
    }
    let mut found = not_as_said(store, &places, &here, &pages)?;
    if found.is_empty() {
        return Ok(());
    }

    // Once more through the pages: one in a block of code, or under another heading, is not gone.
    for path in store.pages()? {
        let Ok(text) = store.read(&path) else {
            return Ok(());
        };
        found.retain(|fact, one| {
            if !text.contains(&format!("^{fact}")) {
                return true;
            }
            one.on.push(path.clone());
            one.seen.is_some() || !page::still_has(&text, fact)
        });
    }
    for (fact, one) in found {
        if let Some(mut change) = change(store, &fact, &one, &pages, &names) {
            change.id = fingerprint(&format!("{at} by hand {fact}"))[..10].to_owned();
            at.clone_into(&mut change.at);
            make(store, &change)?;
        }
    }
    Ok(())
}

/// The facts that are not at home and should be, on a page that is in the folder, and those that were
/// seen as deleted and are at home. In the same order each time.
fn not_as_said<D: Disk>(
    store: &KnowledgeStore<D>,
    places: &Places,
    here: &HashSet<Key>,
    pages: &HashMap<String, String>,
) -> Result<BTreeMap<String, Found>, StoreError> {
    let asks = |key: Key| {
        let last = places.of(key)?;
        let page = places.page(last);
        let asks = match last.now {
            Is::There => !here.contains(&key) && pages.contains_key(&page.id),
            Is::Deleted => here.contains(&key),
            Is::Unsure => false,
        };
        asks.then_some((last, page))
    };
    let mut lines: Vec<u64> = places
        .each()
        .filter_map(|(key, _)| Some(asks(key)?.0.line))
        .collect();
    lines.sort_unstable();
    lines.dedup();
    let (mut found, mut at) = (BTreeMap::new(), lines.iter());
    store.changes_at(&lines, |change| {
        let at = at.next();
        for (fact, page, line) in own_lines(&change) {
            if let Some((last, own)) = asks(places.key(&fact))
                && Some(&last.line) == at
                && own.id == page
            {
                let seen =
                    (last.now == Is::Deleted).then(|| (change.id.clone(), showed(&change, &fact)));
                let (on, line) = (Vec::new(), last.with_mark(line));
                found.insert(
                    fact,
                    Found {
                        page,
                        line,
                        seen,
                        on,
                    },
                );
            }
        }
    })?;
    Ok(found)
}

/// What is to be done about one, with the texts of its own page and of those that have its id. `None`
/// when one of them cannot be read any more: the next look sees it.
fn change<D: Disk>(
    store: &KnowledgeStore<D>,
    fact: &str,
    one: &Found,
    pages: &HashMap<String, String>,
    names: &Names,
) -> Option<Change> {
    let own = pages.get(&one.page).filter(|own| !one.on.contains(own));
    let mut texts = Vec::new();
    for path in one.on.iter().chain(own) {
        let text = store.read(path).ok()?;
        // Nothing is written on one with a broken header.
        if let Ok(header) = page::header(&text) {
            texts.push((header.id, path, text));
        }
    }
    let texts: Vec<_> = texts
        .iter()
        .map(|(id, path, text)| Page { id, path, text })
        .collect();
    match &one.seen {
        Some((seen, showed)) => back(fact, (seen, showed), &texts, names),
        None => {
            let own = texts.iter().find(|page| page.id == one.page)?;
            deleted(fact, &one.line, own, &texts, names)
        }
    }
}

/// Makes one. A page that changed since it was read, or that cannot take it, waits for the next look.
fn make<D: Disk>(store: &mut KnowledgeStore<D>, change: &Change) -> Result<(), StoreError> {
    match store.commit(change) {
        Err(StoreError::Disk(error)) if is_the_pages_own(&error) => Ok(()),
        Ok(_)
        | Err(
            StoreError::ChangedMeanwhile(_)
            | StoreError::Missing(_)
            | StoreError::BrokenHeader(_)
            | StoreError::Hidden(_)
            | StoreError::NotAPage(_),
        ) => Ok(()),
        Err(error) => Err(error),
    }
}
