//! The folders and the switch of deep tasks in the config's text (specs/507-check-it, R-8 to
//! R-10). What the user wrote by hand stays, comments and order included: adding writes at the
//! end, removing takes out the project's own lines, and a text that would not read afterwards is
//! refused.

use std::ops::Range;

use toml_edit::{Document, DocumentMut, InlineTable, Item, Table};

use super::sections::MOST_PROJECTS;
use super::*;
use crate::deep::policy::RunPolicy;

/// Why a folder is not added. Its words are the page's.
#[derive(Debug)]
pub enum FolderRefused {
    Missing,
    Home,
    HoldsHome,
    Library,
    Ours,
    System,
    /// The name of the project that has it.
    Already(String),
    Full,
    /// Its name would change what the read-only rules mean.
    Unguarded,
    Config(ConfigError),
}

impl std::fmt::Display for FolderRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let words = match self {
            Self::Missing => "HyperMe can't find that folder.",
            Self::Home => "That is your home folder. Pick a project's folder inside it.",
            Self::HoldsHome => "That folder holds your home folder. Pick a project's folder.",
            Self::Library => "Your Library holds passwords and mail. Pick a project's folder.",
            Self::Ours => "HyperMe keeps its own data there. Pick a project's folder.",
            Self::System => "That folder is macOS's own. Pick a project's folder.",
            Self::Already(name) => return write!(f, "That folder is already there, as {name}."),
            Self::Full => return write!(f, "At most {MOST_PROJECTS} folders."),
            Self::Unguarded => "HyperMe can't guard a folder with that name. Rename it first.",
            Self::Config(error) => return error.fmt(f),
        };
        f.write_str(words)
    }
}

impl std::error::Error for FolderRefused {}

impl From<ConfigError> for FolderRefused {
    fn from(error: ConfigError) -> Self {
        Self::Config(error)
    }
}

/// Adds a project with this one folder and today's defaults. `data` is HyperMe's own data folder.
/// The folder is judged and written by its real path, links resolved.
pub fn add_deep_folder(
    text: &str,
    folder: &Path,
    home: &Path,
    data: &Path,
) -> Result<String, FolderRefused> {
    let config = Config::parse(text, Path::new("config.toml"))?;
    let projects = &config.deep_runs.projects;
    let real = std::fs::canonicalize(folder).map_err(|_| FolderRefused::Missing)?;
    if !real.is_dir() {
        return Err(FolderRefused::Missing);
    }
    // Without it nothing can be told apart from it.
    let home = std::fs::canonicalize(home).map_err(|_| FolderRefused::Missing)?;
    let data = std::fs::canonicalize(data).unwrap_or_else(|_| data.to_owned());
    if same(&real, &home) {
        return Err(FolderRefused::Home);
    }
    if within(&home, &real) {
        return Err(FolderRefused::HoldsHome);
    }
    if within(&real, &data) || within(&data, &real) {
        return Err(FolderRefused::Ours);
    }
    if within(&real, &home.join("Library")) {
        return Err(FolderRefused::Library);
    }
    if real.starts_with("/System") {
        return Err(FolderRefused::System);
    }
    let whole = |path: &String| match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => Path::new(path).to_owned(),
    };
    if let Some(project) = projects
        .iter()
        .find(|project| project.folders.iter().any(|path| same(&whole(path), &real)))
    {
        return Err(FolderRefused::Already(project.name.clone()));
    }
    if projects.len() >= MOST_PROJECTS {
        return Err(FolderRefused::Full);
    }
    if RunPolicy::new(vec![real.clone()], Default::default(), &[]).is_err() {
        return Err(FolderRefused::Unguarded);
    }
    let own = real.file_name().and_then(|name| name.to_str());
    let (Some(own), Some(path)) = (own, real.to_str()) else {
        return Err(FolderRefused::Unguarded);
    };
    let name = (1..)
        .map(|n| match n {
            1 => own.to_owned(),
            n => format!("{own} {n}"),
        })
        .find(|name| projects.iter().all(|project| project.name != *name))
        .expect("some name is free");
    let out = match in_a_list(text)? {
        Some(mut document) => {
            let mut project = InlineTable::new();
            project.insert("name", name.as_str().into());
            project.insert(
                "folders",
                std::iter::once(path).collect::<toml_edit::Array>().into(),
            );
            if let Some(list) = list_of(&mut document) {
                list.push(project);
            }
            document.to_string()
        }
        None => {
            let gap = if text.is_empty() || text.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            format!(
                "{text}{gap}\n[[deep_runs.projects]]\nname = {}\nfolders = [{}]\n",
                edit::quoted(&name),
                edit::quoted(path)
            )
        }
    };
    let after = Config::parse(&out, Path::new("config.toml"))?;
    let added = after.deep_runs.projects.last();
    if after.deep_runs.projects.len() != projects.len() + 1
        || added.is_none_or(|project| project.name != name || project.folders != [path])
    {
        return Err(not_a_change("deep_runs.projects").into());
    }
    Ok(out)
}

