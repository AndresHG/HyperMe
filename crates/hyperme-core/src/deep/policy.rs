//! What a deep run's agent may do: one function, [`decide`], answers every tool call, and
//! [`RunPolicy::denied_tools`] builds the command line's deny list from the same tables
//! (spec 507, R-13 to R-17a). The rule is read-only, and what is not known to read is refused
//! or asked. A builder of a looser policy writes another one, with its own spec; no flag here
//! loosens this one.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use percent_encoding::percent_decode_str;
use serde_json::Value;
use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization;

use super::web::{self, Carried, Outgoing, Own, Seen};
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
#[derive(Clone, Copy)]
pub struct ToolCall<'a> {
    /// The name as Claude Code gives it: `Read`, `mcp__<server>__<tool>`.
    pub name: &'a str,
    pub input: &'a Value,
    /// The real place of each path that [`paths`] names, with links resolved, `~` and relative
    /// paths taken as the agent takes them, and a part that does not exist kept as written.
    /// [`decide`] touches no disk; a path missing here is refused.
    pub real: &'a BTreeMap<String, PathBuf>,
}

/// The arguments may be private, so only the name shows (R-37).
impl std::fmt::Debug for ToolCall<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolCall")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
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
    /// [`SECRET_FILES`] and the project's own, as written.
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
            // What Claude Code's rules and `glob` would read differently, or what would guard
            // nothing below the folder, is refused.
            let name = pattern.trim_start_matches("**/").trim_end_matches('/');
            let odd = |c: char| c.is_control() || "()[]{},?!#\\~".contains(c);
            if name.trim() != name
                || name.contains("**")
                || name.contains(odd)
                || name
                    .split('/')
                    .any(|part| part.trim_matches(['*', '.', ' ']).is_empty())
            {
                return Err(PolicyError(format!(
                    "secret_patterns: {pattern:?} can't be used; write a file's name or the \
                     path below the project's folder, such as \"private/*.txt\""
                )));
            }
        }
        for server in servers.keys() {
            // Claude Code writes any other character in a server's name as `_`.
            if server.is_empty()
                || !server
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
                || server.contains("__")
                || server.ends_with('_')
            {
                return Err(PolicyError(format!(
                    "presets: write the server {server:?} as in the names of its tools, \
                     mcp__<server>__<tool>"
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
                .map(|pattern| {
                    let name = pattern.trim_start_matches("**/").trim_end_matches('/');
                    name.to_owned()
                })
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
        self.secret_files.iter().any(|secret| {
            let secret = parts_of(secret);
            parts
                .windows(secret.len())
                .any(|window| secret.iter().zip(window).all(|(s, part)| glob(s, part)))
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

    /// Patterns of file names below `base` (Glob's pattern, Grep's `glob`). None may climb or
    /// name a secret file. One that only could match it among all others (`**/*`, `*.p*`) is
    /// left to the agent's own deny list and to [`shows_secret`].
    fn patterns(&self, base: &str, pattern: &str) -> Result<(), Refusal> {
        let base = match self.inside(Path::new(base)) {
            Some(parts) => parts,
            None => parts_of(base),
        };
        let mut patterns = pieces(pattern).ok_or(Refusal::Unreadable)?;
        // None, or one that only leaves files out (`!a`), searches all the others.
        if patterns.is_empty() || pattern.contains('!') {
            patterns.push("**".to_owned());
        }
        for pattern in patterns {
            if !one_meaning(pattern.trim()) || pattern.trim().starts_with('~') {
                return Err(Refusal::Unreadable);
            }
            let parts = parts_of(&pattern);
            if parts.iter().any(|part| part == "..") {
                return Err(Refusal::OutsideFolders);
            }
            // A folder spelled with these is one nobody can look up, so a link could hide in it.
            let folders = &parts[..parts.len().saturating_sub(1)];
            if folders.iter().any(|part| part.contains(['?', '['])) {
                return Err(Refusal::Unreadable);
            }
            let whole: Vec<String> = base.iter().cloned().chain(parts).collect();
            if self.secret(&whole) || self.means_secret(&whole) {
                return Err(Refusal::SecretFile);
            }
        }
        Ok(())
    }

    /// Whether a listed tool may take these arguments unasked: each text is words, or one public
    /// web address. Not the spellings of a path are looked for, which have no end, but what
    /// cannot be one: no slash, no wildcard, no mark that a program expands, decodes or drops.
    /// Words may still name a file or a link of the project, so [`paths`] looks those up.
    fn plain(&self, input: &Value) -> bool {
        joined(input).is_some()
            && web::strings(input).iter().all(|text| {
                (web::public_https(text) && !text.contains('\\'))
                    || (only_words(text)
                        && !text.split_whitespace().any(|word| self.names_secret(word)))
            })
    }

    /// Whether a word is a secret file's name, with the marks of a sentence around it or not.
    fn names_secret(&self, word: &str) -> bool {
        word.split(|c: char| !(c.is_alphanumeric() || "._-".contains(c)))
            .any(|name| self.secret(&parts_of(name)))
    }

    /// Whether the parts of a pattern are another way to write a secret file.
    fn means_secret(&self, parts: &[String]) -> bool {
        let means = |secret: &str, part: &str| {
            let start = literal_start(part);
            glob(secret, part)
                // `*.env` and `*secrets*` name it as `.env` does.
                || both_match(secret, &part.replace('*', ""))
                || (start.len() > 1
                    && start.len() < part.len()
                    && literal_start(secret).starts_with(start))
        };
        self.secret_files.iter().any(|secret| {
            let secret = parts_of(secret);
            parts.windows(secret.len()).any(|window| {
                let last = secret.len() - 1;
                secret
                    .iter()
                    .zip(window)
                    .enumerate()
                    .all(|(at, (s, part))| {
                        // Below a secret's own folder (`.git/*`), what could match it means it.
                        means(s, part) || (at == last && last > 0 && both_match(s, part))
                    })
            })
        })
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
    let path_text = |key: &str| {
        text(key).and_then(|path| match path {
            Some(path) if !one_meaning(path) => Err(Refusal::Unreadable),
            path => Ok(path),
        })
    };
    // Below the folder as written, and as it really is: it may be a link to a secret's.
    let search = |base: &str, pattern: &str| {
        policy.patterns(base, pattern)?;
        match call.real.get(base) {
            Some(real) => policy.patterns(&real.to_string_lossy(), pattern),
            None => Ok(()),
        }
    };
    if let Some((server, tool)) = mcp_name(call.name) {
        return answer_mcp(call, policy, seen, server, tool);
    }
    match call.name {
        "Read" => {
            only(&["file_path", "offset", "limit", "pages", "allow_large"])?;
            path_text("file_path")?
                .filter(|path| !path.is_empty())
                .ok_or(Refusal::Unreadable)?;
        }
        "Glob" => {
            only(&["pattern", "path"])?;
            let base = path_text("path")?.unwrap_or_default();
            search(base, text("pattern")?.ok_or(Refusal::Unreadable)?)?;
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
            // Without line numbers a file's name cannot be told from its text (R-13d).
            if input.get("-n").is_some_and(|numbers| numbers != true) {
                return Err(Refusal::Unreadable);
            }
            let word = |kind: &str| kind.chars().all(|c| c.is_ascii_alphanumeric());
            if !text("type")?.is_none_or(word) {
                return Err(Refusal::Unreadable);
            }
            let base = path_text("path")?.unwrap_or_default();
            search(base, text("glob")?.unwrap_or_default())?;
        }
        "WebSearch" => {
            only(&["query", "allowed_domains", "blocked_domains"])?;
            text("query")?.ok_or(Refusal::Unreadable)?;
            web::check(&Outgoing::new(call.input)?, seen, Own::Nothing)?;
            return Ok(Decision::Allow);
        }
        "WebFetch" => {
            // `prompt` stays with the agent; only the address reaches the site (R-14a).
            only(&["url", "prompt", "offset"])?;
            let url = text("url")?.ok_or(Refusal::Unreadable)?;
            if !web::public_https(url) {
                return Err(Refusal::Address);
            }
            web::check_link(url, seen)?;
            return Ok(Decision::Allow);
        }
        "StructuredOutput" => return Ok(Decision::Allow),
        "AskUserQuestion" => return Ok(Decision::Ask(Ask::Question)),
        _ => return Err(Refusal::NotOffered),
    }
    for path in paths(policy, call.name, call.input) {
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
    let outgoing = Outgoing::new(call.input)?;
    // A preset's read asks its own service; any other tool may open files on this Mac.
    if !matches!(kind, Kind::PresetRead) {
        for text in web::texts(call.input) {
            if climbs(&text) || has_variable(&text) {
                return Err(Refusal::OutsideFolders);
            }
            if candidates(&text).any(|c| names_a_file(c, &text) && policy.secret_as_written(c)) {
                return Err(Refusal::SecretFile);
            }
        }
        for path in paths(policy, call.name, call.input) {
            policy.path(call, &path)?;
        }
    }
    if matches!(kind, Kind::Unknown) {
        if seen.full() {
            return Err(Refusal::TooMuchRead);
        }
        let carries = seen.carried(&outgoing, Own::Nothing);
        return Ok(Decision::Ask(Ask::UnknownTool { carries }));
    }
    let mut addresses = outgoing.addresses();
    let web = web::looks_like_web(call.name);
    if web {
        addresses.extend(web::address_fields(call.input));
    }
    if web || !addresses.is_empty() {
        if !addresses.iter().all(|address| web::public_https(address)) {
            return Err(Refusal::Address);
        }
        web::check(&outgoing, seen, Own::Nothing)?;
    } else if matches!(kind, Kind::Listed) {
        web::check(&outgoing, seen, Own::server(own_server(call.name)))?;
    } else {
        if seen.full() {
            return Err(Refusal::TooMuchRead);
        }
        if let Some(carried) = seen.carried(&outgoing, Own::mapped(own_server(call.name))) {
            return Err(Refusal::Carries(carried));
        }
    }
    // Last, so it takes nothing back: what the text names cannot be told for sure, and the user is
    // asked as for a tool nobody listed.
    if matches!(kind, Kind::Listed) && !policy.plain(call.input) {
        let carries = seen.carried(&outgoing, Own::Nothing);
        return Ok(Decision::Ask(Ask::UnknownTool { carries }));
    }
    Ok(Decision::Allow)
}

/// The server and tool of `mcp__<server>__<tool>`.
pub(super) fn mcp_name(name: &str) -> Option<(&str, &str)> {
    let (server, tool) = name.strip_prefix("mcp__")?.split_once("__")?;
    (!server.is_empty() && !tool.is_empty()).then_some((server, tool))
}

/// The server whose own text a call may carry back. None when the name can be split in two ways
/// (`mcp__a__b__c`), which may be two servers.
pub(super) fn own_server(name: &str) -> Option<&str> {
    mcp_name(name)
        .filter(|(_, tool)| !tool.contains("__") && !tool.starts_with('_'))
        .map(|(server, _)| server)
}

/// Whether a text is words and the marks of a sentence, each read one way only.
fn only_words(text: &str) -> bool {
    let mut before = ' ';
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        let after = rest.peek().copied().unwrap_or(' ');
        let fits = match c {
            // `node.js` and `1.5`, or the end of a sentence; not `.env` nor `..`.
            '.' => before.is_alphanumeric() && after != '.',
            '?' => before.is_alphanumeric() && after.is_whitespace() && text.contains(' '),
            '$' => after.is_ascii_digit(),
            '%' => !after.is_alphanumeric(),
            ' ' | '\n' | '\t' => true,
            c if c.is_ascii() => c.is_ascii_alphanumeric() || ",;:'\"!()-_+#&".contains(c),
            // A letter that is another one to a program that cleans text (`\u{ff45}`) is none.
            c => {
                "¿¡€£–—“”‘’".contains(c)
                    || (c.is_alphanumeric() && std::iter::once(c).nfkc().eq(std::iter::once(c)))
            }
        };
        if !fits {
            return false;
        }
        before = c;
    }
    true
}

/// How many texts of a call are tried together as one path.
const JOINED: usize = 16;

/// The paths that two or three texts of a call make together (`{"dir": ".git", "name": "config"}`), in
/// any order since a field's name tells nothing, and that a list makes as a whole. None when there
/// are too many to try.
fn joined(input: &Value) -> Option<Vec<String>> {
    fn walk(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::String(text) => out.push(text.clone()),
            Value::Array(items) => {
                let texts: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
                if texts.len() > 1 {
                    out.push(texts.join("/"));
                }
                items.iter().for_each(|item| walk(item, out));
            }
            Value::Object(fields) => fields.values().for_each(|item| walk(item, out)),
            _ => {}
        }
    }
    let mut parts = Vec::new();
    walk(input, &mut parts);
    let mut parts: Vec<String> = parts
        .iter()
        .flat_map(|part| web::texts(&Value::from(part.as_str())))
        .map(|part| match part.trim().trim_end_matches('/') {
            "" if part.contains('/') => "/".to_owned(),
            part => part.to_owned(),
        })
        // No name of a file or folder is as long as a text.
        .filter(|part| !part.is_empty() && part.len() <= LONGEST_PATH && !part.contains('\n'))
        .collect();
    parts.sort();
    parts.dedup();
    if parts.len() > JOINED {
        return None;
    }
    let mut paths = parts.clone();
    for (i, a) in parts.iter().enumerate() {
        for (j, b) in parts.iter().enumerate() {
            // What starts at the root is a path by itself.
            if i == j || b.starts_with('/') {
                continue;
            }
            paths.push(format!("{a}/{b}"));
            for (k, c) in parts.iter().enumerate() {
                if k != i && k != j && !c.starts_with('/') {
                    paths.push(format!("{a}/{b}/{c}"));
                }
            }
        }
    }
    Some(paths)
}

/// Whether every program reads a path the same way. What some take for an address, a variable, an
/// escape or a code of another character is no path that can be looked up, so it is refused.
fn one_meaning(path: &str) -> bool {
    let hidden = |c: char| c.is_control() || get_general_category(c) == GeneralCategory::Format;
    path.trim() == path
        && !path.contains("://")
        && !path.contains('\\')
        && !path.contains(hidden)
        && !path.starts_with('$')
        && !fold(path).starts_with("file:")
        && percent_decode_str(path).decode_utf8_lossy() == path
}

/// The paths a call names, as written: the caller finds the real place of each for
/// [`ToolCall::real`]. For a pattern, the folder it starts from.
pub fn paths(policy: &RunPolicy, name: &str, input: &Value) -> Vec<String> {
    let text = |key: &str| input.get(key).and_then(Value::as_str).unwrap_or_default();
    let mut paths = Vec::new();
    let mut from = |base: &str, pattern: &str| {
        paths.push(base.to_owned());
        // A pattern that cannot be read is refused before its paths are looked at.
        for piece in pieces(pattern).unwrap_or_default() {
            let start = pattern_folder(&piece);
            if start.starts_with('/') || base.is_empty() {
                paths.push(start);
            } else if !start.is_empty() {
                paths.push(format!("{base}/{start}"));
            }
        }
    };
    match name {
        "Read" => paths.push(text("file_path").to_owned()),
        "Glob" => {
            from(text("path"), text("pattern"));
        }
        "Grep" => {
            from(text("path"), text("glob"));
        }
        _ if mcp_name(name).is_some() => {
            for text in web::texts(input) {
                // The whole of it may be the name of a link, a line number after it or not.
                let whole = text.trim();
                paths.push(whole.to_owned());
                let alone = !whole.contains(char::is_whitespace);
                if !alone && !whole.contains("://") {
                    paths.extend(names_in(whole).into_iter().map(str::to_owned));
                    // Between quotes or after a colon, more than one word may be one name.
                    let stretches = whole.split(|c| "\"'`:()“”‘’".contains(c));
                    let stretches = stretches.map(str::trim).filter(|name| !name.is_empty());
                    paths.extend(stretches.map(str::to_owned));
                }
                paths.extend(
                    candidates(&text)
                        .filter(|c| {
                            alone || c.contains(['/', '.']) || c.starts_with('~') || *c == ".."
                        })
                        .map(str::to_owned),
                );
            }
            paths.extend(joined(input).unwrap_or_default());
            // A server may have been started in any of the project's folders.
            let others = policy.folders.iter().skip(1);
            let below: Vec<String> = others
                .flat_map(|folder| {
                    let relative = paths.iter().filter(|path| !path.starts_with(['/', '~']));
                    relative.map(move |path| format!("{}/{path}", folder.display()))
                })
                .collect();
            paths.extend(below);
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
        .take_while(|part| !part.contains(['*', '?', '[']))
        .collect();
    match plain.as_slice() {
        [""] if pattern.starts_with('/') => "/".to_owned(),
        parts => parts.join("/"),
    }
}

/// The plain patterns a pattern stands for: braces written out, then the whole and each piece
/// between spaces and commas, since Grep's `glob` may hold several. None for one HyperMe does
/// not read as the agent's search does.
fn pieces(pattern: &str) -> Option<Vec<String>> {
    // `@(..)` is `..` to some that match names. A folder may be called `(group)`.
    let other_kind = ["@(", "+(", "?(", "*(", "!("]
        .iter()
        .any(|mark| pattern.contains(mark));
    if pattern.contains('\\') || pattern.len() > 1_000 || other_kind {
        return None;
    }
    let mut left = vec![pattern.to_owned()];
    let mut plain = Vec::new();
    while let Some(pattern) = left.pop() {
        // The last `{` holds no other, so nested braces come out from the inside.
        let Some(open) = pattern.rfind('{') else {
            if pattern.contains('}') {
                return None;
            }
            plain.push(pattern);
            continue;
        };
        let close = open + pattern[open..].find('}')?;
        let choices = &pattern[open + 1..close];
        if choices.contains("..") && !choices.contains(',') {
            return None;
        }
        for choice in choices.split(',') {
            if left.len() + plain.len() > 256 {
                return None;
            }
            left.push(format!(
                "{}{choice}{}",
                &pattern[..open],
                &pattern[close + 1..]
            ));
        }
    }
    let mut pieces = Vec::new();
    for pattern in plain {
        // A set may not hold a slash, or the parts of the pattern would be cut wrongly, nor
        // start with `]`, which some read as its end and some as its first character.
        if pattern.split('/').any(|part| {
            let mut sets = part.split('[').skip(1);
            sets.any(|set| {
                !set.contains(']') || set.trim_start_matches(['!', '^']).starts_with(']')
            })
        }) {
            return None;
        }
        pieces.extend(
            pattern
                .split(|c: char| c.is_whitespace() || c == ',')
                .chain([pattern.as_str()])
                .map(|piece| piece.trim_start_matches('!').to_owned())
                .filter(|piece| piece.contains(|c: char| !c.is_whitespace() && c != ',')),
        );
    }
    pieces.sort();
    pieces.dedup();
    Some(pieces)
}

/// Whether some name matches both patterns. `*` is any run, `?` and a set any one character.
fn both_match(a: &str, b: &str) -> bool {
    fn tokens(pattern: &str) -> Vec<char> {
        let mut tokens = Vec::new();
        let mut set = false;
        for c in pattern.chars() {
            match c {
                ']' if set => set = false,
                _ if set => {}
                '[' => {
                    set = true;
                    tokens.push('?');
                }
                c => tokens.push(c),
            }
        }
        tokens
    }
    fn meet(a: &[char], b: &[char]) -> bool {
        match (a, b) {
            ([], rest) | (rest, []) => rest.iter().all(|c| *c == '*'),
            (['*', after @ ..], other) | (other, ['*', after @ ..]) => {
                (0..=other.len()).any(|skip| meet(after, &other[skip..]))
            }
            ([x, a @ ..], [y, b @ ..]) => (x == y || *x == '?' || *y == '?') && meet(a, b),
        }
    }
    let one_star = |tokens: Vec<char>| {
        let mut tokens = tokens;
        tokens.dedup_by(|x, y| *x == '*' && *y == '*');
        tokens
    };
    let (a, b) = (one_star(tokens(a)), one_star(tokens(b)));
    // Many stars would take long to try, and no real pattern has them.
    a.iter().chain(&b).filter(|c| **c == '*').count() > 5 || meet(&a, &b)
}

/// Whether a text holds a `..` that may be a whole part of a path, whatever stands around it.
/// `a..b` and `...` are none.
fn climbs(text: &str) -> bool {
    text.match_indices("..").any(|(at, dots)| {
        let after = text[at + dots.len()..].chars().next();
        !text[..at].ends_with('.')
            && !after.is_some_and(|c| c.is_alphanumeric() || "._".contains(c))
    })
}

/// Whether a text is `$HOME` or holds `$HOME/x`, a place nobody can look up here. `$5/month` is a
/// price.
fn has_variable(text: &str) -> bool {
    let alone = text.trim();
    text.match_indices('$').any(|(at, _)| {
        let name = &text[at + 1..];
        name.starts_with(|c: char| c.is_alphabetic() || "_{".contains(c))
            && name
                .split(char::is_whitespace)
                .next()
                .is_some_and(|word| word.contains('/') || word.len() + 1 == alone.len())
    })
}

/// The pieces of an argument that could be a path: the whole of it, each word, and what follows
/// a prefix (`path:/etc`, `@/etc`). A web address is none; a `file:` one is its path.
fn candidates(text: &str) -> impl Iterator<Item = &str> {
    std::iter::once(text.trim())
        .chain(text.split(|c: char| c.is_whitespace() || "\"'`,;=()<>[]{}|&".contains(c)))
        .map(|piece| match piece.split_at_checked("file:".len()) {
            Some((scheme, path)) if scheme.eq_ignore_ascii_case("file:") => {
                let path = path.strip_prefix("//").unwrap_or(path);
                path.strip_prefix("localhost").unwrap_or(path)
            }
            _ => piece,
        })
        // `vscode://file/etc/hosts`, `x:///etc/hosts`: a file on this Mac, to another program.
        .map(|piece| match piece.split_once("://") {
            Some((_, rest)) => ["file/", "localhost/", "/"]
                .iter()
                .find(|host| {
                    rest.get(..host.len())
                        .is_some_and(|start| start.eq_ignore_ascii_case(host))
                })
                .map_or(piece, |host| &rest[host.len() - 1..]),
            None => piece,
        })
        // A mark no one sees, which the tool may drop.
        .map(|piece| piece.trim_matches('\u{feff}'))
        .flat_map(|piece| {
            // An address is a path too, to a tool that joins it to a folder (`x://../.env`), but
            // whole.
            let address = piece.contains("://");
            let after = [":/", "@/", ":~", "@~"]
                .iter()
                .filter(|_| !address)
                .filter_map(|mark| piece.find(mark))
                .min()
                .map(|at| &piece[at + 1..])
                // `-f/etc/hosts`
                .or(piece
                    .strip_prefix('-')
                    .filter(|_| !piece.contains(char::is_whitespace))
                    .and_then(|_| Some(&piece[piece.find('/')?..])));
            std::iter::once(piece).chain(after)
        })
        .flat_map(|piece| {
            // `//example.com/a` in `https://example.com/a` starts at no disk's root.
            let address = piece.contains("://");
            let names = names_in(piece).into_iter();
            std::iter::once(piece).chain(names.filter(move |n| !address || !n.starts_with('/')))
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
        .filter(|piece| !piece.is_empty())
}

/// The longest path macOS takes, in bytes.
const LONGEST_PATH: usize = 1024;

/// The names in a piece where a tool may see a file: `server.pem:12`, `HEAD:.env`, `notes.md#L3`,
/// and `a:b/notes.md:12:5` in a folder with a mark in its own name. That is each stretch between
/// two marks, and those from one of the first three marks to one of the last three, so a long
/// text of marks takes little more room than its length.
fn names_in(piece: &str) -> Vec<&str> {
    let mark = |c: &char| {
        ":#?@!+*%\\\u{201c}\u{201d}\u{2018}\u{2019}".contains(*c)
            || c.is_control()
            || get_general_category(*c) == GeneralCategory::Format
    };
    let marks: Vec<(usize, char)> = piece.char_indices().filter(|(_, c)| mark(c)).collect();
    let starts = || std::iter::once(0).chain(marks.iter().map(|(at, c)| at + c.len_utf8()));
    let ends = || std::iter::once(piece.len()).chain(marks.iter().rev().map(|(at, _)| *at));
    let mut names: Vec<(usize, usize)> = starts()
        .zip(marks.iter().map(|(at, _)| *at).chain([piece.len()]))
        .collect();
    if piece.len() <= LONGEST_PATH {
        names.extend(
            starts()
                .take(4)
                .flat_map(|start| ends().take(4).map(move |end| (start, end))),
        );
    }
    let mut names: Vec<&str> = names
        .into_iter()
        .filter(|(start, end)| {
            // `c++/rust` names nothing at the disk's root; `x#/etc/hosts` may.
            let named = !piece[..*start].ends_with(['!', '+', '*', '%', '\\'])
                || !piece[*start..].starts_with('/');
            start < end && named
        })
        .map(|(start, end)| &piece[start..end])
        .collect();
    // `-f.env`, `-f.env:12`
    let options: Vec<&str> = std::iter::once(&piece)
        .chain(&names)
        .filter_map(|name| name.strip_prefix('-')?.get(1..))
        .filter(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
        .collect();
    names.extend(options);
    names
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
/// match.
fn grep_files(line: &str) -> impl Iterator<Item = &str> {
    let numbered = |at: usize, end: char| {
        let rest = &line[at + 1..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0 && rest[digits..].starts_with(end)
    };
    let colon = line.find(':').unwrap_or(line.len());
    line.match_indices('-')
        .filter(move |(at, _)| *at < colon && numbered(*at, '-'))
        .map(|(at, _)| &line[..at])
        .chain((colon < line.len() && numbered(colon, ':')).then(|| &line[..colon]))
}

/// The part of a pattern before its first wildcard.
fn literal_start(pattern: &str) -> &str {
    let end = pattern.find(['*', '?', '[']).unwrap_or(pattern.len());
    &pattern[..end]
}

fn parts_of(text: &str) -> Vec<String> {
    text.split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .map(fold)
        .collect()
}

/// Without case, and `ñ` in one form, as the Mac's disk compares names. By way of upper case, so
/// letters that share one (`ſ` and `s`) are equal too.
pub(super) fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let split: String = text.nfd().collect();
    split.to_uppercase().to_lowercase().nfd().collect()
}

#[cfg(test)]
mod properties;
#[cfg(test)]
mod tests;
