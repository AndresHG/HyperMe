//! What a deep run's agent may do: one function, [`decide`], answers every tool call, and
//! [`RunPolicy::denied_tools`] builds the command line's deny list from the same tables
//! (spec 507, R-13 to R-17a). The rule is read-only, and what is not known to read is refused
//! or asked. A builder of a looser policy writes another one, with its own spec; no flag here
//! loosens this one.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use super::web::{self, Carried, Outgoing, Seen};
use crate::registry::{Connector, Registry, ToolAccess, glob, send_like};

/// Words that make a tool a write, anywhere in its own name (R-16).
const WRITE_WORDS: &[&str] = &[
    "send", "reply", "forward", "draft", "create", "update", "delete", "trash", "archive", "label",
    "move", "post", "comment", "write", "edit", "set", "add", "remove", "assign", "close", "merge",
    "publish", "upload", "share", "execute", "run", "invoke", "submit", "approve", "invite",
    "insert", "upsert", "save", "push", "deploy", "sync", "schedule", "navigate", "click", "type",
    "fill", "mark", "resolve",
];

/// The write words that presets' own reads hold (`list_labels`, `get_draft`,
/// `list_issue_types`): the command line denies them only at the start of a name.
const IN_PRESET_READS: &[&str] = &["label", "draft", "type"];

/// Words of tools that run something, anywhere in the server's or the tool's name (R-15).
const RUN_WORDS: &[&str] = &[
    "shell",
    "terminal",
    "exec",
    "browser",
    "navigate",
    "playwright",
    "puppeteer",
];

/// Files that hold secrets, by name (R-15). A part between slashes matches one folder or file.
const SECRET_FILES: &[&str] = &[
    ".env*",
    ".envrc",
    "*.pem",
    "*.key",
    "*.p12",
    "*.keystore",
    "id_rsa*",
    "id_ed25519*",
    ".npmrc",
    ".netrc",
    ".pypirc",
    ".git/config",
    "*.tfvars",
    "*.tfstate",
    "kubeconfig*",
    ".docker/config.json",
    "credentials*",
    "secrets*",
    "*.kdbx",
    ".mcp.json",
];

/// Asks that may reach the card in one run (R-29).
pub const MAX_ASKS: u32 = 5;

/// One tool call, as the agent makes it.
#[derive(Debug, Clone, Copy)]
pub struct ToolCall<'a> {
    /// The name as Claude Code gives it: `Read`, `mcp__<server>__<tool>`.
    pub name: &'a str,
    pub input: &'a Value,
    /// The real place of each path that [`paths`] names, with links resolved, `~` and relative
    /// paths taken as the agent takes them, and a part that does not exist kept as written.
    /// [`decide`] touches no disk; a path missing here is refused.
    pub real: &'a BTreeMap<String, PathBuf>,
}

/// The answer to one call. An allow is for that call only (R-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask(Ask),
    Refuse(Refusal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// The agent's own question.
    Question,
    /// A tool nobody listed. When its arguments carry something private, the card shows it and
    /// offers no way to allow it (R-24).
    UnknownTool { carries: Option<Carried> },
}

/// Why a call was refused. Holds no word of the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A tool of the agent's own that a run never has (Bash, Write).
    NotOffered,
    /// The call is not in a shape HyperMe knows.
    Unreadable,
    /// A tool HyperMe's own connectors never run by themselves.
    NeedsPreview,
    Write,
    RunsThings,
    /// A connector whose unlisted tools are off (Linear).
    Unlisted,
    SecretFile,
    OutsideFolders,
    TooManyAsks,
    Carries(Carried),
    /// A web address that is not a public `https` site.
    Address,
    /// An earlier call has not answered yet, so its text cannot be compared.
    Waiting,
    /// More text was read than HyperMe keeps to compare.
    TooMuchRead,
}

