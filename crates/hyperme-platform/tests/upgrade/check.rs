//! T-8 (docs/plans/2026-12-10-test-system.md): what an update must keep of a user's data folder.
//! Shared by `tests/upgrade_fixtures.rs` (AC-2: the current code opens each published version's
//! folder) and `examples/upgrade_check.rs` (AC-3: the folder after the candidate ran on a runner).
//!
//! Three questions, each answered from the folder alone:
//! - rows: every table, column and row of each database before is still there after, value for
//!   value (a migration that drops a column or a row is red);
//! - settings: each invented setting and connector entry of the fill is in the config after, and
//!   the current code parses that config;
//! - jobs: the saved job rows load with the current code, and each built-in job is the one this
//!   code builds, keeping only its state (PR 739's rule, `scheduler::seed`).

#![allow(dead_code)] // each includer uses its own part

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use hyperme_core::config::Config;
use hyperme_core::config_file::ConfigFile;
use hyperme_core::scheduler::{self, Job, JobStore};
use hyperme_platform::dictionary_store::DictionaryStore;
use hyperme_platform::history::{ChatSettings, HistorySettings, SqliteHistory};
use hyperme_platform::task_store::SqliteTaskStore;
use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags};

/// The task store's file in the data folder (`app/src-tauri/src/tasks/mod.rs`).
pub const TASKS: &str = "hyperme.sqlite3";
/// History, chats, commands, usage and traces share this file (`runtime.rs`, `trace_store.rs`).
pub const HISTORY: &str = "history/history.sqlite3";
/// The personal dictionary (`app/src-tauri/src/dictionary.rs`).
pub const DICTIONARY: &str = "dictionary.sqlite";

/// The job table is rebuilt from code at every launch (PR 739), so its rows are held by
/// [`jobs_rebuilt`], never compared value for value.
const REBUILT: &[&str] = &["job"];

/// What a check counted, for the run's summary.
#[derive(Debug, Default)]
pub struct Kept {
    pub databases: usize,
    pub tables: usize,
    pub rows: usize,
    pub settings: usize,
    pub accounts: usize,
    pub jobs: usize,
}

/// The databases of a data folder, as paths relative to it.
pub fn databases(data: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(data, data, &mut found);
    found.sort();
    found
}

fn walk(root: &Path, dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(root, &path, found);
        } else if path
            .extension()
            .is_some_and(|e| e == "sqlite" || e == "sqlite3")
        {
            found.push(path.strip_prefix(root).unwrap().to_path_buf());
        }
    }
}

/// Opens every store of `data` with the current code, as the app does at launch: each one runs
/// its migrations. The history is opened with the folder's own settings.
pub fn open_stores(data: &Path, now_ms: i64) -> Result<(), String> {
    let config = load_config(data)?;
    if data.join(TASKS).exists() {
        let store =
            SqliteTaskStore::open(&data.join(TASKS)).map_err(|e| format!("{TASKS}: {e}"))?;
        let open = store
            .open_now()
            .map_err(|e| format!("{TASKS} open to-dos: {e}"))?;
        if open.is_empty() {
            return Err(format!("{TASKS}: no open to-do read back"));
        }
    }
    if data.join(HISTORY).exists() {
        let mut store = SqliteHistory::open_with_clock(
            &data.join("history"),
            HistorySettings::from_config(&config.history),
            move || now_ms,
        )
        .map_err(|e| format!("{HISTORY}: {e}"))?;
        store
            .set_chat_settings(ChatSettings::from_config(&config.history))
            .map_err(|e| format!("{HISTORY} chat settings: {e}"))?;
        let items = store.items().map_err(|e| format!("{HISTORY} items: {e}"))?;
        if items.is_empty() {
            return Err(format!("{HISTORY}: no dictation read back"));
        }
    }
    if data.join(DICTIONARY).exists() {
        DictionaryStore::open(&data.join(DICTIONARY)).map_err(|e| format!("{DICTIONARY}: {e}"))?;
    }
    Ok(())
}

/// When the job made the folder: the newest time its history holds (a dictation's start or end,
/// a chat thread's last change), in milliseconds since the Unix epoch. The stores open at this
/// time, as on the Mac of a user who updates that day, so retention runs as it would for them and
/// not by the date the test happens to run (issue 1183: the 0.3.3 fixture's chats passed their 30
/// days on 21 December 2026 and every branch went red). A folder with no history has no
/// retention to run, so it opens now; one with a history but no time in it fails.
pub fn made_at(data: &Path) -> Result<i64, String> {
    if !data.join(HISTORY).exists() {
        return Ok(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64));
    }
    let db = Connection::open_with_flags(data.join(HISTORY), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("{HISTORY}: {e}"))?;
    let has = |table: &str| {
        db.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |r| r.get::<_, i64>(0),
        )
        .is_ok_and(|n| n > 0)
    };
    let mut queries =
        vec!["SELECT max(max(started_ms), max(coalesce(finished_ms, 0))) FROM dictations"];
    if has("chat_threads") {
        queries.push("SELECT max(updated_ms) FROM chat_threads");
    }
    queries
        .iter()
        .filter_map(|q| {
            db.query_row(q, [], |r| r.get::<_, Option<i64>>(0))
                .ok()
                .flatten()
        })
        .max()
        .ok_or_else(|| format!("{HISTORY}: no time to open it at"))
}

