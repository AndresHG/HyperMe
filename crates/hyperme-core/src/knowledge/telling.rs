//! What the card of "Hyper, remember …" asks and saves (spec 12, R-13, R-21, R-22, R-24 and R-25).
//! Each step takes the folder as it is now and gives back a change; nothing is saved while it is not
//! known whose the fact is.

use super::change::{Change, Detail, How, PageEdit};
use super::copies::{Names, key, spread};
use super::fact::{Fact, Page, may_replace, tell};
use super::link::{Linked, Means, Mentions, Name, is_user, plain};
use super::merge::{NoPage, new_page};
use super::page::Kind;
use super::private;
use super::remember::Told;
use super::who::{Known, Who};

/// The most pages a card offers, keyed 1, 2, 3.
const OFFERED: usize = 3;

/// The folder as it was just read.
#[derive(Debug, Clone, Copy)]
pub struct Folder<'a> {
    pub pages: &'a [Page<'a>],
    pub known: &'a [Known],
    pub files: &'a Names,
}

/// Whose page a told fact goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whose {
    Page(String),
    Ask(Choices),
}

/// What the card offers. The user's own page is always one more choice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choices {
    /// The name as it was said, when there was one.
    pub said: Option<String>,
    /// Pages it may be, by id.
    pub pages: Vec<String>,
    /// The name a new page would have.
    pub new: Option<String>,
    /// It was about a project, which owes nothing: these are who may owe it.
    pub owes: bool,
}

/// The page the fact goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum To {
    /// The one it is about.
    Page(String),
    /// A new page for the one it is about, with the id it will have: the user's yes (R-22).
    New { id: String, kind: Kind },
    /// Somebody else's page or the user's own: the name it was told with goes in front.
    Another(String),
}

/// The ids and the moment of a change, from the caller: there is no clock or chance here.
#[derive(Debug, Clone, Copy)]
pub struct Stamp<'a> {
    pub change: &'a str,
    /// RFC 3339.
    pub at: &'a str,
    /// The user's day: 2026-12-24.
    pub today: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotSaved {
    /// The page is not in the folder, or cannot be read.
    NoPage,
    /// A project or a meeting cannot owe a commitment.
    OwesNothing,
    /// The new page cannot be made.
    New(NoPage),
}

/// What the card shows after saving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub change: Change,
    pub fact: Fact,
    /// The page it is on, by id.
    pub page: String,
    /// Facts it may replace: one key ends one (R-13).
    pub may_replace: Vec<Fact>,
}