impl Refusal {
    /// What the agent is told and the running line shows.
    pub fn words(self) -> &'static str {
        match self {
            Refusal::NotOffered => "this tool is not part of a deep run",
            Refusal::Unreadable => "HyperMe can't read this call",
            Refusal::NeedsPreview | Refusal::Write => "a deep run only reads",
            Refusal::RunsThings => "a deep run never runs a program or a browser",
            Refusal::Unlisted => "HyperMe doesn't know this tool",
            Refusal::SecretFile => "this file may hold secrets",
            Refusal::OutsideFolders => "outside the project's folders",
            Refusal::TooManyAsks => "the run has asked too many times",
            Refusal::Carries(carried) => carried.words(),
            Refusal::Address => "not a public https address",
            Refusal::Waiting => "an earlier call has not answered yet",
            Refusal::TooMuchRead => "the run has read too much to check what leaves",
        }
    }
}

/// Why a project cannot be run. Names the entry, never a file's contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyError(pub String);

impl std::fmt::Display for PolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PolicyError {}

/// The read-only policy of one project.
#[derive(Debug, Clone)]
pub struct RunPolicy {
    folders: Vec<PathBuf>,
    /// The presets that ship with HyperMe, as shipped: the user's own switches change nothing.
    presets: Registry,
    /// The user's MCP server name to the preset it is (R-14).
    servers: BTreeMap<String, String>,
    read_only_tools: Vec<String>,
    /// [`SECRET_FILES`] and the project's own, folded.
    secret_files: Vec<String>,
}

impl RunPolicy {
    /// `folders` are real paths, links resolved. `servers` says which of the user's MCP servers
    /// is which preset; `read_only_tools` are exact names as Claude Code gives them.
    pub fn new(
        folders: Vec<PathBuf>,
        servers: BTreeMap<String, String>,
        read_only_tools: Vec<String>,
        secret_patterns: &[String],
    ) -> Result<RunPolicy, PolicyError> {
        if folders.is_empty() {
            return Err(PolicyError("the project has no folder".to_owned()));
        }
        for folder in &folders {
            // The deny list writes the folder into a rule, where these would change its meaning.
            let plain = folder.to_str().is_some_and(|text| {
                !text.contains(|c: char| c.is_control() || "*?[]{}(),!\\".contains(c))
            });
            let real = folder.is_absolute()
                && folder.components().count() > 1
                && !folder.components().any(|c| c == Component::ParentDir);
            if !(plain && real) {
                return Err(PolicyError(format!(
                    "{}: a deep run can't guard this folder",
                    folder.display()
                )));
            }
        }
        for pattern in secret_patterns {
            // What Claude Code's rules and `glob` would read differently is refused.
            let name = pattern.trim_start_matches("**/");
            if name.trim_matches(['*', '/', ' ', '.']).is_empty()
                || name.contains("**")
                || name.contains(|c: char| c.is_control() || "()[]{},?!#\\".contains(c))
            {
                return Err(PolicyError(format!(
                    "secret_patterns: {pattern:?} can't be used"
                )));
            }
        }
        let presets = Registry::load(None, &[]).map_err(|error| PolicyError(error.to_string()))?;
        for (server, preset) in &servers {
            if presets.get(preset).is_none() {
                return Err(PolicyError(format!(
                    "presets: {server:?} names {preset:?}, which HyperMe doesn't know"
                )));
            }
        }
        Ok(RunPolicy {
            folders,
            presets,
            servers,
            read_only_tools,
            secret_files: SECRET_FILES
                .iter()
                .copied()
                .chain(secret_patterns.iter().map(String::as_str))
                .map(|pattern| fold(pattern.trim_start_matches("**/").trim_matches('/')))
                .collect(),
        })
    }

