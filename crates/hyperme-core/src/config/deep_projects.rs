//! The folders and the switch of deep tasks in the config's text (specs/507-check-it, R-8 to
//! R-10). What the user wrote by hand stays byte for byte, comments included: the text is parsed
//! only to know where each part is written, and a result that would not read as meant is refused.

use std::ops::Range;

use toml_edit::{Array, Document, Item, Table};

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
    /// It is hidden, or in a hidden folder.
    Hidden,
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
            Self::Hidden => "Hidden folders often hold passwords. Pick a project's folder.",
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

/// The real path of a folder that a deep task may read, links resolved, or why it may not
/// (R-8). `ours` are HyperMe's own: its data folder and the knowledge folder, there or not (spec 12,
/// R-54). Judged when a folder is added and again when a task starts, since a link can have taken its
/// place.
pub fn deep_folder(folder: &Path, home: &Path, ours: &[&Path]) -> Result<PathBuf, FolderRefused> {
    let real = std::fs::canonicalize(folder).map_err(|_| FolderRefused::Missing)?;
    if !real.is_dir() {
        return Err(FolderRefused::Missing);
    }
    // Without it nothing can be told apart from it.
    let home = std::fs::canonicalize(home).map_err(|_| FolderRefused::Missing)?;
    if same(&real, &home) {
        return Err(FolderRefused::Home);
    }
    if within(&home, &real) {
        return Err(FolderRefused::HoldsHome);
    }
    let holds_ours = |own: &&Path| {
        let own = std::fs::canonicalize(own).unwrap_or_else(|_| own.to_path_buf());
        within(&real, &own) || within(&own, &real)
    };
    if ours.iter().any(holds_ours) {
        return Err(FolderRefused::Ours);
    }
    if within(&real, &home.join("Library")) {
        return Err(FolderRefused::Library);
    }
    if real.starts_with("/System") {
        return Err(FolderRefused::System);
    }
    // The names of secret files are matched below the folder: inside `~/.docker` the rule for
    // `.docker/config.json` no longer says anything.
    if real
        .iter()
        .any(|part| part.to_string_lossy().starts_with('.'))
    {
        return Err(FolderRefused::Hidden);
    }
    if RunPolicy::new(vec![real.clone()], Default::default(), &[]).is_err() {
        return Err(FolderRefused::Unguarded);
    }
    Ok(real)
}

/// Adds a project with this one folder and today's defaults. The folder is written by its real
/// path.
pub fn add_deep_folder(
    text: &str,
    folder: &Path,
    home: &Path,
    ours: &[&Path],
) -> Result<String, FolderRefused> {
    let config = Config::parse(text, Path::new("config.toml"))?;
    let projects = &config.deep_runs.projects;
    let real = deep_folder(folder, home, ours)?;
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
    let (named, folders) = (edit::quoted(&name), edit::quoted(path));
    let document = Document::parse(text).map_err(unread)?;
    let out = match projects_in(&document).and_then(Item::as_array) {
        Some(list) => {
            let project = format!("{{ name = {named}, folders = [{folders}] }}");
            added_to(text, list, &project)?
        }
        None => {
            let gap = if text.is_empty() || text.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            format!("{text}{gap}\n[[deep_runs.projects]]\nname = {named}\nfolders = [{folders}]\n")
        }
    };
    // The whole section, so nothing else in it can have changed with the edit.
    let mut after = Config::parse(&out, Path::new("config.toml"))?.deep_runs;
    let added = after.projects.pop();
    if after != config.deep_runs
        || added.is_none_or(|project| project.name != name || project.folders != [path])
    {
        return Err(not_a_change("deep_runs.projects").into());
    }
    Ok(out)
}

/// Takes out the project of this name, its own tables included. Without a project left the switch
/// goes off (R-10).
pub fn remove_deep_project(text: &str, name: &str) -> Result<String, ConfigError> {
    let before = Config::parse(text, Path::new("config.toml"))?.deep_runs;
    let mut wanted = before.clone();
    let at = before
        .projects
        .iter()
        .position(|project| project.name == name);
    let at = at.ok_or_else(|| not_a_change("deep_runs.projects"))?;
    wanted.projects.remove(at);
    wanted.enabled &= !wanted.projects.is_empty();
    let mut out = without(text, at)?;
    if wanted.enabled != before.enabled {
        out = switched(&out, wanted.enabled)?;
    }
    only(&out, &wanted)?;
    Ok(out)
}