impl Folder<'_> {
    fn page(&self, id: &str) -> Option<Page<'_>> {
        self.pages.iter().find(|p| p.id == id).copied()
    }

    fn kind(&self, id: &str) -> Option<Kind> {
        self.known.iter().find(|k| k.id == id).map(|k| k.kind)
    }

    /// Whose the fact is, or what to ask. `heard` is what the user said.
    pub fn whose(&self, told: &Told, heard: &str) -> Whose {
        let may_own = |id: &String| self.kind(id).is_some_and(|kind| told.fact.may_be_of(kind));
        let Some(name) = &told.about else {
            return Whose::Ask(Choices::default());
        };
        if is_user(&name.said) {
            let me = self.known.iter().find(|k| k.kind == Kind::Me);
            return me.map_or(Whose::Ask(Choices::default()), |me| {
                Whose::Page(me.id.clone())
            });
        }
        let fits = name.find(heard, self.known);
        let said = Some(name.said.clone());
        let means = plain(&fits);
        if let Means::Page(page) = means {
            if may_own(&page) {
                return Whose::Page(page);
            }
            let named = told.names.iter().map(|n| plain(&n.find(heard, self.known)));
            let mut pages: Vec<String> = Vec::new();
            for means in named {
                if let Means::Page(page) = means
                    && may_own(&page)
                    && !pages.contains(&page)
                {
                    pages.push(page);
                }
            }
            pages.truncate(OFFERED);
            return Whose::Ask(Choices {
                said,
                pages,
                new: None,
                owes: true,
            });
        }
        let mut pages = match fits.pages {
            Who::One(page) => vec![page],
            Who::Ask(pages) | Who::Suggest(pages) => pages,
            Who::Nobody => Vec::new(),
        };
        pages.retain(may_own);
        pages.truncate(OFFERED);
        Whose::Ask(Choices {
            said,
            pages,
            new: Some(fits.whole),
            owes: false,
        })
    }

    /// Whom a fact in the user's own words is about: the one known name in them, or the one name.
    /// With none or two the card asks (R-136).
    pub fn named(&self, told: &Told, heard: &str) -> Result<Name, Choices> {
        let mut known: Vec<(&Name, String)> = Vec::new();
        for name in &told.names {
            if let Means::Page(page) = plain(&name.find(heard, self.known))
                && !known.iter().any(|(_, other)| *other == page)
            {
                known.push((name, page));
            }
        }
        match (known.as_slice(), told.names.as_slice()) {
            ([(name, _)], _) => Ok((*name).clone()),
            ([], [name]) => Ok(name.clone()),
            _ => Err(Choices {
                pages: known
                    .into_iter()
                    .map(|(_, page)| page)
                    .take(OFFERED)
                    .collect(),
                ..Choices::default()
            }),
        }
    }

    /// The change that saves a told fact, with its links and its lines on other pages. `id` is the
    /// fact's.
    pub fn save(
        &self,
        told: &Told,
        heard: &str,
        to: &To,
        id: &str,
        stamp: Stamp<'_>,
    ) -> Result<Saved, NotSaved> {
        let told = match to {
            To::Another(_) => told.clone().on_another_page(),
            _ => told.clone(),
        };
        let mut change = Change {
            id: stamp.change.to_owned(),
            at: stamp.at.to_owned(),
            ..Change::default()
        };
        let made;
        let (page, kind) = match to {
            To::Page(id) | To::Another(id) => (self.page(id), self.kind(id)),
            To::New { id, kind } => {
                let name = told.about.as_ref().ok_or(NotSaved::New(NoPage::Name))?;
                let name = name.find(heard, self.known).whole;
                made = new_page(id, *kind, &name, None, self.files).map_err(NotSaved::New)?;
                change.new_pages.push(made.clone());
                let page = Page {
                    id,
                    path: &made.path,
                    text: &made.text,
                };
                (Some(page), Some(*kind))
            }
        };
        let (page, kind) = page.zip(kind).ok_or(NotSaved::NoPage)?;
        if !told.fact.may_be_of(kind) {
            return Err(NotSaved::OwesNothing);
        }
        let linked = self
            .mentions(&told.names, heard, page.id)
            .link(&told.fact.words);
        let mut fact = told.fact.clone();
        fact.id = id.to_owned();
        fact.words.clone_from(&linked.words);
        // The sentence may leave out what makes it private; the log keeps all that was said.
        fact.private |= private::is_sensitive(heard) || private::is_marked(heard);
        let (fact, edits) = tell(&fact, None, page, stamp.today);
        change.edits = edits;
        change.details.push(told.detail(id, heard, linked));
        spread(&mut change, self.pages, self.files);
        Ok(Saved {
            may_replace: may_replace(&fact, page),
            page: page.id.to_owned(),
            fact,
            change,
        })
    }

    fn mentions<'a>(&'a self, names: &'a [Name], source: &'a str, own: &'a str) -> Mentions<'a> {
        Mentions {
            names,
            source,
            known: self.known,
            files: self.files,
            own,
        }
    }

    /// The user said that a new fact replaces this one of the same page (R-13).
    pub fn ends(&self, old: &Fact, page: &str, stamp: Stamp<'_>) -> Option<Change> {
        let page = self.page(page)?;
        let edits = vec![page.ends(old, stamp.today)];
        Some(self.changed(edits, Vec::new(), stamp))
    }

    /// The user's answer to whose a name in a fact is, or "not this one" of a link: `was` is the page
    /// it led to, and `to` the right one, if any. Only that link changes (R-21). `None` when the fact
    /// or the name is not there any more, or nothing would change.
    pub fn relink(
        &self,
        (fact, page): (&str, &str),
        said: &str,
        was: Option<&str>,
        to: Option<&str>,
        stamp: Stamp<'_>,
    ) -> Option<Change> {
        let page = self.page(page)?;
        let old = page.current().into_iter().find(|f| f.id == fact)?;
        let words = was.map_or(old.words.clone(), |was| {
            self.files.without(&old.words, &[was])
        });
        let names = [Name {
            said: said.to_owned(),
            whole: Some(said.to_owned()),
            other: Some(String::new()),
            ..Name::default()
        }];
        let linked = match to {
            None => Linked {
                words,
                ..Linked::default()
            },
            Some(to) => {
                let mentions = self.mentions(&names, said, page.id);
                let mut found = mentions.find(&words);
                found.retain(|f| key(&f.said) == key(said));
                mentions.write(&words, &found, &[(Means::Page(to.to_owned()), How::User)])
            }
        };
        let is_there = to.is_none_or(|to| linked.links.iter().any(|l| l.page == to));
        if linked.words == old.words || !is_there {
            return None;
        }
        let new = Fact {
            words: linked.words,
            ..old.clone()
        };
        let detail = Detail {
            fact: old.id.clone(),
            links: linked.links,
            ..Detail::default()
        };
        let edits = vec![page.becomes(&old, &new)];
        Some(self.changed(edits, vec![detail], stamp))
    }

    /// The user takes the private mark off a fact, which only they can (R-26). `None` when it is not
    /// there any more, or has no mark.
    pub fn not_private(&self, (fact, page): (&str, &str), stamp: Stamp<'_>) -> Option<Change> {
        let page = self.page(page)?;
        let old = page.current().into_iter().find(|f| f.id == fact)?;
        let new = Fact {
            private: false,
            // The user may have written it in the words.
            words: private::unmarked(&old.words),
            ..old.clone()
        };
        let edits = vec![page.becomes(&old, &new)];
        old.private.then(|| self.changed(edits, Vec::new(), stamp))
    }

    fn changed(&self, edits: Vec<PageEdit>, details: Vec<Detail>, stamp: Stamp<'_>) -> Change {
        let mut change = Change {
            id: stamp.change.to_owned(),
            at: stamp.at.to_owned(),
            edits,
            details,
            ..Change::default()
        };
        spread(&mut change, self.pages, self.files);
        change
    }
}