    /// The command line's deny list (R-15): what Claude Code itself refuses, before [`decide`]
    /// is asked. Everything here is refused by [`decide`] too; `decide` also refuses more.
    pub fn denied_tools(&self) -> Vec<String> {
        let mut denied = vec!["Bash".to_owned()];
        for folder in &self.folders {
            for file in &self.secret_files {
                // `//` starts a path from the disk's root in Claude Code's rules.
                denied.push(format!("Read(/{}/**/{file})", folder.display()));
            }
        }
        for word in WRITE_WORDS {
            denied.push(if IN_PRESET_READS.contains(word) {
                format!("mcp__*__{word}*")
            } else {
                format!("mcp__*__*{word}*")
            });
        }
        for word in RUN_WORDS {
            denied.push(format!("mcp__*{word}*"));
        }
        for tool in self.presets.connectors().iter().flat_map(never_alone) {
            denied.push(format!("mcp__*__{tool}"));
        }
        denied
    }

    /// The path below the project folder that holds `real`, in parts, folded.
    fn inside(&self, real: &Path) -> Option<Vec<String>> {
        if real.components().any(|c| c == Component::ParentDir) {
            return None;
        }
        self.folders.iter().find_map(|folder| {
            let below = real.strip_prefix(folder).ok()?;
            Some(
                below
                    .iter()
                    .map(|part| fold(&part.to_string_lossy()))
                    .collect(),
            )
        })
    }

    /// Whether folded path parts name a secret file, or lie in a folder named so.
    fn secret(&self, parts: &[String]) -> bool {
        self.secret_files.iter().any(|pattern| {
            let pattern: Vec<&str> = pattern.split('/').collect();
            parts
                .windows(pattern.len())
                .any(|window| pattern.iter().zip(window).all(|(p, part)| glob(p, part)))
        })
    }

    /// Whether a path, as written, names a secret file. An absolute one is looked at below the
    /// project's folder, or by its last two parts (`.git/config`).
    fn secret_as_written(&self, text: &str) -> bool {
        let parts = match self.inside(Path::new(text)) {
            Some(parts) => parts,
            None if text.starts_with(['/', '~']) => {
                let parts = parts_of(text);
                parts[parts.len().saturating_sub(2)..].to_vec()
            }
            None => parts_of(text),
        };
        self.secret(&parts)
    }

    /// One path of the call: where it really is, and what it is called.
    fn path(&self, call: &ToolCall<'_>, text: &str) -> Result<(), Refusal> {
        let real = call.real.get(text).ok_or(Refusal::OutsideFolders)?;
        let parts = self.inside(real).ok_or(Refusal::OutsideFolders)?;
        if self.secret(&parts) || self.secret_as_written(text) {
            return Err(Refusal::SecretFile);
        }
        Ok(())
    }

    /// A pattern of file names (Glob's pattern, Grep's `glob`). It may not climb, and may not
    /// name a secret file; one that only could match it (`**/*`) is left to the agent's own
    /// deny list and to [`shows_secret`].
    fn pattern(&self, pattern: &str) -> Result<(), Refusal> {
        // `.en{v,x}` is `.en*` and what the braces hold.
        let pattern = pattern.replace('{', "*,");
        for piece in pattern.split(|c: char| c.is_whitespace() || "},!".contains(c)) {
            let parts = parts_of(piece);
            if parts.iter().any(|part| part == "..") {
                return Err(Refusal::OutsideFolders);
            }
            let bare: Vec<String> = parts
                .iter()
                .map(|part| part.replace(['*', '?', '[', ']', '\\'], ""))
                .collect();
            let starts_as_secret = parts.iter().any(|part| {
                let start = literal_start(part);
                start.len() < part.len()
                    && start.len() > 1
                    && self
                        .secret_files
                        .iter()
                        .any(|secret| literal_start(secret).starts_with(start))
            });
            if self.secret(&parts) || self.secret(&bare) || starts_as_secret {
                return Err(Refusal::SecretFile);
            }
        }
        Ok(())
    }
}

/// The preset tools that never run by themselves, as patterns (R-17a, rule 1): forbidden, off,
/// ask before, and those only a preview may call.
fn never_alone(preset: &Connector) -> impl Iterator<Item = &str> {
    preset
        .forbidden_tools
        .iter()
        .chain(&preset.tools.off)
        .chain(&preset.tools.ask)
        .map(String::as_str)
        .chain(
            preset
                .actions
                .iter()
                .filter(|action| action.plan_only)
                .map(|action| action.tool.as_str()),
        )
}

