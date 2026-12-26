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

use super::web::{self, Carried, Own, Seen};
use crate::outgoing;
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
/// Most come from shhgit's list (`NOTICE.md`), less the names that ordinary files have too
/// (`settings.py`, `database.yml`, `*.log`).
const SECRET_FILES: &[&str] = &[
    // Environments.
    ".env*",
    "*.env",
    "*.env.local",
    "*.env.production",
    "*.env.staging",
    "*.env.development",
    "*.env.test",
    "*.env.prod",
    "*.env.dev",
    "*.env.stage",
    "*.env.qa",
    "*.env.*.local",
    ".dev.vars*",
    // Keys and key stores.
    "*.pem",
    "*.key",
    "*.p8",
    "*.p12",
    "*.pfx",
    "*.pkcs12",
    "*.ppk",
    "*.jks",
    "*.keystore",
    "*.keychain",
    "*.keychain-db",
    "*.kdb",
    "*.kdbx",
    "*.psafe3",
    "*.ovpn",
    // SSH keys, `deploy_rsa` too.
    "id_rsa*",
    "id_dsa*",
    "id_ecdsa*",
    "id_ed25519*",
    "*_rsa",
    "*_dsa",
    "*_ecdsa",
    "*_ed25519",
    // Tools that keep a login in a file. `.git` holds its remotes' passwords in several.
    ".git",
    ".git-credentials",
    ".npmrc",
    ".yarnrc.yml",
    ".netrc",
    "_netrc",
    ".pypirc",
    ".pgpass",
    ".my.cnf",
    ".htpasswd",
    ".s3cfg",
    ".dockercfg",
    ".docker/config.json",
    ".kube/config",
    "kubeconfig*",
    ".mcp.json",
    ".config/gh/hosts.yml",
    ".databrickscfg",
    ".boto",
    "rclone.conf",
    // Infrastructure.
    "*.tfvars*",
    "*.tfstate*",
    ".terraformrc",
    ".vault-token",
    ".vault_pass*",
    // Said by the name.
    "credentials*",
    ".credentials*",
    "*-credentials",
    "*_credentials",
    "*credentials.json",
    "*credentials.yaml",
    "*credentials.yml",
    "*firebase-adminsdk*.json",
    "secrets*",
    "secret.txt",
    "secret.toml",
    "*secret*.json",
    "*secret*.yaml",
    "*secret*.yml",
    "service-account*.json",
    "service_account*.json",
    "token.json",
    "auth.json",
    "password*.txt",
    // Servers' logins, and what was typed in a shell.
    ".ftpconfig",
    "sftp-config.json",
    ".vscode/sftp.json",
    "filezilla.xml",
    "wp-config.php",
    ".*_history",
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
    /// Its server said, before the task was given, that this tool only reads (R-69).
    pub only_reads: bool,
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
    /// A tool that is no preset's read and that its server says only reads: only the user can tell. When its arguments
    /// carry something private, the card shows it and offers no way to allow it (R-24).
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
    /// Its server did not say that it only reads (R-70).
    Undeclared,
    SecretFile,
    OutsideFolders,
    TooManyAsks,
    Carries(Carried),
    /// A web address that is not a public `https` site.
    Address,
    /// It holds what the user would not see on the card: characters no one sees, or too much.
    Hidden,
    /// An earlier call has not answered yet, so its text cannot be compared.
    Waiting,
    /// More was read than HyperMe can compare: too much text, or a page or picture.
    TooMuchRead,
}

