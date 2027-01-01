//! [`KnowledgeStore::not_gone`] as it was until #1689, with every page at once: what the tests compare with.

use super::*;

impl<D: Disk> KnowledgeStore<D> {
    /// Writes the log anew without what was forgotten, whole and swapped at once.
    pub(crate) fn cut_log_before(&mut self, forgot: &Forgot) -> Result<(), StoreError> {
        let path = self.own_file(LOG)?.ok_or(StoreError::BrokenLog)?;
        let was = std::fs::read(&path).map_err(StoreError::Disk)?;
        let mut new = Vec::with_capacity(was.len());
        for line in was.split_inclusive(|b| *b == b'\n') {
            let entry = serde_json::from_slice::<Value>(line).ok();
            let change = entry.and_then(|mut e| e.get_mut("change").map(Value::take));
            let change = change.map(serde_json::from_value::<Change>);
            let change = change.transpose().map_err(|_| StoreError::BrokenLog)?;
            match change.and_then(|change| forgot.cut(&change)) {
                Some(cut) => new.extend(format!("{}\n", json!({ "change": cut })).into_bytes()),
                None => new.extend(line),
            }
        }
        if new == was {
            return Ok(());
        }
        let same = || std::fs::read(&path).is_ok_and(|now| now == was);
        match self.disk.replace(&path, &new, &same) {
            Ok(true) => Ok(()),
            Ok(false) => Err(StoreError::ChangedMeanwhile(LOG.to_owned())),
            Err(e) => Err(StoreError::Disk(e)),
        }
    }

    /// What was forgotten and may still be read here (R-128). When no page has a fact any more and
    /// all can be read, as after the user took its last line away by hand, the log is cut now.
    pub(crate) fn not_gone_before(&mut self) -> Result<Vec<NotGone>, StoreError> {
        // Each Forget, with the pages it left, and every fact the log still has words of.
        let (mut forgets, mut worded) =
            (Vec::<(String, Forgot, Vec<String>)>::new(), HashSet::new());
        self.each_logged(|_, mut entry| {
            if let Some(id) = entry["done"].as_str()
                && let Some((_, _, left)) = forgets.iter_mut().find(|(change, _, _)| change == id)
            {
                *left = serde_json::from_value(entry["left"].take()).unwrap_or_default();
            }
            if entry.get("change").is_none() {
                return Ok(());
            }
            let change: Change = serde_json::from_value(entry["change"].take())?;
            for edit in change.edits {
                if edit.edit.from.is_some() || edit.edit.to.is_some() {
                    worded.insert(edit.edit.fact);
                }
            }
            worded.extend(change.details.into_iter().map(|detail| detail.fact));
            forgets.extend(change.forgot.map(|forgot| (change.id, forgot, Vec::new())));
            Ok(())
        })?;
        if forgets.is_empty() {
            return Ok(Vec::new());
        }
        let (mut texts, mut unread) = (Vec::new(), Vec::new());
        for path in self.pages()? {
            match self.read(&path) {
                Ok(text) => texts.push((path, text)),
                Err(_) => unread.push(path),
            }
        }
        let mut all = Vec::new();
        for (_, forgot, left) in &forgets {
            let ids = || forgot.before.iter().chain([&forgot.fact]);
            let mut there = Vec::new();
            for (path, text) in &texts {
                let has = |id: &&String| text.contains(id.as_str()) && page::names_fact(text, id);
                if ids().any(|id| has(&id)) {
                    let known = page::known(text).into_iter();
                    let lines = known.filter(|(id, _)| forgot.has(id));
                    let words = lines.map(|(_, placed)| {
                        Fact::read(&placed.line).map_or(placed.line, |fact| fact.words)
                    });
                    let read = |words: String| shown(&words).trim_matches('~').to_owned();
                    there.push(NotGone {
                        fact: forgot.fact.clone(),
                        path: Some(path.clone()),
                        words: words.map(read).collect(),
                    });
                }
            }
            for path in left.iter().filter(|path| unread.contains(path)) {
                there.push(NotGone {
                    fact: forgot.fact.clone(),
                    path: Some(path.clone()),
                    words: Vec::new(),
                });
            }
            if there.is_empty() && ids().any(|id| worded.contains(id)) {
                let cut = unread.is_empty() && self.writable()? && self.cut_log(forgot).is_ok();
                if !cut {
                    there.push(NotGone {
                        fact: forgot.fact.clone(),
                        path: None,
                        words: Vec::new(),
                    });
                }
            }
            all.extend(there);
        }
        // One may have been forgotten twice.
        let mut seen = HashSet::new();
        all.retain(|one| seen.insert((one.fact.clone(), one.path.clone())));
        Ok(all)
    }

    /// The pairs that do not agree and that the user keeps, each in the order of their ids (R-108).
    pub(crate) fn both_before(&self) -> Result<HashSet<[String; 2]>, StoreError> {
        let mut all = Vec::new();
        self.each_change(|change| {
            if change.undoes.is_some() || change.both.is_some() {
                all.push((change.id, change.undoes, change.both));
            }
        })?;
        let (mut both, mut undone) = (HashSet::new(), HashSet::new());
        for (id, undoes, pair) in all.into_iter().rev() {
            if !undone.contains(&id) {
                undone.extend(undoes);
                both.extend(pair);
            }
        }
        Ok(both)
    }
}