/// What a tool of an MCP server is, by its name and the lists alone (R-17a).
enum Kind {
    /// On the read list of the preset its server is.
    PresetRead,
    /// Written by the owner in `read_only_tools`.
    Listed,
    Unknown,
}

fn kind(policy: &RunPolicy, full: &str, server: &str, tool: &str) -> Result<Kind, Refusal> {
    let folded = fold(tool);
    let presets = policy.presets.connectors();
    if presets
        .iter()
        .flat_map(never_alone)
        .any(|pattern| glob(&fold(pattern), &folded))
    {
        return Err(Refusal::NeedsPreview);
    }
    let preset = policy
        .servers
        .get(server)
        .and_then(|preset| policy.presets.get(preset));
    if preset.is_some_and(|preset| preset.tools.read.iter().any(|read| read == tool)) {
        return Ok(Kind::PresetRead);
    }
    let anywhere = fold(full);
    if RUN_WORDS.iter().any(|word| anywhere.contains(word)) {
        return Err(Refusal::RunsThings);
    }
    if WRITE_WORDS.iter().any(|word| folded.contains(word)) || send_like(tool) {
        return Err(Refusal::Write);
    }
    if policy.read_only_tools.iter().any(|name| name == full) {
        return Ok(Kind::Listed);
    }
    if preset.is_some_and(|preset| preset.unlisted == ToolAccess::Off) {
        return Err(Refusal::Unlisted);
    }
    Ok(Kind::Unknown)
}

/// Decides one call (R-13). `seen` is what the run has been given and has read; `asks` how many
/// asks have reached the card.
pub fn decide(call: &ToolCall<'_>, policy: &RunPolicy, seen: &Seen, asks: u32) -> Decision {
    match answer(call, policy, seen) {
        Ok(Decision::Ask(_)) if asks >= MAX_ASKS => Decision::Refuse(Refusal::TooManyAsks),
        Ok(decision) => decision,
        Err(refusal) => Decision::Refuse(refusal),
    }
}

fn answer(call: &ToolCall<'_>, policy: &RunPolicy, seen: &Seen) -> Result<Decision, Refusal> {
    let input = call.input.as_object().ok_or(Refusal::Unreadable)?;
    // A field these tools do not have today could be one that matters: refused, not guessed.
    let only = |known: &[&str]| {
        if input.keys().all(|key| known.contains(&key.as_str())) {
            Ok(())
        } else {
            Err(Refusal::Unreadable)
        }
    };
    let text = |key: &str| match input.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str())),
        Some(_) => Err(Refusal::Unreadable),
    };
    if let Some((server, tool)) = mcp_name(call.name) {
        return answer_mcp(call, policy, seen, server, tool);
    }
    match call.name {
        "Read" => {
            only(&["file_path", "offset", "limit", "pages", "allow_large"])?;
            text("file_path")?.ok_or(Refusal::Unreadable)?;
        }
        "Glob" => {
            only(&["pattern", "path"])?;
            text("path")?;
            policy.pattern(text("pattern")?.ok_or(Refusal::Unreadable)?)?;
        }
        "Grep" => {
            only(&[
                "pattern",
                "path",
                "glob",
                "type",
                "output_mode",
                "-i",
                "-o",
                "-n",
                "-A",
                "-B",
                "-C",
                "context",
                "head_limit",
                "offset",
                "multiline",
            ])?;
            text("path")?;
            policy.pattern(text("glob")?.unwrap_or_default())?;
        }
        "WebSearch" => {
            only(&["query", "allowed_domains", "blocked_domains"])?;
            text("query")?.ok_or(Refusal::Unreadable)?;
            web::check(&Outgoing::new(call.input), seen)?;
            return Ok(Decision::Allow);
        }
        "WebFetch" => {
            // `prompt` stays with the agent; only the address reaches the site (R-14a).
            only(&["url", "prompt", "offset"])?;
            let url = text("url")?.ok_or(Refusal::Unreadable)?;
            if !web::public_https(url) {
                return Err(Refusal::Address);
            }
            web::check(&Outgoing::new(&Value::from(url)), seen)?;
            return Ok(Decision::Allow);
        }
        "StructuredOutput" => return Ok(Decision::Allow),
        "AskUserQuestion" => return Ok(Decision::Ask(Ask::Question)),
        _ => return Err(Refusal::NotOffered),
    }
    for path in paths(call.name, call.input) {
        policy.path(call, &path)?;
    }
    Ok(Decision::Allow)
}

