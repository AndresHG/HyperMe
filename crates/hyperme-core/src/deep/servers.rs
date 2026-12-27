//! The tool servers a project has configured (spec 507, R-61 to R-66): which of them a run may
//! take, what is left out and why, and the copy the agent is given. Pure: the files are read, the
//! card shown and the copy written elsewhere. Starting a server runs a program, so what is not
//! understood is left out.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::Private;
use super::web::looks_like_key;

/// Variables that change what a program loads or runs, or where from (R-64).
const LOADS: &[&str] = &[
    "PATH",
    "HOME",
    "SHELL",
    "ENV",
    "BASH_ENV",
    "ZDOTDIR",
    "CLASSPATH",
];

/// How whole families of them start, and end.
const LOADS_START: &[&str] = &[
    "DYLD_",
    "LD_",
    "NODE_",
    "NPM_",
    "YARN_",
    "BUN_",
    "DENO_",
    "COREPACK_",
    "PYTHON",
    "PIP_",
    "UV_",
    "RUBY",
    "GEM_",
    "BUNDLE_",
    "PERL",
    "JAVA_",
    "DOTNET_",
    "GIT_",
    "XDG_",
];
const LOADS_END: &[&str] = &["_OPTIONS", "_PROXY", "_CA_CERTS"];

/// Common ones of those families that load nothing.
const HARMLESS: &[&str] = &["NODE_ENV", "PYTHONUNBUFFERED"];

/// What the names of keys hold (R-64), and of some that are not: a server too many left out is safe.
/// `PASS` is in `PASSWORD`, `PASSWD` and `PASSPHRASE`.
const KEYS: &[&str] = &[
    "KEY",
    "TOKEN",
    "SECRET",
    "PASS",
    "PWD",
    "CREDENTIAL",
    "AUTH",
    "COOKIE",
    "SESSION",
    "JWT",
];

/// What the project configured. The order is that of the names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Servers {
    pub taken: Vec<Server>,
    /// By name, for the card. A name here may be any text at all.
    pub left: Vec<(Private<String>, Left)>,
}

/// A server a run may start once the user allows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub name: String,
    /// Its command or address: for the card and the copy, never for a log (AC-83).
    pub reach: Private<Reach>,
}

/// How a server is reached, with every variable filled in.
#[derive(Clone, PartialEq, Eq)]
pub enum Reach {
    Program {
        command: String,
        args: Vec<String>,
        env: BTreeMap<String, String>,
    },
    Address {
        /// `http` or `sse`.
        kind: String,
        url: String,
    },
}

impl std::fmt::Debug for Reach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("(private)")
    }
}

/// Why a server is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// The project's own settings turn it off (R-61).
    TurnedOff,
    /// A name that could be taken for another (R-63).
    Name,
    /// It needs a key or a sign-in, or its entry holds one.
    Key,
    /// A field, or a form of one, that HyperMe does not know.
    Unknown,
    /// It changes what programs load.
    Loads,
}

impl Left {
    /// For the card, after the server's name.
    pub fn words(self) -> &'static str {
        match self {
            Left::TurnedOff => "is turned off in the project",
            Left::Name => "has a name HyperMe can't use",
            Left::Key => "needs a key",
            Left::Unknown => "has a setting HyperMe doesn't know",
            Left::Loads => "changes what programs load",
        }
    }
}

/// A file of the project's that HyperMe cannot read whole, or that limits servers in a way it does not
/// follow: none of them is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreadable;

