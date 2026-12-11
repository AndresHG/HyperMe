//! T-8 AC-3 (docs/plans/2026-12-10-test-system.md): one update of an installed bundle by Tauri's
//! own updater (`tests/update/drive.rs`), for `scripts/update-test.sh run` on a hosted runner.
//!
//!   update_swap --bundle <HyperMe.app> --served <folder> --version <announced> --from <installed>
//!               --pubkey <file> --expect installed|refused
//!
//! The served folder holds `update.app.tar.gz` and its `.sig`. With `--expect installed` it exits
//! 0 only when the bundle was replaced; with `--expect refused`, only when the updater refused
//! the download for its signature (a refusal for anything else proves nothing). macOS only: the
//! updater swaps macOS bundles.

#[cfg(target_os = "macos")]
#[path = "../tests/update/drive.rs"]
mod drive;

#[cfg(target_os = "macos")]
fn main() {
    let mut args = std::env::args().skip(1);
    let mut get = std::collections::HashMap::new();
    while let (Some(k), Some(v)) = (args.next(), args.next()) {
        get.insert(k.trim_start_matches("--").to_owned(), v);
    }
    let arg = |k: &str| {
        get.get(k).cloned().unwrap_or_else(|| {
            eprintln!("missing --{k}");
            std::process::exit(2)
        })
    };
    let bundle = std::path::PathBuf::from(arg("bundle"));
    let pubkey = std::fs::read_to_string(arg("pubkey")).expect("the public key file");
    let endpoint = drive::serve(std::path::Path::new(&arg("served")), &arg("version"))
        .expect("the local server");
    let result = tauri::async_runtime::block_on(drive::update(
        &bundle,
        &endpoint,
        pubkey.trim(),
        &arg("from"),
    ));
    let ok = match (arg("expect").as_str(), &result) {
        ("installed", Ok(version)) => {
            println!("installed {version}");
            true
        }
        ("refused", Err(why)) if drive::refused_for_signature(why) => {
            println!("refused: {why}");
            true
        }
        (_, Ok(version)) => {
            println!("ACCEPTED {version}");
            false
        }
        (_, Err(why)) => {
            println!("failed: {why}");
            false
        }
    };
    std::process::exit(if ok { 0 } else { 1 });
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("update_swap runs on macOS only");
    std::process::exit(2);
}
