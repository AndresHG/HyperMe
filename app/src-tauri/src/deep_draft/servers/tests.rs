//! Spec 507, R-61 to R-67, in the app: files, answers and the copy. Every project is invented.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::deep_draft::Told;
use crate::deep_draft::tests::project;

/// A home folder with the project `work/sample` in it, and a data folder beside them.
struct Mac(PathBuf);

impl Mac {
    fn new() -> Mac {
        static LAST: AtomicU32 = AtomicU32::new(0);
        let last = LAST.fetch_add(1, Ordering::Relaxed);
        let name = format!("hyperme-507-servers-{}-{last}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("home/work/sample/.claude")).unwrap();
        std::fs::create_dir(root.join("data")).unwrap();
        Mac(std::fs::canonicalize(root).unwrap())
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.at(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The project's `.mcp.json`, with a program for each name.
    fn has(&self, servers: &[(&str, &str)]) {
        let entry =
            |(name, command): &(&str, &str)| format!(r#""{name}": {{"command": "{command}"}}"#);
        let entries: Vec<String> = servers.iter().map(entry).collect();
        let text = format!(r#"{{"mcpServers": {{{}}}}}"#, entries.join(", "));
        self.write("home/work/sample/.mcp.json", &text);
    }

    fn read(&self, folder: &str) -> Found {
        let (home, data) = (self.at("home"), self.at("data"));
        Found::read(&self.at(folder), &home, &BTreeMap::new(), &data)
    }

    fn found(&self) -> Found {
        self.read("home/work/sample")
    }

    /// The names of what a run would start, and the titles and servers of the cards shown on the
    /// way, when the user says `said` to a card.
    async fn settled(
        &self,
        found: &Found,
        again: bool,
        said: Say,
    ) -> (Option<Vec<String>>, Vec<String>) {
        let shown = Mutex::new(Vec::new());
        let ask = |card: words::Asked| {
            let names: Vec<&str> = card.servers.iter().map(|line| line.name.as_str()).collect();
            shown.lock().unwrap().push(names.join(" "));
        };
        let (say, mut heard) = mpsc::channel(1);
        say.try_send(said).unwrap();
        let went = found
            .settle("Sample", again, &self.at("data"), &ask, &mut heard)
            .await;
        let names = went.map(|servers| servers.into_iter().map(|server| server.name).collect());
        (names, shown.into_inner().unwrap())
    }
}

impl Drop for Mac {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn says(reply: Reply) -> Say {
    Say::Answer {
        id: String::new(),
        reply,
    }
}

fn names(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(|name| (*name).to_owned()).collect())
}

/// AC-77, AC-79 (R-65 to R-67): the card shows until each server has an answer, then for one that is
/// new or changed only, and the start card says what starts.
#[tokio::test]
async fn an_answer_is_kept_for_each_server_as_it_was_shown() {
    let mac = Mac::new();
    mac.has(&[("notes", "notes"), ("wiki", "wiki")]);
    let found = mac.found();
    assert!(found.any() && found.line().is_none());
    let (allowed, shown) = mac.settled(&found, false, says(Reply::Allow)).await;
    assert_eq!(
        (allowed, shown),
        (names(&["notes", "wiki"]), vec!["notes wiki".to_owned()])
    );
    let found = mac.found();
    let line = "Also starts notes and wiki, which you allowed";
    assert_eq!(found.line().as_deref(), Some(line));
    let (allowed, shown) = mac.settled(&found, false, Say::Stop).await;
    assert_eq!((allowed, shown), (names(&["notes", "wiki"]), vec![]));

    // Another command: that one alone, and a no leaves out that one alone.
    mac.has(&[("notes", "notes"), ("wiki", "other")]);
    let found = mac.found();
    assert_eq!(found.line(), None);
    let (allowed, shown) = mac.settled(&found, false, says(Reply::Refuse)).await;
    assert_eq!(
        (allowed, shown),
        (names(&["notes"]), vec!["wiki".to_owned()])
    );
    let line = "Also starts notes, which you allowed";
    assert_eq!(mac.found().line().as_deref(), Some(line));
    // What it was before has no answer any more either.
    mac.has(&[("notes", "notes"), ("wiki", "wiki")]);
    assert_eq!(mac.found().line(), None);
}

/// AC-77 (R-65, R-67): Esc starts nothing and keeps no answer, on the first card and on the one that
/// ⌘K brings back; there a new answer is for all of them.
#[tokio::test]
async fn esc_changes_no_answer() {
    let mac = Mac::new();
    mac.has(&[("notes", "notes"), ("wiki", "wiki")]);
    let (went, shown) = mac.settled(&mac.found(), false, Say::Stop).await;
    assert_eq!((went, shown.len()), (None, 1));
    assert_eq!(mac.found().line(), None);
    mac.settled(&mac.found(), false, says(Reply::Allow)).await;
    let before = mac.found();
    let (went, shown) = mac.settled(&before, true, Say::Stop).await;
    assert_eq!((went, shown), (None, vec!["notes wiki".to_owned()]));
    assert_eq!(mac.found(), before);
    let (went, _) = mac.settled(&before, true, says(Reply::Refuse)).await;
    assert_eq!(went, names(&[]));
    let line = "Without its tool servers, as you chose";
    assert_eq!(mac.found().line().as_deref(), Some(line));
}

/// AC-78 (R-62): what starts is what was shown, whatever the file says by then.
#[tokio::test]
async fn a_file_changed_after_the_card_changes_nothing() {
    let mac = Mac::new();
    mac.has(&[("notes", "shown")]);
    let found = mac.found();
    mac.has(&[("notes", "changed")]);
    let (say, mut heard) = mpsc::channel(1);
    say.try_send(says(Reply::Allow)).unwrap();
    let data = mac.at("data");
    let allowed = found.settle("Sample", false, &data, &|_| {}, &mut heard);
    let file = RunFile::new(&allowed.await.unwrap(), &data).unwrap();
    let on_disk = file.write().unwrap();
    let text = std::fs::read_to_string(&file.path).unwrap();
    assert!(text.contains("shown") && !text.contains("changed"));
    drop(on_disk);
    assert!(!file.path.exists());
    // The yes was for the one shown.
    assert_eq!(mac.found().line(), None);
}

/// AC-83 (R-62, R-66): no name, command or folder is in the answers' file, the servers' own is only
/// the user's, and what a crash left goes.
#[tokio::test]
async fn nothing_of_a_server_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let mac = Mac::new();
    mac.has(&[("notes", "a-command")]);
    let found = mac.found();
    mac.settled(&found, false, says(Reply::Allow)).await;
    let kept = std::fs::read_to_string(mac.at("data").join(ANSWERS)).unwrap();
    for word in ["notes", "a-command", "sample"] {
        assert!(!kept.contains(word), "{word}");
    }
    let (data, found) = (mac.at("data"), mac.found());
    let file = RunFile::new(found.taken(), &data).unwrap();
    let other = RunFile::new(found.taken(), &data).unwrap();
    assert_ne!(file.in_run, other.in_run, "another name each run");
    // A link left there is not followed.
    std::os::unix::fs::symlink(mac.at("elsewhere"), &file.path).unwrap();
    std::mem::forget(file.write().unwrap());
    assert!(!mac.at("elsewhere").exists());
    let mode = std::fs::metadata(&file.path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    clear(&data);
    assert!(!file.path.exists());
    assert!(RunFile::new(&[], &data).is_none());
}

/// AC-80 (R-61): a server turned off anywhere from the project's folder up to the root of its
/// repository is left out, the main checkout of a worktree included, and nothing above is read.
#[test]
fn a_server_turned_off_in_the_repository_is_left_out() {
    let off = r#"{"disabledMcpjsonServers": ["notes"]}"#;
    let sample = "home/work/sample";
    for (settings, git, any) in [
        ("home/work/sample/.claude/settings.json", None, false),
        ("home/work/sample/.claude/settings.local.json", None, false),
        // No repository: only the folder's own.
        ("home/work/.claude/settings.json", None, true),
        (
            "home/work/.claude/settings.local.json",
            Some("home/work/.git"),
            false,
        ),
        (
            "home/work/.claude/settings.json",
            Some("home/work/sample/.git"),
            true,
        ),
        // The user's own, which stays closed even when it could not be read.
        ("home/.claude/settings.json", Some("home/.git"), true),
    ] {
        let mac = Mac::new();
        mac.has(&[("notes", "notes")]);
        mac.write(settings, off);
        if let Some(git) = git {
            std::fs::create_dir_all(mac.at(git)).unwrap();
        }
        assert_eq!(mac.read(sample).any(), any, "{settings} {git:?}");
    }
    let mac = Mac::new();
    mac.has(&[("notes", "notes")]);
    std::fs::create_dir_all(mac.at("home/main/.git/worktrees/sample")).unwrap();
    let git = format!(
        "gitdir: {}\n",
        mac.at("home/main/.git/worktrees/sample").display()
    );
    mac.write("home/work/sample/.git", &git);
    assert!(mac.found().any());
    mac.write("home/main/.claude/settings.local.json", off);
    assert!(!mac.found().any());
}

/// R-38: the home folder is known by any of its names, and no `.git` file of a project leads HyperMe
/// to the user's own settings.
#[test]
fn the_users_own_settings_stay_closed() {
    let mac = Mac::new();
    let home = mac.at("home");
    // The second name macOS gives every folder of the user's.
    let other = Path::new("/System/Volumes/Data").join(home.strip_prefix("/").unwrap());
    assert!(within(&home.join("work"), &other) && within(&other, &home));
    assert!(!within(&home, &mac.at("home/work")));
    mac.has(&[("notes", "notes")]);
    mac.write(
        "home/.claude/settings.json",
        r#"{"disabledMcpjsonServers": ["notes"]}"#,
    );
    for place in [".git/worktrees/x", "work/worktrees/x"] {
        std::fs::create_dir_all(home.join(place)).unwrap();
        for home in [&home, &other] {
            let git = format!("gitdir: {}\n", home.join(place).display());
            mac.write("home/work/sample/.git", &git);
            assert!(mac.found().any(), "{git}");
        }
    }
}

/// AC-77 (R-65, R-66): the start card tells of the chosen project's servers, and a yes is for the
/// folder it was given in.
#[tokio::test]
async fn an_answer_is_for_the_chosen_project_alone() {
    let mac = Mac::new();
    mac.has(&[("notes", "notes")]);
    let entry = r#"{"mcpServers": {"notes": {"command": "notes"}}}"#;
    mac.write("home/work/two/.mcp.json", entry);
    mac.settled(&mac.found(), false, says(Reply::Allow)).await;
    let (first, second) = (mac.found(), mac.read("home/work/two"));
    assert!(first.line().is_some() && second.line().is_none());
    assert!(first.is_of(&mac.at("home/work/sample")) && !first.is_of(&mac.at("home/work/two")));
    let mut told = Told {
        projects: vec![project(), project()],
        chosen: 0,
        asked: hyperme_core::deep::claude::SignIn::Plan,
        sign_in: hyperme_core::deep::claude::SignIn::Plan,
        servers: vec![first, second],
    };
    let line = "Also starts notes, which you allowed".to_owned();
    assert!(told.view().lines.contains(&line));
    told.pick(2);
    let view = told.view();
    assert!(!view.lines.contains(&line) && view.more.is_some());
}

/// AC-80 (R-61, R-38): a file that can't be read as the project's own means no servers, and the start
/// card says so; no file means nothing to say.
#[test]
fn a_file_that_is_not_the_projects_own_is_not_read() {
    let unreadable = |mac: &Mac| {
        let found = mac.found();
        !found.any() && found.line().as_deref() == Some(words::UNREADABLE)
    };
    assert_eq!(Mac::new().found().line(), None);
    let linked = |path: &str| {
        let mac = Mac::new();
        mac.has(&[("notes", "notes")]);
        mac.write("home/private.json", "{}");
        let path = mac.at("home/work/sample").join(path);
        let _ = std::fs::remove_file(&path);
        std::os::unix::fs::symlink(mac.at("home/private.json"), path).unwrap();
        mac
    };
    assert!(unreadable(&linked(".mcp.json")));
    assert!(unreadable(&linked(".claude/settings.json")));
    let mac = Mac::new();
    mac.has(&[("notes", "notes")]);
    std::fs::create_dir(mac.at("home/work/sample/.claude/settings.local.json")).unwrap();
    assert!(unreadable(&mac));
    let mac = Mac::new();
    mac.write(
        "home/work/sample/.mcp.json",
        &" ".repeat(MOST_BYTES as usize + 1),
    );
    assert!(unreadable(&mac));
    // The home folder as a project: its settings are the user's own.
    let mac = Mac::new();
    mac.write(
        "home/.mcp.json",
        r#"{"mcpServers": {"notes": {"command": "notes"}}}"#,
    );
    assert!(!mac.read("home").any());
}

/// R-66: answers that can't be read are none, and those of another project stay.
#[tokio::test]
async fn a_broken_answers_file_asks_again() {
    let mac = Mac::new();
    mac.has(&[("notes", "notes")]);
    mac.write(
        "home/work/two/.mcp.json",
        r#"{"mcpServers": {"notes": {"command": "notes"}}}"#,
    );
    for folder in ["home/work/sample", "home/work/two"] {
        mac.settled(&mac.read(folder), false, says(Reply::Allow))
            .await;
    }
    assert!(mac.found().line().is_some() && mac.read("home/work/two").line().is_some());
    mac.write(&format!("data/{ANSWERS}"), "{oops");
    assert!(mac.found().line().is_none());
}