/// The folder's config, read by the current code.
pub fn load_config(data: &Path) -> Result<std::sync::Arc<Config>, String> {
    ConfigFile::new(data.join("config.toml"))
        .load()
        .map_err(|e| format!("config.toml: {e}"))
}

/// A table's rows, each the values of `columns` in order.
fn rows(db: &Connection, table: &str, columns: &[String]) -> Result<Vec<Vec<Value>>, String> {
    let list = columns
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let mut stmt = db
        .prepare(&format!("SELECT {list} FROM \"{table}\""))
        .map_err(|e| format!("{table}: {e}"))?;
    let n = columns.len();
    let out = stmt
        .query_map([], |r| (0..n).map(|i| r.get::<_, Value>(i)).collect())
        .map_err(|e| format!("{table}: {e}"))?
        .collect::<Result<Vec<Vec<Value>>, _>>()
        .map_err(|e| format!("{table}: {e}"))?;
    Ok(out)
}

fn tables(db: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(|e| e.to_string())?;
    let names = stmt
        .query_map([], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<String>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(names)
}

fn columns(db: &Connection, table: &str) -> Result<Vec<String>, String> {
    let mut stmt = db
        .prepare(&format!("PRAGMA table_info(\"{table}\")"))
        .map_err(|e| e.to_string())?;
    let names = stmt
        .query_map([], |r| r.get(1))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<String>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(names)
}

fn read_only(path: &Path) -> Result<Connection, String> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Every database, table, column and row of `before` is in `after`, value for value; a row is
/// matched as a whole, as often as it occurs. Tables the code rebuilds ([`REBUILT`]) are left to
/// their own check. `volatile` names columns the app may change on its own at launch, each with
/// why; their values are not compared, but the column must still exist.
pub fn rows_kept(
    before: &Path,
    after: &Path,
    volatile: &[(&str, &str, &str)],
    kept: &mut Kept,
) -> Result<(), String> {
    let mut lost = Vec::new();
    let dbs = databases(before);
    if dbs.is_empty() {
        return Err(format!("no database in {}", before.display()));
    }
    for rel in dbs {
        let name = rel.display().to_string();
        if !after.join(&rel).exists() {
            lost.push(format!("{name} is gone"));
            continue;
        }
        let old = read_only(&before.join(&rel))?;
        let new = read_only(&after.join(&rel))?;
        let new_tables = tables(&new)?;
        kept.databases += 1;
        for table in tables(&old)? {
            if !new_tables.contains(&table) {
                lost.push(format!("{name}: table {table} is gone"));
                continue;
            }
            kept.tables += 1;
            let old_columns = columns(&old, &table)?;
            let new_columns = columns(&new, &table)?;
            let gone: Vec<&String> = old_columns
                .iter()
                .filter(|c| !new_columns.contains(c))
                .collect();
            if !gone.is_empty() {
                lost.push(format!("{name}: {table} lost column(s) {gone:?}"));
                continue;
            }
            if REBUILT.contains(&table.as_str()) {
                continue;
            }
            let compared: Vec<String> = old_columns
                .into_iter()
                .filter(|c| !volatile.iter().any(|(t, col, _)| *t == table && col == c))
                .collect();
            let mut left = count(rows(&new, &table, &compared)?);
            for row in rows(&old, &table, &compared)? {
                match left.get_mut(&key(&row)) {
                    Some(n) if *n > 0 => {
                        *n -= 1;
                        kept.rows += 1;
                    }
                    _ => lost.push(format!(
                        "{name}: a row of {table} is gone or changed: {row:?}"
                    )),
                }
            }
        }
    }
    if lost.is_empty() {
        Ok(())
    } else {
        Err(lost.join("; "))
    }
}

fn key(row: &[Value]) -> String {
    format!("{row:?}")
}

fn count(rows: Vec<Vec<Value>>) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for row in rows {
        *out.entry(key(&row)).or_insert(0) += 1;
    }
    out
}