/// Turns deep tasks on or off. On needs a project; that Claude Code was checked is the caller's
/// to show (R-10).
pub fn set_deep_runs(text: &str, on: bool) -> Result<String, ConfigError> {
    let mut wanted = Config::parse(text, Path::new("config.toml"))?.deep_runs;
    if on && wanted.projects.is_empty() {
        return Err(ConfigError::Invalid {
            path: "config.toml".into(),
            key: "deep_runs.enabled".to_owned(),
            message: "needs a folder first".to_owned(),
        });
    }
    if wanted.enabled == on {
        return Ok(text.to_owned());
    }
    wanted.enabled = on;
    let out = switched(text, on)?;
    only(&out, &wanted)?;
    Ok(out)
}

/// Refuses a text whose whole section is not `wanted`: an edit may not bring anything else to
/// life in it.
fn only(out: &str, wanted: &DeepRuns) -> Result<(), ConfigError> {
    match Config::parse(out, Path::new("config.toml"))?.deep_runs == *wanted {
        true => Ok(()),
        false => Err(not_a_change("deep_runs")),
    }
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

fn projects_in<'a>(document: &'a Document<&str>) -> Option<&'a Item> {
    let section = document.as_table().get("deep_runs")?;
    section.as_table_like()?.get("projects")
}

/// The text with the switch at `on`: its value in place, else a line for it.
fn switched(text: &str, on: bool) -> Result<String, ConfigError> {
    let document = Document::parse(text).map_err(unread)?;
    let section = document
        .as_table()
        .get("deep_runs")
        .and_then(Item::as_table_like);
    let value = section.and_then(|section| section.get("enabled")?.span());
    match value {
        Some(value) => Ok(format!(
            "{}{on}{}",
            &text[..value.start],
            &text[value.end..]
        )),
        None => set_value(text, "deep_runs", "enabled", &on.to_string()),
    }
}

/// The text with `project` as the last of `projects = [...]`.
fn added_to(text: &str, list: &Array, project: &str) -> Result<String, ConfigError> {
    let lost = || not_a_change("deep_runs.projects");
    let close = list.span().ok_or_else(lost)?.end - 1;
    let mut out = text[..close].to_owned();
    if let Some(last) = list.iter().last() {
        let last = last.span().ok_or_else(lost)?.end;
        if comma(text, last).is_none() {
            out.insert(last, ',');
        }
    }
    // On a line of its own when the bracket has one.
    let own_line = out.trim_end_matches([' ', '\t']).ends_with('\n');
    match own_line {
        true => out.push_str(&format!("  {project},\n")),
        false if list.is_empty() => out.push_str(project),
        false => out.push_str(&format!(" {project}")),
    }
    out.push_str(&text[close..]);
    Ok(out)
}

/// The comma after the value that ends at `from`, past spaces and comments.
fn comma(text: &str, from: usize) -> Option<usize> {
    let mut comment = false;
    for (i, c) in text[from..].char_indices() {
        match c {
            '\n' => comment = false,
            _ if comment => {}
            '#' => comment = true,
            ',' => return Some(from + i),
            c if c.is_whitespace() => {}
            _ => return None,
        }
    }
    None
}

/// The text without the project at `at`. Comments around it stay: they may be about something
/// else.
fn without(text: &str, at: usize) -> Result<String, ConfigError> {
    let lost = || not_a_change("deep_runs.projects");
    let document = Document::parse(text).map_err(unread)?;
    let projects = projects_in(&document).ok_or_else(lost)?;
    if let Some(list) = projects.as_array() {
        let own = list.get(at).and_then(|project| project.span());
        let own = own.ok_or_else(lost)?;
        let mut out = text.to_owned();
        if let Some(comma) = comma(text, own.end) {
            out.remove(comma);
        }
        out.replace_range(own.clone(), "");
        // Its line, when nothing else is on it.
        let start = out[..own.start].rfind('\n').map_or(0, |i| i + 1);
        let end = out[own.start..].find('\n').map(|i| own.start + i + 1);
        if let Some(end) = end.filter(|end| start > 0 && out[start..*end].trim().is_empty()) {
            out.replace_range(start..end, "");
        }
        return Ok(out);
    }
    let project = projects
        .as_array_of_tables()
        .and_then(|projects| projects.get(at));
    let project = project.ok_or_else(lost)?;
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
