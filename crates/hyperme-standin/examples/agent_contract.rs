//! The contract check of deep runs (spec 507, R-12) from a terminal:
//!
//! ```text
//! cargo run -p hyperme-standin --features contract --example agent_contract -- <program> [record]
//! ```
//!
//! `<program>` is the `claude` to check, by its full path. It runs in an invented home and asks a
//! stand-in model on this Mac: no login, nothing spent. `record` is where a check that
//! passed is written; what was there is removed first.

use std::path::Path;
use std::process::ExitCode;

use hyperme_standin::{contract, mcp_program};

#[tokio::main]
async fn main() -> ExitCode {
    if mcp_program::run_if_asked() {
        return ExitCode::SUCCESS;
    }
    let mut args = std::env::args().skip(1);
    let Some(program) = args.next() else {
        eprintln!("which program?");
        return ExitCode::FAILURE;
    };
    let own = std::env::current_exe().expect("this program's own path");
    let folder = std::env::temp_dir().join(format!("hyperme-contract-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("an empty folder");
    let record = args.next();
    let record = record.as_deref().map(Path::new);
    let found = contract::check(Path::new(&program), &own, &folder, record).await;
    let _ = std::fs::remove_dir_all(&folder);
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
    if !found.passed() {
        return ExitCode::FAILURE;
    }
    if let Some(record) = record {
        println!("written to {}", record.display());
    }
    ExitCode::SUCCESS
}
