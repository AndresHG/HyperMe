//! T-8 (docs/plans/2026-12-10-test-system.md): an update driven by Tauri's own updater plugin,
//! as the menu's "Install HyperMe x.y.z and restart" does (`src/updater.rs`): it fetches the
//! manifest, finds a newer version, downloads the archive, verifies its signature against the
//! public key with this app's own updater settings (`tauri.conf.json`, `requireSignedVersion`
//! included), and swaps the bundle in place. Only the key and the endpoint differ from a release:
//! a key made for the test and thrown away, and a server on 127.0.0.1 that serves one folder.
//!
//! Shared by `examples/update_swap.rs` (the update test on a runner, `scripts/update-test.sh`)
//! and `tests/update_signature.rs` (every pull request, a stand-in bundle).

#![allow(dead_code)] // each includer uses its own part

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use tauri_plugin_updater::UpdaterExt;

/// The archive's name in a served folder, its signature beside it (`<name>.sig`).
pub const ARCHIVE: &str = "update.app.tar.gz";

/// Serves `dir` on 127.0.0.1 until the process ends: `/latest.json` is a static update manifest
/// announcing `version`, with the folder's signature file as its signature, and `/<ARCHIVE>` is
/// the archive. Returns the manifest's URL.
pub fn serve(dir: &Path, version: &str) -> std::io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let base = format!("http://{}", listener.local_addr()?);
    let archive = std::fs::read(dir.join(ARCHIVE))?;
    let signature = std::fs::read_to_string(dir.join(format!("{ARCHIVE}.sig")))?;
    let entry =
        serde_json::json!({ "signature": signature.trim(), "url": format!("{base}/{ARCHIVE}") });
    let manifest = serde_json::json!({
        "version": version,
        "notes": "T-8 update test",
        "pub_date": "2026-12-11T00:00:00Z",
        "platforms": { "darwin-aarch64": entry, "darwin-x86_64": entry },
    })
    .to_string()
    .into_bytes();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut line = String::new();
            if BufReader::new(&stream).read_line(&mut line).is_err() {
                continue;
            }
            let path = line.split_whitespace().nth(1).unwrap_or("");
            let (status, body, kind) = match path {
                "/latest.json" => ("200 OK", &manifest, "application/json"),
                p if p == format!("/{ARCHIVE}") => ("200 OK", &archive, "application/octet-stream"),
                _ => ("404 Not Found", &Vec::new(), "text/plain"),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(body);
        }
    });
    Ok(format!("{base}/latest.json"))
}

/// This app's updater settings from `tauri.conf.json`, with the test's key and endpoint. The
/// endpoint is plain HTTP on 127.0.0.1, so that one transport setting is allowed; the signature
/// check is the release's own.
fn updater_config(pubkey: &str, endpoint: &str) -> serde_json::Value {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).expect("tauri.conf.json");
    let mut updater = conf["plugins"]["updater"].clone();
    assert_eq!(
        updater["requireSignedVersion"],
        serde_json::Value::Bool(true),
        "the release's updater must bind each signature to its version"
    );
    updater["pubkey"] = pubkey.into();
    updater["endpoints"] = serde_json::json!([endpoint]);
    updater["dangerousInsecureTransportProtocol"] = true.into();
    updater
}

/// The executable inside `bundle`, as its Info.plist names it: the path the updater replaces the
/// bundle from, as the running app's own executable would be.
pub fn executable(bundle: &Path) -> PathBuf {
    let plist = plist::Value::from_file(bundle.join("Contents/Info.plist")).expect("Info.plist");
    let name = plist
        .as_dictionary()
        .and_then(|d| d.get("CFBundleExecutable"))
        .and_then(|v| v.as_string())
        .expect("CFBundleExecutable")
        .to_owned();
    bundle.join("Contents/MacOS").join(name)
}

/// Checks `endpoint` from an app at version `from` whose bundle is `bundle`, and installs what it
/// finds, as the menu's Install does. `Ok(version)` when the bundle was replaced by that version;
/// `Err` with the updater's own words otherwise (no update found, or the download refused).
pub async fn update(
    bundle: &Path,
    endpoint: &str,
    pubkey: &str,
    from: &str,
) -> Result<String, String> {
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context
        .config_mut()
        .plugins
        .0
        .insert("updater".into(), updater_config(pubkey, endpoint));
    let app = tauri::test::mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .map_err(|e| e.to_string())?;
    let from = semver::Version::parse(from).map_err(|e| e.to_string())?;
    let updater = app
        .updater_builder()
        .executable_path(executable(bundle))
        // The installed copy's own question: is the announced version newer than mine?
        .version_comparator(move |_, release| release.version > from)
        .build()
        .map_err(|e| e.to_string())?;
    let found = updater
        .check()
        .await
        .map_err(|e| format!("check: {e}"))?
        .ok_or_else(|| "check: no update found".to_owned())?;
    found
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| format!("install: {e}"))?;
    Ok(found.version)
}

/// Whether the updater's words say it refused the download for its signature: a wrong key, no
/// or a broken signature, or one made for another version. A refusal for anything else (a server
/// that did not answer) proves nothing about signatures.
pub fn refused_for_signature(why: &str) -> bool {
    let why = why.to_lowercase();
    why.starts_with("install:")
        && ["signature", "signed", "minisign", "base64", "verif"]
            .iter()
            .any(|w| why.contains(w))
}
