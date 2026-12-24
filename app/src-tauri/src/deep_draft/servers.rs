//! The tool servers a project has configured, in the app (spec 507, R-61 to R-67): its files are
//! read when the start card is drawn, the user's answers are kept, and the copy a run gets lives
//! only until its servers have started. Which servers a run may take is
//! [`hyperme_core::deep::servers`]'s to say, and the card's words [`words`]'s.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use hyperme_core::deep::Private;
use hyperme_core::deep::asks::{CARD_LIMIT, Reply};
use hyperme_core::deep::servers::{self, Server, Servers, Unreadable};
use hyperme_core::mail::deep::servers as words;
use hyperme_platform::agent::Say;
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

/// In HyperMe's data folder: the answers, by hashes alone, and the file a run is given.
const ANSWERS: &str = "deep-servers-answers.json";
const COPY: &str = "deep-servers.json";

/// More than any project's settings hold.
const MOST_BYTES: u64 = 256 * 1024;

/// What the start card knows of a project's servers. Nothing is read again before the run (R-62).
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    servers: Result<Servers, Unreadable>,
    /// The project's first folder and each server as it was read, hashed.
    folder: String,
    answers: BTreeMap<String, bool>,
}

impl Found {
    /// Reads the settings of the project whose first folder is `folder`. `env` is the environment a
    /// run gets, `data` HyperMe's data folder.
    pub fn read(folder: &Path, home: &Path, env: &BTreeMap<String, String>, data: &Path) -> Found {
        let real = std::fs::canonicalize(folder);
        let real = real.unwrap_or_else(|_| folder.to_owned());
        let home = std::fs::canonicalize(home).unwrap_or_else(|_| home.to_owned());
        let folder = hash(real.as_os_str().as_encoded_bytes());
        Found {
            servers: configured(&real, &home, env),
            answers: answers(data).remove(&folder).unwrap_or_default(),
            folder,
        }
    }

    /// `folder`, with its links resolved, is still the one that was read.
    pub fn is_of(&self, folder: &Path) -> bool {
        self.folder == hash(folder.as_os_str().as_encoded_bytes())
    }

    fn taken(&self) -> &[Server] {
        self.servers.as_ref().map_or(&[][..], |found| &found.taken)
    }

    fn answer(&self, server: &Server) -> Option<bool> {
        self.answers.get(&answered_for(server)).copied()
    }

    /// There are servers a run may take, so ⌘K shows their card again (R-67).
    pub fn any(&self) -> bool {
        !self.taken().is_empty()
    }

    /// The start card's line. None when Enter leads to the servers' own card, and for a project that
    /// has none.
    pub fn line(&self) -> Option<String> {
        let Ok(found) = &self.servers else {
            return Some(words::UNREADABLE.to_owned());
        };
        if found.taken.is_empty() {
            return words::none(&found.left);
        }
        let answers = found.taken.iter().map(|server| self.answer(server));
        let answers: Vec<bool> = answers.collect::<Option<_>>()?;
        let allowed = found.taken.iter().zip(answers);
        let allowed: Vec<&Server> = allowed.filter(|(_, yes)| *yes).map(|(s, _)| s).collect();
        Some(words::later(&allowed))
    }

    /// The servers this run starts, once each has an answer: the card is `ask`ed for those with
    /// none, or for all of them with `again`. None when the user cancelled, or let it wait too long.
    pub async fn settle(
        &self,
        project: &str,
        again: bool,
        data: &Path,
        ask: &(dyn Fn(words::Asked) + Sync),
        heard: &mut mpsc::Receiver<Say>,
    ) -> Option<Vec<Server>> {
        let taken = self.taken();
        let new = |server: &&Server| again || self.answer(server).is_none();
        let new: Vec<&Server> = taken.iter().filter(new).collect();
        let mut yes = false;
        if !new.is_empty() {
            let left = self.servers.as_ref().map_or(&[][..], |found| &found.left);
            ask(words::asked(project, &new, left, new.len() < taken.len()));
            yes = match tokio::time::timeout(CARD_LIMIT, heard.recv()).await {
                Ok(Some(Say::Answer { reply, .. })) => reply == Reply::Allow,
                _ => return None,
            };
        }
        let answers: BTreeMap<String, bool> = taken
            .iter()
            .map(|server| {
                let asked = new.iter().any(|new| *new == server);
                let answer = if asked {
                    yes
                } else {
                    self.answer(server) == Some(true)
                };
                (answered_for(server), answer)
            })
            .collect();
        if !new.is_empty()
            && let Err(error) = keep(data, &self.folder, &answers)
        {
            // Asked again the next time.
            tracing::warn!("deep task: the answer was not kept, {}", error.kind());
        }
        let allowed = taken.iter().filter(|s| answers[&answered_for(s)]);
        Some(allowed.cloned().collect())
    }
}

/// A server as it was shown (R-66). SHA-256, since who can change the project writes what is hashed.
fn answered_for(server: &Server) -> String {
    hash(server.answered_for().0.as_bytes())
}

