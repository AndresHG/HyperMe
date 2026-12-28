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

/// Every row that holds `words`.
pub(crate) fn rows(db: &Connection, words: &Words) -> Result<Vec<Row>> {
    let mut all = Vec::new();
    for table in tables(db)? {
        all.extend(read(db, &table, "", [], |row| {
            !row.lines(words).is_empty()
        })?);
    }
    Ok(all)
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