/// A call of an MCP server's tool: what it is (R-17a), then what it carries (R-14c).
fn answer_mcp(
    call: &ToolCall<'_>,
    policy: &RunPolicy,
    seen: &Seen,
    server: &str,
    tool: &str,
) -> Result<Decision, Refusal> {
    let kind = kind(policy, call.name, server, tool)?;
    let outgoing = Outgoing::new(call.input);
    // A preset's read asks its own service; any other tool may open files on this Mac.
    if !matches!(kind, Kind::PresetRead) {
        for text in web::texts(call.input) {
            if candidates(&text).any(|c| names_a_file(c, &text) && policy.secret_as_written(c)) {
                return Err(Refusal::SecretFile);
            }
        }
        for path in paths(call.name, call.input) {
            policy.path(call, &path)?;
        }
    }
    if matches!(kind, Kind::Unknown) {
        if seen.full() {
            return Err(Refusal::TooMuchRead);
        }
        let carries = seen.carried(&outgoing, None);
        return Ok(Decision::Ask(Ask::UnknownTool { carries }));
    }
    let addresses = outgoing.addresses();
    if web::looks_like_web(call.name) || !addresses.is_empty() {
        if !addresses.iter().all(|address| web::public_https(address)) {
            return Err(Refusal::Address);
        }
        web::check(&outgoing, seen)?;
    } else if matches!(kind, Kind::Listed) {
        web::check_except(&outgoing, seen, server)?;
    } else {
        if seen.full() {
            return Err(Refusal::TooMuchRead);
        }
        if let Some(carried) = seen.carried(&outgoing, Some(server)) {
            return Err(Refusal::Carries(carried));
        }
    }
    Ok(Decision::Allow)
}

/// The server and tool of `mcp__<server>__<tool>`.
pub(super) fn mcp_name(name: &str) -> Option<(&str, &str)> {
    let (server, tool) = name.strip_prefix("mcp__")?.split_once("__")?;
    (!server.is_empty() && !tool.is_empty()).then_some((server, tool))
}

/// The paths a call names, as written: the caller finds the real place of each for
/// [`ToolCall::real`]. For a pattern, the folder it starts from.
pub fn paths(name: &str, input: &Value) -> Vec<String> {
    let text = |key: &str| input.get(key).and_then(Value::as_str).unwrap_or_default();
    let mut paths = Vec::new();
    let mut from = |base: &str, pattern: &str| {
        let mut path = base.to_owned();
        let pieces = pattern.split(|c: char| c.is_whitespace() || c == ',');
        for piece in std::iter::once(pattern).chain(pieces) {
            let start = pattern_folder(piece.trim_start_matches('!'));
            if start.starts_with('/') || base.is_empty() {
                path = start;
            } else if !start.is_empty() {
                path = format!("{base}/{start}");
            }
            if !path.is_empty() {
                paths.push(path.clone());
            }
        }
    };
    match name {
        "Read" => paths.push(text("file_path").to_owned()),
        "Glob" => {
            from(text("path"), "");
            from(text("path"), text("pattern"));
        }
        "Grep" => {
            from(text("path"), "");
            from(text("path"), text("glob"));
        }
        _ if mcp_name(name).is_some() => {
            for text in web::texts(input) {
                paths.extend(
                    candidates(&text)
                        .filter(|c| c.contains('/') || c.starts_with('~') || *c == "..")
                        .map(str::to_owned),
                );
            }
        }
        _ => {}
    }
    paths.sort();
    paths.dedup();
    paths
}

