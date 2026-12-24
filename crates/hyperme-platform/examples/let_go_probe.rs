//! Spec 507, AC-88: the real runner's start, inside an app that holds the microphone and
//! Accessibility permissions. `rig/probe/run-children.sh` puts this file in that app, and again,
//! under a version number, in the agent's place.
//!
//!   run WAY DIR AGENT PROGRAM ARG...   start PROGRAM the given WAY, say how it went in DIR
//!   agent PROGRAM ARG...               start PROGRAM and wait, as an agent starts a server
//!   read FILE ANSWER                   read FILE, as an agent reads a project
//!
//! WAY is `let-go`, the runner's own start, or `plain`, the ordinary one it is compared with;
//! with `-agent`, AGENT stands between the two. It asks macOS for nothing itself, and every
//! program it is given refuses any machine but a hosted one (rig/probe/guard.sh).

#[cfg(target_os = "macos")]
mod probe {
    use std::os::unix::process::CommandExt as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitCode};
    use std::time::{Duration, Instant};

    /// A program that waits on a permission prompt hangs: it is ended after this long.
    const LIMIT: Duration = Duration::from_secs(20);

    #[link(name = "ApplicationServices", kind = "framework")]
    #[allow(unsafe_code)]
    unsafe extern "C" {
        safe fn AXIsProcessTrusted() -> u8;
    }

    /// How it ended.
    fn plain(program: &str, args: &[String]) -> Result<String, String> {
        let mut child = Command::new(program)
            .args(args)
            .process_group(0)
            .spawn()
            .map_err(|error| error.to_string())?;
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                return Ok(status.to_string());
            }
            if started.elapsed() >= LIMIT {
                // The whole group: the program may stand behind the agent.
                let group = format!("-{}", child.id());
                let _ = Command::new("/bin/kill")
                    .args(["-9", "--", &group])
                    .status();
                return Ok(child.wait().map_err(|e| e.to_string())?.to_string());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Whether it said anything, in words.
    fn let_go(program: &str, args: &[String], record: &Path) -> Result<String, String> {
        let command = hyperme_core::deep::run::Command {
            program: PathBuf::from(program),
            args: args.to_vec(),
            env: std::env::vars().collect(),
            folder: PathBuf::from("/"),
        };
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?
            .block_on(hyperme_platform::agent::ask(&command, LIMIT, record))
            .map(|said| {
                if said.is_empty() {
                    "says nothing"
                } else {
                    "says something"
                }
                .to_owned()
            })
            .map_err(|error| format!("{error:?}"))
    }

    fn run(way: &str, dir: &Path, agent: &str, rest: &[String]) -> ExitCode {
        let (way, between) = match way.strip_suffix("-agent") {
            Some(way) => (way, true),
            None => (way, false),
        };
        let mut args = rest.to_vec();
        let program = if between {
            args.insert(0, "agent".to_owned());
            agent.to_owned()
        } else {
            args.remove(0)
        };
        let will_ask = hyperme_platform::agent::macos_will_ask(Path::new(&program)).ok();
        let since = Instant::now();
        let went = match way {
            "plain" => plain(&program, &args),
            "let-go" => let_go(&program, &args, &dir.join("process")),
            _ => Err("no such way".to_owned()),
        };
        let answer = serde_json::json!({
            "app_trusted": AXIsProcessTrusted() != 0,
            "will_ask": will_ask,
            "started": went.is_ok(),
            // Its exit status, or for the runner's start, which has none, whether it spoke.
            "ended": went.as_ref().ok(),
            "why_not": went.err(),
            // It was still there at the end: it waits, rather than failed.
            "waited": since.elapsed() >= LIMIT,
        });
        match std::fs::write(dir.join("app.json"), answer.to_string()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        }
    }

    pub fn main() -> ExitCode {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["run", way, dir, agent, _, ..] => run(way, Path::new(dir), agent, &args[4..]),
            ["agent", program, ..] => match Command::new(program).args(&args[2..]).status() {
                Ok(status) if status.success() => ExitCode::SUCCESS,
                _ => ExitCode::FAILURE,
            },
            ["read", file, answer] => {
                let read = std::fs::read(file);
                let said = serde_json::json!({
                    "read": read.is_ok(),
                    "why_not": read.err().map(|error| error.to_string()),
                });
                match std::fs::write(answer, said.to_string()) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(_) => ExitCode::FAILURE,
                }
            }
            _ => ExitCode::from(64),
        }
    }
}

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    probe::main()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