/// Each invented setting of `fill/settings.txt` (`<section>.<key> = <TOML value>`) has its value
/// in the config of `after`, each connector entry of `fill/append.toml` is there field for field,
/// and the current code parses that config.
pub fn settings_kept(fill: &Path, after: &Path, kept: &mut Kept) -> Result<(), String> {
    load_config(after)?;
    let text = std::fs::read_to_string(after.join("config.toml")).map_err(|e| e.to_string())?;
    let config: toml::Table = text.parse().map_err(|e| format!("config.toml: {e}"))?;
    let mut lost = Vec::new();
    let wanted = std::fs::read_to_string(fill.join("settings.txt"))
        .map_err(|e| format!("{}: {e}", fill.join("settings.txt").display()))?;
    for line in wanted.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line
            .split_once('=')
            .ok_or_else(|| format!("settings.txt: {line}"))?;
        let (name, value) = (name.trim(), value.trim());
        let expected: toml::Table = format!("v = {value}")
            .parse()
            .map_err(|e| format!("settings.txt: {line}: {e}"))?;
        let (section, field) = name
            .rsplit_once('.')
            .ok_or_else(|| format!("settings.txt: {line}"))?;
        let found = section
            .split('.')
            .try_fold(&config, |t, part| t.get(part)?.as_table())
            .and_then(|t| t.get(field));
        if found == expected.get("v") {
            kept.settings += 1;
        } else {
            lost.push(format!("{name} is {found:?}, not {value}"));
        }
    }
    let appended = fill.join("append.toml");
    if appended.exists() {
        let added: toml::Table = std::fs::read_to_string(&appended)
            .map_err(|e| e.to_string())?
            .parse()
            .map_err(|e| format!("append.toml: {e}"))?;
        let have = accounts(&config);
        for entry in accounts(&added) {
            let present = have
                .iter()
                .any(|h| entry.iter().all(|(k, v)| h.get(k) == Some(v)));
            if present {
                kept.accounts += 1;
            } else {
                lost.push(format!("the connector entry {entry:?} is gone or changed"));
            }
        }
    }
    if lost.is_empty() {
        Ok(())
    } else {
        Err(lost.join("; "))
    }
}

fn accounts(t: &toml::Table) -> Vec<toml::Table> {
    t.get("connectors")
        .and_then(|c| c.get("accounts"))
        .and_then(|a| a.as_array())
        .map(|a| a.iter().filter_map(|e| e.as_table().cloned()).collect())
        .unwrap_or_default()
}

/// The saved job rows load with the current code, and the job table the app builds from them is
/// this code's: each built-in job has the kind, schedule and tools this version builds, and only
/// its state (on or off, last run, failures) from its row; a job the user added is kept as
/// stored (PR 739's rule).
pub fn jobs_rebuilt(after: &Path, kept: &mut Kept) -> Result<(), String> {
    if !after.join(TASKS).exists() {
        return Ok(());
    }
    let config = load_config(after)?;
    let presets = after.join("presets");
    let registry = hyperme_core::connector_settings::registry(
        presets.is_dir().then_some(presets.as_path()),
        &config.connectors,
    )
    .map_err(|e| format!("the connectors' registry: {e}"))?;
    let mut builtin = scheduler::builtin_jobs(&config.tasks);
    builtin.extend(hyperme_core::sync::sync_jobs(&registry, &config.connectors));
    // Opening the store migrates it, so the saved jobs are read from a copy: the folder checked
    // stays as the candidate left it, and a second check of it sees the same thing.
    let copy = std::env::temp_dir().join(format!(
        "hyperme-upgrade-jobs-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::create_dir_all(&copy).map_err(|e| e.to_string())?;
    for file in std::fs::read_dir(after)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let name = file.file_name();
        if name.to_string_lossy().starts_with(TASKS) {
            std::fs::copy(file.path(), copy.join(&name)).map_err(|e| e.to_string())?;
        }
    }
    let stored = read_jobs(&copy.join(TASKS));
    let _ = std::fs::remove_dir_all(&copy);
    let stored = stored?;
    if stored.is_empty() {
        return Err(format!("{TASKS}: no saved job"));
    }
    let table = scheduler::seed(stored.clone(), builtin.clone());
    let mut wrong = Vec::new();
    for b in &builtin {
        let Some(j) = table.iter().find(|j| j.name == b.name) else {
            wrong.push(format!("{} is missing", b.name));
            continue;
        };
        if j.kind != b.kind || j.schedule != b.schedule || j.allowlist != b.allowlist {
            wrong.push(format!("{} is not this code's job", b.name));
        }
        if let Some(s) = stored.iter().find(|s| s.name == b.name)
            && (j.enabled != s.enabled || j.last_run != s.last_run)
        {
            wrong.push(format!("{} lost its saved state", b.name));
        }
        kept.jobs += 1;
    }
    for s in stored
        .iter()
        .filter(|s| !builtin.iter().any(|b| b.name == s.name))
        .filter(|s| s.kind == scheduler::JobKind::Prompt)
    {
        if table.iter().find(|j| j.name == s.name) != Some(s) {
            wrong.push(format!("the user's job {} changed", s.name));
        }
        kept.jobs += 1;
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("; "))
    }
}

/// Copies the folder `from` to `to`, files and subfolders.
pub fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// The saved jobs of the task store at `path`, with the current code (which migrates it).
fn read_jobs(path: &Path) -> Result<Vec<Job>, String> {
    let store = SqliteTaskStore::open(path).map_err(|e| format!("{TASKS}: {e}"))?;
    tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(store.jobs())
        .map_err(|e| format!("{TASKS}: the saved jobs do not load: {e}"))
}
