//! Which keys a table of `config.toml` knows, and whether an unknown key is a probable typo of
//! one (#327, review of PR 333). A key a newer build wrote loads with a warning; a misspelt one
//! would quietly fall back to its default (Keep chats on, the cloud endpoint instead of this
//! Mac's, no fallback), so a key within edit distance 2 of a known key in the same table still
//! refuses the file, naming the key it resembles.
//!
//! The known keys come from the files that document them: the default config and the provider
//! catalogue, every `key =` line, commented out or not, so there is no second list to keep. Keys
//! the file itself sets and this build takes count too.

use std::collections::{BTreeMap, BTreeSet};

/// Known keys by table. Tables are dotted, with array indices dropped and provider names
/// folded: `commands.keywords`, `providers.*`. The top level is `""`, holding section names.
pub type Known = BTreeMap<String, BTreeSet<String>>;

/// The table and key of a dotted path, folded as [`Known`] folds tables.
pub fn table_and_key(path: &str) -> (String, String) {
    let mut parts: Vec<&str> = path
        .split('.')
        .filter(|p| !p.chars().all(|c| c.is_ascii_digit()))
        .collect();
    let key = parts.pop().unwrap_or_default().to_owned();
    (fold(&parts), key)
}

fn fold(parts: &[&str]) -> String {
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 1 && parts[0] == "providers" {
                "*"
            } else {
                p
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// Adds the keys a TOML text documents: each `[section]` or `[[section]]` under its parent, and
/// each `key = …` line, commented out or not, under its table.
pub fn add_documented(known: &mut Known, text: &str) {
    let mut table = String::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            let name = header
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or("");
            let parts: Vec<&str> = name.split('.').map(str::trim).collect();
            for depth in 0..parts.len() {
                let (parent, key) = (fold(&parts[..depth]), parts[depth].to_owned());
                known.entry(parent).or_default().insert(key);
            }
            table = fold(&parts);
            continue;
        }
        let line = line.trim_start_matches('#').trim_start();
        let Some((key, _)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let shaped = key.starts_with(|c: char| c.is_ascii_lowercase())
            && key
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if shaped {
            known
                .entry(table.clone())
                .or_default()
                .insert(key.to_owned());
        }
    }
}

/// Adds every key a parsed file holds, except those at `ignored` paths.
pub fn add_present(known: &mut Known, table: &toml::Table, ignored: &[String]) {
    fn walk(known: &mut Known, value: &toml::Value, path: &str, ignored: &[String]) {
        match value {
            toml::Value::Table(t) => {
                for (key, value) in t {
                    let here = if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{path}.{key}")
                    };
                    if ignored.contains(&here) {
                        continue;
                    }
                    let (table, key) = table_and_key(&here);
                    known.entry(table).or_default().insert(key);
                    walk(known, value, &here, ignored);
                }
            }
            toml::Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    walk(known, item, &format!("{path}.{i}"), ignored);
                }
            }
            _ => {}
        }
    }
    walk(known, &toml::Value::Table(table.clone()), "", ignored);
}

/// The known key in the same table that the unknown key at `path` is within edit distance 2 of,
/// the closest first: a probable typo.
pub fn near_miss(path: &str, known: &Known) -> Option<String> {
    let (table, key) = table_and_key(path);
    known
        .get(&table)?
        .iter()
        .filter(|k| **k != key)
        .map(|k| (strsim::levenshtein(&key, k), k))
        .filter(|(d, _)| *d <= 2)
        .min()
        .map(|(_, k)| k.clone())
}