/// The servers of a project's `.mcp.json`. `settings` are the texts of its `.claude/settings.json` and
/// `.claude/settings.local.json`, of those that exist; `env` is the environment a run gets (R-10).
pub fn read(
    file: &str,
    settings: &[&str],
    env: &BTreeMap<String, String>,
) -> Result<Servers, Unreadable> {
    let file: Map<String, Value> = serde_json::from_str(file).map_err(|_| Unreadable)?;
    let empty = Map::new();
    let entries = match file.get("mcpServers") {
        None => &empty,
        Some(entries) => entries.as_object().ok_or(Unreadable)?,
    };
    let mut off = Vec::new();
    for text in settings {
        let settings: Map<String, Value> = serde_json::from_str(text).map_err(|_| Unreadable)?;
        // Lists by name, command or address, which a server under a name of the run's own would pass by.
        if ["allowedMcpServers", "deniedMcpServers"]
            .iter()
            .any(|list| settings.contains_key(*list))
        {
            return Err(Unreadable);
        }
        if let Some(names) = settings.get("disabledMcpjsonServers") {
            // Two spellings of one name are one name.
            for name in names.as_array().ok_or(Unreadable)? {
                off.push(loose(name.as_str().ok_or(Unreadable)?));
            }
        }
    }
    let mut servers = Servers {
        taken: Vec::new(),
        left: Vec::new(),
    };
    for (name, entry) in entries {
        let same = |other: &&String| other.eq_ignore_ascii_case(name);
        let reach = if off.contains(&loose(name)) {
            Err(Left::TurnedOff)
        } else if !plain_name(name) || entries.keys().filter(same).count() > 1 {
            Err(Left::Name)
        } else {
            reach(entry, env)
        };
        match reach {
            Ok(reach) => servers.taken.push(Server {
                name: name.clone(),
                reach: Private(reach),
            }),
            Err(why) => servers.left.push((Private(name.clone()), why)),
        }
    }
    Ok(servers)
}

/// The file the agent is given, with the servers the user allowed (R-62). `run` is new each time, so
/// that no name is one of the user's own servers or of the agent's (R-63).
pub fn copy(servers: &[Server], run: u32) -> Private<String> {
    let entries: Map<String, Value> = servers
        .iter()
        .map(|server| (server.name_in(run), server.entry()))
        .collect();
    Private(json!({ "mcpServers": entries }).to_string())
}

/// What a run is to know of the servers it was given: their names in it, with the host a call to
/// each reaches when that is not this Mac (R-69, R-71).
pub fn in_run(servers: &[Server], run: u32) -> BTreeMap<String, Option<Private<String>>> {
    servers
        .iter()
        .map(|server| (server.name_in(run), server.leaves_to()))
        .collect()
}

/// The name the project gave a server, from the one it has in a run. None for a name of another
/// shape, which is not a project's.
pub fn projects_name(in_run: &str) -> Option<&str> {
    let (run, name) = in_run.strip_prefix("project-")?.split_once('-')?;
    let figures = !run.is_empty() && run.bytes().all(|b| b.is_ascii_digit());
    (figures && !name.is_empty()).then_some(name)
}

impl Server {
    /// Its name in the run `run`.
    pub fn name_in(&self, run: u32) -> String {
        format!("project-{run}-{}", self.name)
    }

    /// The host it is at, when that is not this Mac.
    fn leaves_to(&self) -> Option<Private<String>> {
        let Reach::Address { url, .. } = &self.reach.0 else {
            return None;
        };
        let url = url::Url::parse(url).ok()?;
        let here = match url.host()? {
            url::Host::Domain(name) => name.trim_end_matches('.') == "localhost",
            url::Host::Ipv4(address) => address.is_loopback(),
            url::Host::Ipv6(address) => address.is_loopback(),
        };
        (!here).then(|| Private(url.host_str().unwrap_or_default().to_owned()))
    }

    /// All that a yes or a no is for (R-66): another text is another server. To be hashed before it
    /// is kept, since it holds the command.
    pub fn answered_for(&self) -> Private<String> {
        Private(json!([self.name, self.entry()]).to_string())
    }

    fn entry(&self) -> Value {
        match &self.reach.0 {
            Reach::Program { command, args, env } => {
                json!({"type": "stdio", "command": command, "args": args, "env": env})
            }
            Reach::Address { kind, url } => json!({"type": kind, "url": url}),
        }
    }
}