/// The parts of a pattern before its first wildcard, which name a real folder or file.
fn pattern_folder(pattern: &str) -> String {
    let plain: Vec<&str> = pattern
        .split('/')
        .take_while(|part| !part.contains(['*', '?', '[', '{', '\\']))
        .collect();
    match plain.as_slice() {
        [""] if pattern.starts_with('/') => "/".to_owned(),
        parts => parts.join("/"),
    }
}

/// The pieces of an argument that could be a path: the whole of it, and each word. A web
/// address is none; a `file:` one is its path.
fn candidates(text: &str) -> impl Iterator<Item = &str> {
    std::iter::once(text.trim())
        .chain(text.split(|c: char| c.is_whitespace() || "\"'`,;=()<>[]{}|&".contains(c)))
        .map(|piece| match piece.split_at_checked("file://".len()) {
            Some((scheme, path)) if scheme.eq_ignore_ascii_case("file://") => {
                path.strip_prefix("localhost").unwrap_or(path)
            }
            _ => piece,
        })
        .map(|piece| {
            let end = piece.trim_end_matches([':', '.', '!', '?']);
            // The dots of `..` are the path, not the end of a sentence.
            if end.is_empty() || end.ends_with('/') {
                piece
            } else {
                end
            }
        })
        .filter(|piece| !piece.is_empty() && !piece.contains("://"))
}

/// Whether a piece reads as a file's name and not as a plain word of a sentence: "credentials"
/// alone in the argument does, inside "rotate credentials" it does not.
fn names_a_file(piece: &str, whole: &str) -> bool {
    piece == whole.trim() || piece.contains(['.', '_', '/', '-', '~'])
}

/// Whether the result of an allowed call shows a file with a secret's name (R-13d): Read's own
/// path, or a file name Grep puts before its lines. Text that only mentions `.env` is not one.
pub fn shows_secret(policy: &RunPolicy, name: &str, input: &Value, result: &str) -> bool {
    match name {
        "Read" => input
            .get("file_path")
            .and_then(Value::as_str)
            .is_some_and(|path| policy.secret_as_written(path)),
        "Grep" => {
            let lines = input.get("output_mode").and_then(Value::as_str) == Some("content");
            result.lines().any(|line| {
                if lines {
                    grep_files(line).any(|file| policy.secret_as_written(file))
                } else {
                    policy.secret_as_written(line.split(':').next().unwrap_or_default())
                }
            })
        }
        _ => false,
    }
}

/// What may be the file before a line of Grep's: `name:12:text`, or `name-12-text` around a
/// match. Without a number, only a name with a dot or a slash: `credentials: x` may be a line of
/// the one file searched.
fn grep_files(line: &str) -> impl Iterator<Item = &str> {
    let numbered = |at: usize, end: char| {
        let rest = &line[at + 1..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0 && rest[digits..].starts_with(end)
    };
    let colon = line.find(':').unwrap_or(line.len());
    let first = &line[..colon];
    let named = first.contains(['.', '/']) || (colon < line.len() && numbered(colon, ':'));
    line.match_indices('-')
        .filter(move |(at, _)| *at < colon && numbered(*at, '-'))
        .map(|(at, _)| &line[..at])
        .chain(named.then_some(first))
}

/// The part of a pattern before its first wildcard.
fn literal_start(pattern: &str) -> &str {
    let end = pattern.find(['*', '?', '[', '\\']).unwrap_or(pattern.len());
    &pattern[..end]
}

fn parts_of(text: &str) -> Vec<String> {
    text.split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .map(fold)
        .collect()
}

/// Without case, as the Mac's disk compares names. By way of upper case, so letters that share
/// one (`ſ` and `s`) are equal too.
pub(super) fn fold(text: &str) -> String {
    text.to_uppercase().to_lowercase()
}

#[cfg(test)]
mod tests;
