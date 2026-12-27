//! The contract check of deep runs (spec 507, R-12) from a terminal:
//!
//! ```text
//! cargo run -p hyperme-standin --features contract --example agent_contract -- \
//!     [--by-script] [--trace <file>] <program> [record]
//! ```
//!
//! `<program>` is the `claude` to check, by its full path. It runs in an invented home and asks a
//! stand-in model on this Mac: no login, nothing spent. `record` is where a check that
//! passed is written; what was there is removed first.
//!
//! With `--by-script`, what Claude Code starts as a tool server is a short script that joins it to
//! the server over a socket, as the check inside the app will do it (spec 507, Check it, section 7).
//! With `--trace`, what was said goes to a file as it is said, for a rule that does not hold.

use std::io::Read;
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use hyperme_standin::{contract, mcp_program, trace};

#[tokio::main]
async fn main() -> ExitCode {
    if mcp_program::run_if_asked() {
        return ExitCode::SUCCESS;
    }
    let mut args = std::env::args().skip(1).peekable();
    let by_script = args.next_if_eq("--by-script").is_some();
    if args.next_if_eq("--trace").is_some() {
        let file = args.next().expect("the trace's file");
        trace::to(Path::new(&file)).expect("the trace's file");
    }
    let Some(program) = args.next() else {
        eprintln!("which program?");
        return ExitCode::FAILURE;
    };
    let own = std::env::current_exe().expect("this program's own path");
    let folder = std::env::temp_dir().join(format!("hyperme-contract-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("an empty folder");
    let joint = folder.with_extension("joint");
    let server = if by_script {
        script_of(&joint, &own).expect("a script and its socket")
    } else {
        own
    };
    let record = args.next();
    let record = record.as_deref().map(Path::new);
    let found = contract::check(Path::new(&program), &server, &folder, record).await;
    let starts = std::fs::read_to_string(joint.join("starts")).unwrap_or_default();
    let joined = std::fs::read_to_string(joint.join("joined")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&joint);
    let found = match found {
        Ok(found) => found,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!("{program} {}", found.version);
    for row in &found.rows {
        println!(
            "{} {}",
            if row.holds { "ok    " } else { "BROKEN" },
            row.name
        );
    }
    for host in &found.reached {
        println!("it tried to reach {host}");
    }
    if found.other_key {
        println!("ANOTHER KEY came to the stand-in model");
    }
    if by_script {
        println!(
            "the script started {} times and joined {}",
            starts.lines().count(),
            joined.lines().count()
        );
    }
    if !found.passed() {
        return ExitCode::FAILURE;
    }
    if let Some(record) = record {
        println!("written to {}", record.display());
    }
    ExitCode::SUCCESS
}

/// Makes a script Claude Code can start as a tool server, with the socket behind it. The script
/// writes down that it started, then its folder and its two words to the socket, then passes
/// everything on.
fn script_of(folder: &Path, own: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir(folder)?;
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    let socket = folder.join("s");
    let script = folder.join("server");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             echo \"$$\" >> '{}'\n\
             {{ printf '%s\\n%s\\n%s\\n' \"$(pwd -P)\" \"$2\" \"$3\"; exec /bin/cat; }} |\n\
             exec /usr/bin/nc -U '{}'\n",
            folder.join("starts").display(),
            socket.display()
        ),
    )?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700))?;
    let listener = UnixListener::bind(&socket)?;
    let (own, joined) = (own.to_owned(), folder.join("joined"));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (own, joined) = (own.clone(), joined.clone());
            std::thread::spawn(move || serve(stream, &own, &joined));
        }
    });
    Ok(script)
}

/// Plays the server for one start of the script: the same program, with the socket for its input
/// and output. It is waited for, so one that ended is gone.
fn serve(mut stream: UnixStream, own: &Path, joined: &Path) -> std::io::Result<()> {
    use std::io::Write;
    let mut line = || -> std::io::Result<String> {
        // A byte at a time: what follows is the server's.
        let (mut text, mut byte) = (Vec::new(), [0]);
        while stream.read(&mut byte)? == 1 && byte != *b"\n" {
            text.push(byte[0]);
        }
        Ok(String::from_utf8_lossy(&text).into_owned())
    };
    let (folder, record, name) = (line()?, line()?, line()?);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(joined)?;
    writeln!(file, "{name}")?;
    let output = stream.try_clone()?;
    let mut child = Command::new(own)
        .args([mcp_program::WORD, &record, &name])
        .current_dir(folder)
        .stdin(Stdio::from(OwnedFd::from(stream)))
        .stdout(Stdio::from(OwnedFd::from(output)))
        .spawn()?;
    child.wait()?;
    Ok(())
}