/// A name as it may be written in the settings.
fn loose(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// Letters and figures, with single `-` or `_` between them (R-63).
fn plain_name(name: &str) -> bool {
    name.split(['-', '_'])
        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn reach(entry: &Value, env: &BTreeMap<String, String>) -> Result<Reach, Left> {
    let entry = entry.as_object().ok_or(Left::Unknown)?;
    // Said as what they are, not as fields nobody knows.
    if ["headers", "oauth"]
        .iter()
        .any(|field| entry.contains_key(*field))
    {
        return Err(Left::Key);
    }
    let text = |value: &Value| filled(value.as_str().ok_or(Left::Unknown)?, env);
    let only = |fields: &[&str]| {
        let known = entry.keys().all(|field| fields.contains(&field.as_str()));
        known.then_some(()).ok_or(Left::Unknown)
    };
    let kind = match entry.get("type") {
        None => "stdio",
        Some(kind) => kind.as_str().ok_or(Left::Unknown)?,
    };
    match kind {
        "stdio" => {
            only(&["type", "command", "args", "env"])?;
            let command = text(entry.get("command").ok_or(Left::Unknown)?)?;
            if command.is_empty() {
                return Err(Left::Unknown);
            }
            let args = match entry.get("args") {
                None => Vec::new(),
                Some(args) => {
                    let args = args.as_array().ok_or(Left::Unknown)?;
                    args.iter().map(text).collect::<Result<_, _>>()?
                }
            };
            Ok(Reach::Program {
                command,
                args,
                env: variables(entry.get("env"), env)?,
            })
        }
        "http" | "sse" => {
            only(&["type", "url"])?;
            let url = text(entry.get("url").ok_or(Left::Unknown)?)?;
            let web = url::Url::parse(&url)
                .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host());
            // Only what reads the same to him and to every program: `\` ends a host for some, and a
            // letter of another script can look like a plain one.
            if !web || !url.bytes().all(|b| b.is_ascii_graphic() && b != b'\\') {
                return Err(Left::Unknown);
            }
            Ok(Reach::Address {
                kind: kind.to_owned(),
                url,
            })
        }
        _ => Err(Left::Unknown),
    }
}

/// The variables an entry sets for its program.
fn variables(
    set: Option<&Value>,
    env: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, Left> {
    let Some(set) = set else {
        return Ok(BTreeMap::new());
    };
    let mut variables = BTreeMap::new();
    for (name, value) in set.as_object().ok_or(Left::Unknown)? {
        let plain = name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !plain || name.is_empty() {
            return Err(Left::Unknown);
        }
        // `npm_config_` counts in any case.
        let upper = name.to_ascii_uppercase();
        let loads = LOADS.contains(&upper.as_str())
            || LOADS_START.iter().any(|start| upper.starts_with(start))
            || LOADS_END.iter().any(|end| upper.ends_with(end));
        if loads && !HARMLESS.contains(&name.as_str()) {
            return Err(Left::Loads);
        }
        if names_a_key(name) {
            return Err(Left::Key);
        }
        let value = filled(value.as_str().ok_or(Left::Unknown)?, env)?;
        variables.insert(name.clone(), value);
    }
    Ok(variables)
}

/// A text of an entry with the variables a run has filled in, and no key in it. Claude Code fills in
/// the copy again, so nothing may be left to fill (R-64).
fn filled(text: &str, env: &BTreeMap<String, String>) -> Result<String, Left> {
    let mut whole = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("${") {
        let (inside, after) = after.split_once('}').ok_or(Left::Key)?;
        // `${NAME:-other}`: a run that lacks NAME would get another server than the user's session.
        let name = inside.split_once(":-").map_or(inside, |(name, _)| name);
        whole.push_str(before);
        whole.push_str(env.get(name).ok_or(Left::Key)?);
        rest = after;
    }
    whole.push_str(rest);
    if whole.contains("${") || has_key(&whole) {
        return Err(Left::Key);
    }
    Ok(whole)
}

/// Whether a text holds what looks like a key: one its maker marks or a long random one, an address
/// with a password, or a value given to a name such as `--token`, `api_key=` or `"password":`.
fn has_key(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    // Anything may stand between the name and its value: quotes, spaces, the rest of the name.
    let given = KEYS.iter().any(|key| {
        upper
            .split_once(key)
            .is_some_and(|(_, after)| after.contains(['=', ':']))
    });
    // `scheme://user:password@host`, in any of the ways programs accept it.
    let signed_in = text
        .rsplit_once('@')
        .is_some_and(|(before, _)| before.contains(':'));
    given
        || signed_in
        || looks_like_key(text)
        || upper.contains("BEARER ")
        || (text.starts_with('-') && names_a_key(text))
}

fn names_a_key(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    KEYS.iter().any(|key| name.contains(key))
}

#[cfg(test)]
mod tests;
