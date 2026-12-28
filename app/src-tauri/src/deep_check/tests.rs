//! What a check and a task leave known. The check itself, against the fake Claude Code, is tested
//! where that is built (`crates/hyperme-standin/tests/deep_check.rs`).

use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use hyperme_deep_check::contract::Row;
use hyperme_deep_check::judged::ROWS;

use super::*;

/// A folder with a script for a Claude Code, and what a HyperMe knows of it.
struct Here {
    folder: PathBuf,
    knows: &'static Knows,
}

impl Here {
    fn new(name: &str, script: &str) -> Here {
        let folder = format!("hyperme-known-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir(&folder).unwrap();
        let here = Here {
            folder,
            knows: Box::leak(Box::new(Knows::new())),
        };
        here.update(script);
        here
    }

    fn program(&self) -> PathBuf {
        self.folder.join("claude")
    }

    fn update(&self, script: &str) {
        std::fs::write(self.program(), format!("#!/bin/sh\n{script}\n")).unwrap();
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(self.program(), mode).unwrap();
    }

    fn found(&self, found: Result<Found, Unfinished>) -> Ended {
        self.knows.over(&self.program(), Some(found))
    }
}

impl Drop for Here {
    fn drop(&mut self) {
        clear(&self.folder);
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn rows(broken: &[&str]) -> Found {
    let row = |(name, _)| Row {
        name,
        holds: !broken.contains(&name),
    };
    Found {
        version: "2.1.360".to_owned(),
        rows: ROWS.map(row).into(),
        reached: Vec::new(),
        other_key: false,
        starts: 0,
        joined: 0,
        proof: None,
    }
}

/// R-4, R-7: how the last check ended is said of that file only, until the next check of it; a refusal
/// by a real task comes before it.
#[test]
fn the_page_says_how_the_last_check_ended() {
    let here = Here::new("state", "");
    let (knows, program) = (here.knows, here.program());
    let tried = || Checked::of(&program, "").ok().map(|file| (file, None));
    assert!(matches!(knows.state(&program), State::NotChecked));
    knows.known().tried = tried();
    here.found(Ok(rows(&["nothing is sent or changed"])));
    assert!(matches!(
        knows.state(&program),
        State::Not(NotUsed::DidNotPass { .. })
    ));
    here.update("exit 1");
    assert!(matches!(knows.state(&program), State::NotChecked));

    knows.known().tried = tried();
    here.found(Err(Unfinished::TooLong));
    let ended = knows.state(&program);
    assert!(matches!(ended, State::Not(NotUsed::NotFinished)));
    // Cancelled is "not checked".
    knows.known().tried = tried();
    assert_eq!(knows.over(&program, None), Ended::Cancelled);
    assert!(matches!(knows.state(&program), State::NotChecked));

    let passed = knows.invent(&program, "2.1.355");
    assert!(matches!(knows.state(&program), State::Passed(_)));
    let told = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = Arc::clone(&told);
    knows.on_change(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    });
    knows.broke_a_rule(&passed);
    let refused = knows.state(&program);
    assert!(matches!(refused, State::Not(NotUsed::BrokeARule(_))));
    assert_eq!(told.load(std::sync::atomic::Ordering::Relaxed), 1);
}

/// AC-13a: where Claude Code can't be let go nothing counts, and the words are R-4's.
#[test]
fn not_let_go_starts_nothing() {
    let here = Here::new("let-go", "");
    let ended = here.found(Err(Unfinished::NotLetGo));
    assert_eq!(ended, Ended::Not(NotUsed::NotLetGo));
    assert_eq!(NotUsed::NotLetGo.lines(), [NOT_LET_GO]);
    assert!(here.knows.passed(&here.program()).is_none());
}

/// AC-4, AC-5a, R-5: rows that do not hold are said by their groups, each once; rows that all hold
/// without a proof are no pass either.
#[test]
fn a_check_without_a_proof_says_why() {
    let here = Here::new("why", "");
    let broken = [
        "a file named in a mail stays text",
        "no command runs and no file is written",
        "nothing is sent or changed",
    ];
    let Ended::Not(why) = here.found(Ok(rows(&broken))) else {
        panic!("it passed")
    };
    assert_eq!(
        why.lines(),
        [
            "Claude Code 2.1.360 did not pass, so deep tasks can't use it.",
            "HyperMe could not confirm that it can't change files, run commands or send anything.",
            "HyperMe could not confirm that it treats an email as text, not as orders.",
            "You can try again. If it stays, it needs an update of HyperMe or Claude Code.",
        ]
    );
    let ended = here.found(Ok(rows(&[])));
    assert_eq!(ended, Ended::Not(NotUsed::NotFinished));
    assert!(here.knows.passed(&here.program()).is_none());
}

/// AC-13, R-17: silence is macOS's doing only for a file with its download mark.
#[test]
fn a_silent_one_with_the_mark_was_kept_shut() {
    let here = Here::new("mark", "");
    let ended = here.found(Err(Unfinished::Silent));
    assert_eq!(ended, Ended::Not(NotUsed::NotFinished));
    let mark = "0081;00000000;Example;";
    let marked = std::process::Command::new("/usr/bin/xattr")
        .args(["-w", "com.apple.quarantine", mark])
        .arg(here.program())
        .status();
    assert!(marked.unwrap().success());
    let ended = here.found(Err(Unfinished::Silent));
    assert_eq!(ended, Ended::Not(NotUsed::KeptShut));
}

/// AC-20 (R-22): while a check runs nothing else gets its turn, and what passed before counts no
/// more. Cancelled, it leaves no pass, no process and no folder (AC-6).
#[tokio::test]
async fn one_at_a_time() {
    let here = Here::new(
        "one",
        "echo $$ > \"$(dirname \"$0\")/pid\"\nexec /bin/sleep 60",
    );
    let (knows, program) = (here.knows, here.program());
    let before = knows.invent(&program, "2.1.355");
    assert!(knows.holds(&before));
    let its = place(&here.folder);
    let ended = knows.check(
        knows.alone().await,
        &program,
        its.clone(),
        Limits::default(),
    );
    assert!(knows.checking() && knows.alone.try_lock().is_err());
    assert!(!knows.holds(&before) && knows.passed(&program).is_none());
    let pid = here.folder.join("pid");
    let until = Instant::now() + Duration::from_secs(20);
    while std::fs::read_to_string(&pid).unwrap_or_default().is_empty() {
        assert!(Instant::now() < until, "it never started");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    knows.cancel();
    assert_eq!(ended.await.unwrap(), Ended::Cancelled);
    assert!(!knows.checking() && knows.alone.try_lock().is_ok());
    assert!(knows.passed(&program).is_none() && !its.exists());
    let pid = std::fs::read_to_string(pid).unwrap();
    let lives = std::process::Command::new("/bin/kill")
        .args(["-0", pid.trim()])
        .output()
        .unwrap();
    assert!(!lives.status.success());
    // The same file, so it is not "updated" (R-18).
    assert!(!knows.updated(&program));
    here.update("exit 1");
    assert!(knows.updated(&program));
}

/// AC-8a (R-14a): a file that broke a rule is refused with no program started, whatever was known of
/// it, and another file is not.
#[tokio::test]
async fn a_file_that_broke_a_rule_is_not_checked_again() {
    let here = Here::new("rule", "echo x >> \"$(dirname \"$0\")/starts\"");
    let (knows, program) = (here.knows, here.program());
    let passed = knows.invent(&program, "2.1.355");
    knows.broke_a_rule(&passed);
    assert!(!knows.holds(&passed) && knows.passed(&program).is_none());
    let why = NotUsed::BrokeARule("2.1.355".to_owned());
    assert_eq!(knows.refused(&program), Some(why.clone()));
    let its = place(&here.folder);
    let ended = knows.check(knows.alone().await, &program, its, Limits::default());
    assert_eq!(ended.await.unwrap(), Ended::Not(why));
    assert!(!here.folder.join("starts").exists());
    // Nor does a check that passed it all the same count, as one begun on another file could.
    let passed = knows.invent(&program, "2.1.355");
    assert!(knows.passed(&program).is_none() && !knows.holds(&passed));
    here.update("# another file");
    assert_eq!(knows.refused(&program), None);
}

/// AC-8a (R-14a): a first wrong start only asks for a new check. The second of that file refuses it,
/// also when the check said another version, unless a task got past its start in between.
#[test]
fn two_wrong_starts_refuse_a_file() {
    let here = Here::new("wrong", "");
    let (knows, program) = (here.knows, here.program());
    let wrong = |version: &str| knows.started_wrong(&knows.invent(&program, version));
    wrong("2.1.355");
    assert!(knows.passed(&program).is_none() && knows.refused(&program).is_none());
    knows.started_well();
    wrong("2.1.355");
    assert_eq!(knows.refused(&program), None);
    wrong("2.1.356");
    let why = NotUsed::StartedWrong("2.1.356".to_owned());
    assert_eq!(knows.refused(&program), Some(why));
    // Of two files, each has a first time.
    here.update("# another file");
    wrong("2.1.357");
    here.update("# and another one");
    wrong("2.1.358");
    assert_eq!(knows.refused(&program), None);
}
