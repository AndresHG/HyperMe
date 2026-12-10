//! T-13 AC-2 (#817): `run()` itself, the glue that writes a run's files, driven end to end. The
//! built binary runs on a set of made-up clips in a temporary folder, with the harness's
//! stand-in speech provider chosen in the config: no key, no network, no keychain. The results
//! file's Speech line, `raw-<date>.json` and `gold-draft.json` are compared with the fixtures in
//! `tests/fixtures/run/` byte for byte, so a run that names another provider, writes the raw
//! file or the drafts from another variable, or pairs a clip with another clip's transcript
//! fails here.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use hyperme_quality::set::{SAMPLE_RATE, wav_bytes};

/// The stand-in for speech, and a cleanup server on this Mac that is never called (level none),
/// neither needing a key, declared in the config's own catalogue.
const PROVIDERS: &str = r#"
[providers.stand-in]
name = "Stand-in"
protocol = "speechmatics-rt"
endpoint = "wss://stand-in.invalid/v2"
roles = ["speech"]
key_required = false

[[providers.stand-in.models]]
id = "audio-length"

[providers.nowhere]
name = "Nowhere"
protocol = "openai-chat"
endpoint = "http://127.0.0.1:9/v1"
roles = ["cleanup"]
key_required = false

[[providers.nowhere.models]]
id = "none"
"#;

/// The app's default config with speech on the stand-in and cleanup at level none on the
/// server that is never called; everything else as shipped.
fn config() -> String {
    let mut text = hyperme_core::config::DEFAULT_CONFIG.to_owned();
    for (from, to) in [
        (
            "provider = \"speechmatics\"\nmodel = \"melia-1\"",
            "provider = \"stand-in\"\nmodel = \"audio-length\"",
        ),
        (
            "[cleanup]\n# Fixes the transcript: a provider from the catalogue that can clean, and one of its \
             models.\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"",
            "[cleanup]\nprovider = \"nowhere\"\nmodel = \"none\"",
        ),
        ("level = \"light\"", "level = \"none\""),
    ] {
        assert_eq!(
            text.matches(from).count(),
            1,
            "the default config changed: {from}"
        );
        text = text.replace(from, to);
    }
    let text = text + PROVIDERS;
    // Only the cleanup's key is looked up, and the environment has it. A fallback in a later
    // default config would look up its own key, from the keychain on macOS: never in this test.
    let parsed = hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
    assert!(parsed.speech_fallback().is_none() && parsed.cleanup_fallback().is_none());
    text
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/run")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A fresh folder for one test, with the set in `set/`: three clips whose lengths name them
/// (the stand-in's transcript is the length it heard), and a corrected text for one of them.
fn folder(test: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("hyperme-quality-run-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let set = dir.join("set");
    std::fs::create_dir_all(&set).unwrap();
    for (name, ms) in [("en-01", 600), ("en-02", 800), ("es-01", 400)] {
        let len = SAMPLE_RATE as usize * ms / 1000;
        let pcm: Vec<i16> = (0..len).map(|i| ((i % 240) as i16 - 120) * 60).collect();
        std::fs::write(set.join(format!("{name}.wav")), wav_bytes(&pcm)).unwrap();
    }
    std::fs::write(
        set.join("gold.json"),
        "{\n  \"en-01\": \"Heard 600 ms.\"\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("config.toml"), config()).unwrap();
    dir
}

/// The binary, as a person would run it, in `dir`: its own home folder, so nothing of the
/// owner's is found, and no provider key from the environment.
fn harness(dir: &Path, extra: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hyperme-quality"));
    command
        .current_dir(dir)
        .env("HOME", dir)
        .env("XDG_DATA_HOME", dir)
        .args([
            "run",
            "--set",
            "set",
            "--config",
            "config.toml",
            "--out",
            "results.md",
        ])
        .args(extra);
    for (key, _) in std::env::vars() {
        if key.ends_with("_API_KEY") {
            command.env_remove(key);
        }
    }
    // A key lookup finds these before it would ask the keychain (`key` in main.rs), whatever
    // a broken build looks up: the test never reads the keychain.
    command
        .env("STAND_IN_API_KEY", "unused")
        .env("NOWHERE_API_KEY", "unused");
    command.output().expect("the harness runs")
}

fn speech_line(dir: &Path) -> String {
    let results = std::fs::read_to_string(dir.join("results.md")).expect("a results file");
    results
        .lines()
        .find(|l| l.starts_with("| Speech |"))
        .expect("a Speech line")
        .to_owned()
        + "\n"
}

/// The files in the set folder whose names start with `prefix`.
fn written(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir.join("set"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(prefix))
        .collect();
    found.sort();
    found
}

/// T-13 AC-2: a run through today's frames names the provider that ran, keeps each clip's raw
/// transcript under its own name, and drafts the pasted texts of the clips with no corrected
/// text yet, exactly as the fixtures say.
#[test]
fn a_run_writes_its_files_from_what_ran() {
    let dir = folder("frames");
    let out = harness(&dir, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(speech_line(&dir), fixture("speech-line.txt"));
    let raw = written(&dir, "raw-");
    assert_eq!(raw.len(), 1, "{raw:?}");
    assert_eq!(
        std::fs::read_to_string(&raw[0]).unwrap(),
        fixture("raw.json")
    );
    let draft = std::fs::read_to_string(dir.join("set/gold-draft.json")).expect("a gold draft");
    assert_eq!(draft, fixture("gold-draft.json"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// T-13 AC-2: a late run (`--input-delay-ms`) says so on its Speech line and keeps no
/// transcripts, which lack their first words: no raw file and no drafts. Without the replay
/// microphone built in, the run is refused before anything is written.
#[test]
fn a_late_run_keeps_no_transcripts_and_says_so() {
    let dir = folder("late");
    let out = harness(&dir, &["--input-delay-ms", "300"]);
    if cfg!(feature = "input-delay") {
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(speech_line(&dir), fixture("speech-line-late.txt"));
    } else {
        assert!(!out.status.success());
        let refused = String::from_utf8_lossy(&out.stderr);
        assert!(refused.contains("--features input-delay"), "{refused}");
        assert!(!dir.join("results.md").exists());
    }
    assert_eq!(written(&dir, "raw-"), Vec::<PathBuf>::new());
    assert_eq!(written(&dir, "gold-draft"), Vec::<PathBuf>::new());
    let _ = std::fs::remove_dir_all(&dir);
}
