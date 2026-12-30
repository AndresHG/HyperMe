//! The contract check of deep runs (spec 507, R-12) from a terminal:
//!
//! ```text
//! cargo run -p hyperme-standin --features contract --example agent_contract -- \
//!     [--trace <file>] <program>
//! ```
//!
//! `<program>` is the `claude` to check, by its full path. It runs in an invented home and asks a
//! stand-in model on this Mac: no login, nothing spent. Nothing it finds counts in the app, which
//! makes its own check.
//!
//! With `--trace`, what was said goes to a file as it is said, for a rule that does not hold.

use std::path::Path;
use std::process::ExitCode;

use hyperme_standin::contract::{self, Limits};
use hyperme_standin::trace;

#[tokio::main]
async fn main() -> ExitCode {
    let mut args = std::env::args().skip(1).peekable();
    if args.next_if_eq("--trace").is_some() {
        let file = args.next().expect("the trace's file");
        trace::to(Path::new(&file)).expect("the trace's file");
    }
    let Some(program) = args.next() else {
        eprintln!("which program?");
        return ExitCode::FAILURE;
    };
    let folder = std::env::temp_dir().join(format!("hyperme-contract-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("an empty folder");
    let found = contract::check(Path::new(&program), &folder, Limits::default()).await;
    let _ = std::fs::remove_dir_all(&folder);
    let found = match found {
        Ok(found) => found,
        Err(error) => {
            eprintln!("{error:?}");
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
    println!(
        "the script started {} times and joined {}",
        found.starts, found.joined
    );
    match found.passed() {
        true => ExitCode::SUCCESS,
        false => ExitCode::FAILURE,
    }
}