impl Refusal {
    /// What the agent is told and the running line shows.
    pub fn words(self) -> &'static str {
        match self {
            Refusal::NotOffered => "this tool is not part of a deep task",
            Refusal::Unreadable => "HyperMe can't read this call",
            Refusal::NeedsPreview | Refusal::Write => "a deep task only reads",
            Refusal::RunsThings => "a deep task never runs a program or a browser",
            Refusal::Unlisted => "HyperMe doesn't know this tool",
            Refusal::Undeclared => "it doesn't say that it only reads",
            Refusal::SecretFile => "this file may hold secrets",
            Refusal::OutsideFolders => "outside the project's folders",
            Refusal::TooManyAsks => "the run has asked too many times",
            Refusal::Carries(carried) => carried.words(),
            Refusal::Address => "not a public https address",
            Refusal::Hidden => "it holds characters that don't show, or too much to show",
            Refusal::Waiting => "an earlier call has not answered yet",
            Refusal::TooMuchRead => "the run has read more than can be checked against what leaves",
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
    /// [`SECRET_FILES`] and the project's own, as written.
    secret_files: Vec<String>,
}

impl RunPolicy {
    /// `folders` are real paths, links resolved. `servers` says which of the user's MCP servers
    /// is which preset.
    pub fn new(
        folders: Vec<PathBuf>,
        servers: BTreeMap<String, String>,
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
                    "{}: a deep task can't guard this folder",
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

    /// The project's folders, never none: the first is the one the agent starts in.
    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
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

    /// Whether the parts of a pattern are another way to write a secret file.
    fn means_secret(&self, parts: &[String]) -> bool {
        let means = |plain: bool, secret: &str, part: &str| {
            let start = literal_start(part);
            glob(secret, part)
                // `*.env` and `*secrets*` name it as `.env` does.
                || both_match(secret, &part.replace('*', ""))
                // The start of its name, when the rest may be its too (not `auth*.ts`).
                // `fold` may write one letter as two (`ñ`), where `both_match` would miss one.
                || ((!plain || !part.is_ascii() || both_match(secret, part))
                    && ((start.len() > 1
                        && start.len() < part.len()
                        && literal_start(secret).starts_with(start))
                        || (part.contains('*') && opens(part, literal_start(secret)))))
        };
        self.secret_files.iter().any(|written| {
            let secret = parts_of(written);
            parts.windows(secret.len()).any(|window| {
                let last = secret.len() - 1;
                secret
                    .iter()
                    .zip(window)
                    .enumerate()
                    .all(|(at, (s, part))| {
                        // Below a secret's own folder (`.git/*`), what could match it means it.
                        means(written.is_ascii(), s, part)
                            || (at == last && last > 0 && both_match(s, part))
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
    // Everything but the fields named is a count or a switch.
    let counts = |texts: &[&str]| {
        let plain = |value: &Value| match value {
            Value::Bool(_) | Value::Number(_) => true,
            Value::String(text) => {
                !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
            }
            _ => false,
        };
        let mut others = input
            .iter()
            .filter(|(key, _)| !texts.contains(&key.as_str()));
        if others.all(|(_, value)| plain(value)) {
            Ok(())
        } else {
            Err(Refusal::Unreadable)
        }
    };
    let path_text = |key: &str| {
        text(key).and_then(|path| match path {
            Some(path) if !one_meaning(path) => Err(Refusal::Unreadable),
            path => Ok(path),
        })
    };
    // Below the folder as written, and as it really is: it may be a link to a secret's. So may
    // the folder each pattern starts with.
    let search = |base: &str, pattern: &str| {
        policy.patterns(base, pattern)?;
        if let Some(real) = call.real.get(base) {
            policy.patterns(&real.to_string_lossy(), pattern)?;
        }
        for piece in pieces(pattern).unwrap_or_default() {
            let (start, rest) = pattern_start(&piece);
            let real = call.real.get(&below(base, &start));
            if let Some(real) = real.filter(|_| !rest.is_empty()) {
                policy.patterns(&real.to_string_lossy(), &rest)?;
            }
        }
        Ok(())
    };
    if let Some((server, tool)) = mcp_name(call.name) {
        return answer_mcp(call, policy, seen, server, tool);
    }
    match call.name {
        "Read" => {
            only(&["file_path", "offset", "limit", "pages", "allow_large"])?;
            counts(&["file_path", "pages"])?;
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
            counts(&["pattern", "path", "glob", "type", "output_mode"])?;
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
            // They leave too, and the card shows only words in a list.
            let words = |sites: &Value| {
                let sites = sites.as_array();
                sites.is_some_and(|sites| sites.iter().all(Value::is_string))
            };
            let sites = ["allowed_domains", "blocked_domains"].map(|key| input.get(key));
            if !sites.into_iter().flatten().all(words) {
                return Err(Refusal::Hidden);
            }
            web::check(&web::outgoing(call.input)?, seen, Own::Nothing)?;
            web::shows(call.input)?;
            return Ok(Decision::Allow);
        }
        "WebFetch" => {
            // `prompt` stays with the agent; only the address reaches the site (R-14a).
            only(&["url", "prompt", "offset"])?;
            counts(&["url", "prompt"])?;
            let url = text("url")?.ok_or(Refusal::Unreadable)?;
            if !web::public_https(url) {
                return Err(Refusal::Address);
            }
            web::check_link(url, seen)?;
            web::shows(&Value::from(url))?;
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
    let outgoing = web::outgoing(call.input)?;
    if matches!(kind, Kind::Unknown) {
        if !call.only_reads {
            return Err(Refusal::Undeclared);
        }
        // It may open files on this Mac, and only the user can say yes. Nothing here proves a text
        // harmless: what plainly names a secret or a place outside is refused before the card.
        for path in named(call.input) {
            policy.path(call, &path)?;
        }
        if seen.full() {
            return Err(Refusal::TooMuchRead);
        }
        outgoing.seen_whole()?;
        // A program can pass an address on as a site can (R-71).
        let carries = seen
            .carried(&outgoing, Own::Nothing)
            .or_else(|| seen.contact(&outgoing).then_some(Carried::Contact));
        return Ok(Decision::Ask(Ask::UnknownTool { carries }));
    }
    let addresses = outgoing.addresses();
    if web::looks_like_web(call.name) || !addresses.is_empty() {
        if !addresses.iter().all(|address| web::public_https(address)) {
            return Err(Refusal::Address);
        }
        web::check(&outgoing, seen, Own::Nothing)?;
    } else {
        if seen.full() {
            return Err(Refusal::TooMuchRead);
        }
        if let Some(carried) = seen.carried(&outgoing, Own::mapped(own_server(call.name))) {
            return Err(Refusal::Carries(carried));
        }
    }
    outgoing.seen_whole()?;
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
pub fn paths(name: &str, input: &Value) -> Vec<String> {
    let text = |key: &str| input.get(key).and_then(Value::as_str).unwrap_or_default();
    let mut paths = Vec::new();
    let mut from = |base: &str, pattern: &str| {
        paths.push(base.to_owned());
        // A pattern that cannot be read is refused before its paths are looked at.
        for piece in pieces(pattern).unwrap_or_default() {
            paths.push(below(base, &pattern_start(&piece).0));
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
        _ if mcp_name(name).is_some() => paths = named(input),
        _ => {}
    }
    paths.sort();
    paths.dedup();
    paths
}

/// The parts of a pattern before its first wildcard, which name a real folder or file, and the
/// rest.
fn pattern_start(pattern: &str) -> (String, String) {
    let parts: Vec<&str> = pattern.split('/').collect();
    let wild = |part: &&str| part.contains(['*', '?', '[']);
    let (start, rest) = parts.split_at(parts.iter().position(wild).unwrap_or(parts.len()));
    let start = match start {
        [""] => "/".to_owned(),
        start => start.join("/"),
    };
    (start, rest.join("/"))
}

/// The path that `start` names in the folder `base`.
fn below(base: &str, start: &str) -> String {
    if start.starts_with('/') || base.is_empty() {
        start.to_owned()
    } else if start.is_empty() {
        base.to_owned()
    } else {
        format!("{base}/{start}")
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
        // A list is cut at spaces, at commas or at both, and a name may hold either.
        let (space, comma) = (char::is_whitespace, |c| c == ',');
        pieces.extend(
            pattern
                .split(|c| space(c) || comma(c))
                .chain(pattern.split(space))
                .chain(pattern.split(comma).map(str::trim))
                .chain([pattern.as_str()])
                .map(|piece| piece.trim_start_matches('!').to_owned())
                .filter(|piece| piece.contains(|c: char| !space(c) && !comma(c))),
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

/// What a server's tool plainly names: each text as a whole, and each word of it that looks like a
/// path or a file's name. There are other spellings; the card shows them to the user.
fn named(input: &Value) -> Vec<String> {
    let mut named = Vec::new();
    for text in outgoing::texts(input) {
        let words = text
            .split(|c: char| c.is_whitespace() || "\"'`,;=()<>[]{}|".contains(c))
            .filter(|word| word.contains(['/', '.', '~']))
            .map(|word| match word.trim_end_matches([':', '.', '!', '?']) {
                // The dots of `..` are the path, not the end of a sentence.
                end if end.is_empty() || end.ends_with('/') => word,
                end => end,
            });
        named.extend(words.map(str::to_owned));
        named.push(text.trim().to_owned());
    }
    named.sort();
    named.dedup();
    named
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
                    // A name alone, or `name:12`; a folder's own name may hold a colon.
                    let counted = line.rsplit_once(':').map(|(file, _)| file);
                    [Some(line), counted, line.split(':').next()]
                        .into_iter()
                        .flatten()
                        .any(|file| policy.secret_as_written(file))
                }
            })
        }
        _ => false,
    }
}

/// What may be the file before a line of Grep's: `name:12:text`, or `name-12-text` around a
/// match. A folder's name may hold either sign: Finder's `12/24/2026` is `12:24:2026` on the disk.
/// So a `:12:` after a digit may end the name or stand in it, the first after anything else ends
/// it, and any `-12-` before that may be its end too. What follows is the file's text, dates and
/// times included. With one file searched the line has no name, and looks the same as one from a
/// folder `12:24 notes`: its text is read as a name, so a line about `.env:3:1` there ends the
/// run rather than a secret going unseen.
fn grep_files(line: &str) -> impl Iterator<Item = &str> {
    let numbered = |at: usize, end: &str| {
        let rest = &line[at + 1..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0 && rest[digits..].starts_with(end)
    };
    let last = line
        .match_indices(':')
        .find(|(at, sign)| {
            numbered(*at, sign) && !line[..*at].ends_with(|c: char| c.is_ascii_digit())
        })
        .map_or(line.len(), |(at, _)| at);
    line.match_indices([':', '-'])
        .take_while(move |(at, _)| *at <= last)
        .filter(move |(at, sign)| numbered(*at, sign))
        .map(|(at, _)| &line[..at])
}

/// The part of a pattern before its first wildcard.
fn literal_start(pattern: &str) -> &str {
    let end = pattern.find(['*', '?', '[']).unwrap_or(pattern.len());
    &pattern[..end]
}

/// Whether a pattern's part up to its first star may open a name that starts so: `[.]e*`, `?en*`.
/// One that writes fewer than two of its letters opens any name.
fn opens(part: &str, name: &str) -> bool {
    let mut left = part.split('*').next().unwrap_or_default();
    let (mut name, mut written) = (name.chars(), 0);
    while let Some(c) = left.chars().next() {
        let (one, rest) = match left.strip_prefix('[').and_then(|set| set.split_once(']')) {
            Some((set, rest)) if set.chars().count() == 1 => (set.chars().next(), rest),
            Some((_, rest)) => (None, rest),
            None => ((c != '?').then_some(c), &left[c.len_utf8()..]),
        };
        let real = name.next();
        if real.is_none() || one.is_some_and(|one| real != Some(one)) {
            return false;
        }
        written += u32::from(one.is_some());
        left = rest;
    }
    written > 1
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
