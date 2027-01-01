//! The rows of a database that hold the words of a fact (spec 12, R-19). Every text of every table is
//! read, so that a table which nobody thought of is found too. Only read when the user forgets a fact.

use hyperme_core::knowledge::forget::Words;
use rusqlite::types::Value;
use rusqlite::{Connection, Params, Result};

/// One row, with every column it has. No `Debug`: it holds the user's words (R-79).
#[derive(Clone)]
pub(crate) struct Row {
    pub table: String,
    cells: Vec<(String, Value)>,
}

impl Row {
    pub fn text(&self, column: &str) -> Option<&str> {
        self.cells.iter().find_map(|(name, value)| match value {
            Value::Text(text) if name == column => Some(text.as_str()),
            _ => None,
        })
    }

    pub fn number(&self, column: &str) -> Option<i64> {
        self.cells.iter().find_map(|(name, value)| match value {
            Value::Integer(n) if name == column => Some(*n),
            _ => None,
        })
    }

    /// All it holds, to tell whether it is still as it was.
    pub fn whole(&self) -> String {
        format!("{:?}", self.cells)
    }

    /// Its lines that hold `words`, each once.
    pub fn lines(&self, words: &Words) -> Vec<String> {
        let mut all = Vec::new();
        for (name, value) in &self.cells {
            // The folded copy that a command is searched by repeats what is in the others.
            if let Value::Text(text) = value
                && (name != "search" || all.is_empty())
            {
                all.extend(lines(words, text));
            }
        }
        once(all)
    }
}

pub(crate) fn once(lines: Vec<String>) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for line in lines {
        if !all.contains(&line) {
            all.push(line);
        }
    }
    all
}

/// The lines of a text that hold `words`; of the texts in it when it is JSON.
fn lines(words: &Words, text: &str) -> Vec<String> {
    match serde_json::from_str(text) {
        Ok(json @ (serde_json::Value::Array(_) | serde_json::Value::Object(_))) => {
            words.lines_of(&json)
        }
        _ => words.lines(text),
    }
}

pub(crate) fn tables(db: &Connection) -> Result<Vec<String>> {
    let mut names = db.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
         ORDER BY name",
    )?;
    names.query_map([], |row| row.get(0))?.collect()
}

/// Some rows of `table`, those after `from`, and what is `from` for the next ones. None at its end.
pub(crate) fn some(
    db: &Connection,
    table: &str,
    from: Option<i64>,
) -> Result<(Vec<Row>, Option<i64>)> {
    const SOME: i64 = 100;
    // Only a key that is an integer keeps its row's number: `VACUUM` gives the others new ones.
    let numbered = "SELECT count(*) = 1 AND max(upper(type)) = 'INTEGER' FROM pragma_table_info(?1)
                    WHERE pk > 0";
    let numbered: Option<bool> = db.query_row(numbered, [table], |row| row.get(0))?;
    // The traces' `span` has none either, but it is long and holds no word of the user's.
    if numbered != Some(true) && table != "span" {
        // All at once, since some may go meanwhile. They are few.
        let rows = match from {
            None => read(db, table, "", [], |_| true)?,
            Some(_) => Vec::new(),
        };
        return Ok((rows, Some(0)));
    }
    // By number, so that those before are not read again, nor one missed when they are deleted.
    let after = "WHERE rowid > ?1 ORDER BY rowid LIMIT ?2";
    let from = (from.unwrap_or(i64::MIN), SOME);
    let rows = read(db, table, after, from, |_| true)?;
    let last = format!("SELECT max(n) FROM (SELECT rowid AS n FROM \"{table}\" {after})");
    Ok((rows, db.query_row(&last, from, |row| row.get(0))?))
}

/// The rows of `table` that `keep` says. `filter` is what follows the table's name in the query.
pub(crate) fn read(
    db: &Connection,
    table: &str,
    filter: &str,
    params: impl Params,
    keep: impl Fn(&Row) -> bool,
) -> Result<Vec<Row>> {
    let mut query = db.prepare(&format!("SELECT * FROM \"{table}\" {filter}"))?;
    let names: Vec<String> = query.column_names().map(str::to_owned).collect();
    let (mut rows, mut all) = (query.query(params)?, Vec::new());
    while let Some(found) = rows.next()? {
        let cell = |(n, name): (usize, &String)| found.get(n).map(|value| (name.clone(), value));
        let row = Row {
            table: table.to_owned(),
            cells: names.iter().enumerate().map(cell).collect::<Result<_>>()?,
        };
        if keep(&row) {
            all.push(row);
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 12 AC-99: a few at a time gives every row of any kind of table, also of one that loses some
    /// meanwhile, and when the file is built again in between.
    #[test]
    fn some_and_some_are_all() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE numbered (id INTEGER PRIMARY KEY, words TEXT);
             CREATE TABLE plain (words TEXT PRIMARY KEY);
             CREATE TABLE named (words TEXT PRIMARY KEY) WITHOUT ROWID;
             CREATE TABLE span (words TEXT, idx INTEGER, PRIMARY KEY (words, idx));",
        )
        .unwrap();
        for table in ["numbered", "plain", "named", "span"] {
            for n in 0..250 {
                let insert = format!("INSERT INTO {table} (words) VALUES (?1)");
                db.execute(&insert, [format!("words {n:0>3}")]).unwrap();
            }
            let (mut from, mut all) = (None, Vec::new());
            loop {
                let (rows, next) = some(&db, table, from).unwrap();
                if rows.is_empty() {
                    break;
                }
                assert!(rows.len() <= 100 || ["plain", "named"].contains(&table));
                all.extend(rows.iter().map(|row| row.text("words").unwrap().to_owned()));
                if from.is_none() && table != "span" {
                    let first = format!("DELETE FROM {table} WHERE words < 'words 050'");
                    db.execute(&first, []).unwrap();
                    db.execute_batch("VACUUM").unwrap();
                }
                from = next;
            }
            let every: Vec<_> = (0..250).map(|n| format!("words {n:0>3}")).collect();
            assert_eq!(all, every, "{table}");
        }
    }
}