/// Takes out the project of this name, its own tables included. Without a project left the switch
/// goes off (R-10).
pub fn remove_deep_project(text: &str, name: &str) -> Result<String, ConfigError> {
    let before = Config::parse(text, Path::new("config.toml"))?;
    let mut left = before.deep_runs.projects;
    let at = left.iter().position(|project| project.name == name);
    let at = at.ok_or_else(|| not_a_change("deep_runs.projects"))?;
    left.remove(at);
    let mut out = match in_a_list(text)? {
        Some(mut document) => {
            if let Some(list) = list_of(&mut document) {
                list.remove(at);
            }
            document.to_string()
        }
        None => without(text, at)?,
    };
    if left.is_empty() && before.deep_runs.enabled {
        out = edit::put_value(&out, "deep_runs", "enabled", "false")?;
    }
    let after = Config::parse(&out, Path::new("config.toml"))?;
    if after.deep_runs.projects != left {
        return Err(not_a_change("deep_runs.projects"));
    }
    Ok(out)
}

/// Turns deep tasks on or off. On needs a project; that Claude Code was checked is the caller's
/// to show (R-10).
pub fn set_deep_runs(text: &str, on: bool) -> Result<String, ConfigError> {
    let config = Config::parse(text, Path::new("config.toml"))?;
    if on && config.deep_runs.projects.is_empty() {
        return Err(ConfigError::Invalid {
            path: "config.toml".into(),
            key: "deep_runs.enabled".to_owned(),
            message: "needs a folder first".to_owned(),
        });
    }
    let out = edit::put_value(
        text,
        "deep_runs",
        "enabled",
        if on { "true" } else { "false" },
    )?;
    if Config::parse(&out, Path::new("config.toml"))?
        .deep_runs
        .enabled
        != on
    {
        return Err(not_a_change("deep_runs.enabled"));
    }
    Ok(out)
}

fn not_a_change(key: &str) -> ConfigError {
    ConfigError::Invalid {
        path: "config.toml".into(),
        key: key.to_owned(),
        message: "is written in a way HyperMe can't change: edit the file".to_owned(),
    }
}

fn unread(error: toml_edit::TomlError) -> ConfigError {
    ConfigError::Parse {
        path: "config.toml".into(),
        message: error.to_string(),
    }
}

/// The document, when the projects are written as one list: `projects = [{ ... }]`.
fn in_a_list(text: &str) -> Result<Option<DocumentMut>, ConfigError> {
    let mut document: DocumentMut = text.parse().map_err(unread)?;
    Ok(list_of(&mut document).is_some().then_some(document))
}

fn list_of(document: &mut DocumentMut) -> Option<&mut toml_edit::Array> {
    let section = document.get_mut("deep_runs")?.as_table_like_mut()?;
    section.get_mut("projects")?.as_array_mut()
}

/// The text without the lines of the project at `at`, each written as `[[deep_runs.projects]]`.
/// Comments above its header and after its last value stay: they may be about something else.
fn without(text: &str, at: usize) -> Result<String, ConfigError> {
    let document = Document::parse(text).map_err(unread)?;
    let project = document
        .as_table()
        .get("deep_runs")
        .and_then(Item::as_table_like)
        .and_then(|section| section.get("projects"))
        .and_then(Item::as_array_of_tables)
        .and_then(|projects| projects.get(at))
        .ok_or_else(|| not_a_change("deep_runs.projects"))?;
    let mut parts = Vec::new();
    parts_of(project, &mut parts);
    let mut lines: Vec<Range<usize>> = parts
        .into_iter()
        .map(|part| {
            let start = text[..part.start].rfind('\n').map_or(0, |i| i + 1);
            let end = text[part.end..].find('\n');
            start..end.map_or(text.len(), |i| part.end + i + 1)
        })
        .collect();
    lines.sort_by_key(|part| part.start);
    let mut out = String::new();
    let mut kept = 0;
    for part in lines {
        out.push_str(&text[kept..part.start.max(kept)]);
        kept = kept.max(part.end);
    }
    out.push_str(&text[kept..]);
    Ok(out)
}

/// Where a table is written, from its header to its last value, and each table below it.
fn parts_of(table: &Table, parts: &mut Vec<Range<usize>>) {
    let mut own = table.span();
    values_of(table, &mut own, parts);
    parts.extend(own);
}

fn values_of(table: &Table, own: &mut Option<Range<usize>>, parts: &mut Vec<Range<usize>>) {
    for (_, item) in table.iter() {
        match item {
            // `presets.mail = "google"` stands among the values of the table it is in.
            Item::Table(below) if below.is_dotted() => values_of(below, own, parts),
            Item::Table(below) => parts_of(below, parts),
            Item::ArrayOfTables(all) => all.iter().for_each(|below| parts_of(below, parts)),
            Item::Value(value) => {
                if let (Some(own), Some(span)) = (own.as_mut(), value.span()) {
                    own.end = own.end.max(span.end);
                }
            }
            Item::None => {}
        }
    }
}

/// Whether `path` is `folder` or below it.
fn within(path: &Path, folder: &Path) -> bool {
    path.ancestors().any(|above| same(above, folder))
}

/// Whether two paths are one folder. By the file system and not by the words: macOS shows the
/// home folder below `/System/Volumes/Data` too.
#[cfg(unix)]
fn same(one: &Path, other: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let id = |path: &Path| std::fs::metadata(path).map(|m| (m.dev(), m.ino()));
    matches!((id(one), id(other)), (Ok(one), Ok(other)) if one == other)
}

#[cfg(not(unix))]
fn same(one: &Path, other: &Path) -> bool {
    let real = |path: &Path| std::fs::canonicalize(path);
    matches!((real(one), real(other)), (Ok(one), Ok(other)) if one == other)
}