fn hash(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

type Answers = BTreeMap<String, BTreeMap<String, bool>>;

/// Every project's. A file that can't be read is no answer: the card shows again.
fn answers(data: &Path) -> Answers {
    let text = std::fs::read(data.join(ANSWERS)).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or_default()
}

fn keep(data: &Path, folder: &str, of_project: &BTreeMap<String, bool>) -> io::Result<()> {
    let mut all = answers(data);
    all.insert(folder.to_owned(), of_project.clone());
    let text = serde_json::to_string(&all)?;
    hyperme_platform::whole_file::write_atomically(&data.join(ANSWERS), &text)
}

/// The servers of a project's own files (R-61). `folder` and `home` have their links resolved.
fn configured(
    folder: &Path,
    home: &Path,
    env: &BTreeMap<String, String>,
) -> Result<Servers, Unreadable> {
    let file = own(folder, ".mcp.json")?;
    let Some(file) = file else {
        return servers::read("{}", &[], env);
    };
    // Its settings would be the user's own, which HyperMe never opens (R-38).
    if within(home, folder) {
        return Err(Unreadable);
    }
    let mut settings = Vec::new();
    for folder in projects_own(folder, home)? {
        for name in [".claude/settings.json", ".claude/settings.local.json"] {
            settings.extend(own(&folder, name)?);
        }
    }
    let settings: Vec<&str> = settings.iter().map(String::as_str).collect();
    servers::read(&file, &settings, env)
}

/// The folders of a project whose files are the project's to write: its own and each one above it up
/// to the root of its repository, with the main checkout's root for a linked worktree. Its settings
/// may be in any: more than Claude Code may read, since a server turned off in one is left out.
/// `folder` and `home` have their links resolved.
pub fn projects_own(folder: &Path, home: &Path) -> Result<Vec<PathBuf>, Unreadable> {
    let above = folder.ancestors().take_while(|above| !within(home, above));
    let above: Vec<&Path> = above.collect();
    // The outermost one: a submodule's repository is in another's.
    let root = above.iter().rposition(|above| above.join(".git").exists());
    let Some(root) = root else {
        return Ok(vec![folder.to_owned()]);
    };
    let mut folders: Vec<PathBuf> = above[..=root].iter().map(|p| (*p).to_owned()).collect();
    for above in &above[..=root] {
        if !above.join(".git").is_file() {
            continue;
        }
        let text = own(above, ".git")?.ok_or(Unreadable)?;
        let place = text.strip_prefix("gitdir:").ok_or(Unreadable)?.trim();
        let place = std::fs::canonicalize(above.join(place)).map_err(|_| Unreadable)?;
        // `main/.git/worktrees/name`. Any other, a submodule's too, has no other checkout.
        let mut parts = place.ancestors().skip(1);
        if let (Some(worktrees), Some(git)) = (parts.next(), parts.next())
            && worktrees.ends_with("worktrees")
            && git.ends_with(".git")
            && let Some(main) = git.parent().filter(|main| !within(home, main))
        {
            folders.push(main.to_owned());
        }
    }
    Ok(folders)
}

/// `path` is `folder` or in it, whatever they are called: macOS has a second name for the home folder
/// (`/System/Volumes/Data/Users/..`), which no link leads to.
pub fn within(path: &Path, folder: &Path) -> bool {
    let id = |path: &Path| std::fs::metadata(path).map(|of| (of.dev(), of.ino())).ok();
    let is = id(folder);
    path.ancestors()
        .any(|above| above == folder || (is.is_some() && id(above) == is))
}

/// The text of a file of `folder`'s own; None when there is none. A link, which could lead to a
/// private file, and anything else that is not a plain file make the project's settings unreadable.
fn own(folder: &Path, name: &str) -> Result<Option<String>, Unreadable> {
    let path = folder.join(name);
    let kind = match std::fs::symlink_metadata(&path) {
        Ok(kind) => kind,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Unreadable),
    };
    let real = std::fs::canonicalize(&path).map_err(|_| Unreadable)?;
    if !kind.is_file() || real != path || kind.len() > MOST_BYTES {
        return Err(Unreadable);
    }
    let mut text = String::new();
    let file = std::fs::File::open(&path).map_err(|_| Unreadable)?;
    // Still that one, and not a link put there since.
    let opened = file.metadata().map_err(|_| Unreadable)?;
    if (opened.dev(), opened.ino()) != (kind.dev(), kind.ino()) {
        return Err(Unreadable);
    }
    let read = file.take(MOST_BYTES + 1).read_to_string(&mut text);
    match read {
        Ok(length) if length as u64 <= MOST_BYTES => Ok(Some(text)),
        _ => Err(Unreadable),
    }
}

/// The file a run is given, with the servers the user allowed (R-62).
pub struct RunFile {
    pub path: PathBuf,
    /// The names in the run, with the host a call to each leaves to.
    pub in_run: BTreeMap<String, Option<Private<String>>>,
    text: Private<String>,
}

impl RunFile {
    /// None when there is nothing to start.
    pub fn new(allowed: &[Server], data: &Path) -> Option<RunFile> {
        use std::hash::{BuildHasher, Hasher};
        if allowed.is_empty() {
            return None;
        }
        // Another number each run (R-63).
        let run = std::hash::RandomState::new().build_hasher().finish() as u32;
        Some(RunFile {
            path: data.join(COPY),
            in_run: servers::in_run(allowed, run),
            text: servers::copy(allowed, run),
        })
    }

    /// Only one run at a time has the file: the caller holds the one run's lock.
    pub fn write(&self) -> io::Result<OnDisk> {
        use std::os::unix::fs::OpenOptionsExt;
        remove(&self.path)?;
        let mut open = std::fs::OpenOptions::new();
        let mut file = open
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&self.path)?;
        let on_disk = OnDisk(self.path.clone());
        file.write_all(self.text.0.as_bytes())?;
        Ok(on_disk)
    }
}

/// The file goes with this: once the servers have started, or however the run ends.
pub struct OnDisk(PathBuf);

impl Drop for OnDisk {
    fn drop(&mut self) {
        if let Err(error) = remove(&self.0) {
            tracing::warn!(
                "deep task: the servers' file is still there, {}",
                error.kind()
            );
        }
    }
}

/// At launch, after a crash, and at the end of HyperMe.
pub fn clear(data: &Path) {
    let _ = remove(&data.join(COPY));
}

fn remove(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
