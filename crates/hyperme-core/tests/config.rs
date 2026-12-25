//! Slice 2: the config file. Tests cite the spec's requirements and acceptance criteria
//! (`specs/25-dictation-core/spec.md`).

use std::path::{Path, PathBuf};

use hyperme_core::config::{
    CleanupLevel, Config, ConfigError, DEFAULT_CONFIG, Hotkey, Modifier, Retention, SheetHotkey,
};
use hyperme_core::dictation::Settings;
use hyperme_core::secrets::{MemorySecretStore, SecretStore};

/// A fresh, empty folder under the target directory, so tests never touch the user's files.
fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The default file with one line replaced, for error tests.
fn default_with(from: &str, to: &str) -> String {
    assert!(
        DEFAULT_CONFIG.contains(from),
        "default config has no `{from}`"
    );
    DEFAULT_CONFIG.replacen(from, to, 1)
}

fn parse(text: &str) -> Result<Config, ConfigError> {
    Config::parse(text, Path::new("/tmp/hyperme/config.toml"))
}

/// The 1-based line of the first line of `text` that starts with `start`.
fn line_of(text: &str, start: &str) -> usize {
    text.lines().position(|l| l.starts_with(start)).unwrap() + 1
}

/// R-26: the defaults are the owner's decisions, and they come from the default file.
#[test]
fn defaults_are_the_owner_decisions() {
    let config = Config::default();
    let d = &config.dictation;
    assert_eq!(d.hotkey, Hotkey::Fn);
    assert_eq!(d.min_hold_ms, 250);
    // #1233 AC-1 (owner, 22 December 2026).
    assert_eq!(d.max_length_s, 300);
    // #167 AC-8.
    assert_eq!(d.double_tap_ms, 400);
    assert_eq!(d.short_dictation_words, 4);
    assert!(d.sounds);
    assert_eq!(d.dictionary, None);

    assert_eq!(config.speech.provider, "speechmatics");
    assert_eq!(config.speech.model, "melia-1");
    assert_eq!(config.speech.endpoint, "wss://eu.rt.speechmatics.com/v2");

    let c = &config.cleanup;
    assert_eq!(c.provider, "groq");
    assert_eq!(c.model, "openai/gpt-oss-20b");
    assert_eq!(c.endpoint, "https://api.groq.com/openai/v1");
    assert_eq!(c.reasoning_effort, "low");
    // P2-2 AC-1: a level, and no prompt override.
    assert_eq!(c.level, CleanupLevel::Light);
    assert_eq!(c.prompt, None);
    assert_eq!(c.deadline_ms, 1500);

    assert!(config.history.enabled);
    assert_eq!(config.history.retention_days, Retention::Days(30));
    assert_eq!(config.history.size_limit_mb, 1024);
    assert!(!config.timing.log);
}

/// R-26: provider and model names and endpoints live in the default file, not in code.
#[test]
fn no_provider_or_model_names_in_code() {
    let sources = [
        ("lib.rs", include_str!("../src/lib.rs")),
        ("config/mod.rs", include_str!("../src/config/mod.rs")),
        ("config/edit.rs", include_str!("../src/config/edit.rs")),
        (
            "config/providers.rs",
            include_str!("../src/config/providers.rs"),
        ),
        (
            "config/sections.rs",
            include_str!("../src/config/sections.rs"),
        ),
        (
            "config/validate.rs",
            include_str!("../src/config/validate.rs"),
        ),
        ("secrets.rs", include_str!("../src/secrets.rs")),
        ("traits.rs", include_str!("../src/traits.rs")),
        ("dictation.rs", include_str!("../src/dictation.rs")),
    ];
    for (file, source) in sources {
        for name in [
            "melia-1",
            "gpt-oss",
            "groq.com",
            "speechmatics.com",
            "wss://",
            "https://",
        ] {
            assert!(
                !source.contains(name),
                "{file} names `{name}`; it belongs in the config"
            );
        }
    }
}

/// Design, "Config": a default file is written when none exists, and read back after.
#[test]
fn writes_the_default_file_when_there_is_none() {
    let path = temp_dir("writes_default")
        .join("HyperMe")
        .join("config.toml");
    let config = Config::load_or_create(&path).unwrap();
    assert_eq!(config, Config::default());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);

    std::fs::write(
        &path,
        default_with("min_hold_ms = 250", "min_hold_ms = 300"),
    )
    .unwrap();
    let edited = Config::load_or_create(&path).unwrap();
    assert_eq!(edited.dictation.min_hold_ms, 300);
}

/// #327 AC-1: an unknown key in a known section loads (a newer build may have written it); the
/// warning names the key and its line, and saving a setting keeps the key in the file. This
/// replaces Phase 1's "an unknown key is an error" (owner, issue 327).
#[test]
fn ac1_an_unknown_key_in_a_known_section_loads_with_a_warning_and_survives_a_save() {
    let text = default_with("sounds = true", "sounds = true\nsound_volume = 3");
    let config = parse(&text).unwrap();
    let unknown = config.unknown_keys();
    assert_eq!(unknown.len(), 1, "{unknown:?}");
    assert_eq!(unknown[0].key, "dictation.sound_volume");
    assert_eq!(unknown[0].line, Some(line_of(&text, "sound_volume")));
    let warning = unknown[0].to_string();
    assert!(warning.contains("dictation.sound_volume"), "{warning}");
    assert!(
        warning.contains(&format!("line {}", line_of(&text, "sound_volume"))),
        "{warning}"
    );
    // The rest loads as written.
    assert!(config.dictation.sounds);

    let saved = hyperme_core::config::set_value(&text, "dictation", "min_hold_ms", "300").unwrap();
    assert!(saved.contains("sound_volume = 3"), "{saved}");
    let reloaded = parse(&saved).unwrap();
    assert_eq!(reloaded.dictation.min_hold_ms, 300);
    assert_eq!(reloaded.unknown_keys().len(), 1);
}

/// #327 AC-2: the same for an unknown top-level section, and for a key under a provider entry.
#[test]
fn ac2_an_unknown_section_loads_with_a_warning_and_survives_a_save() {
    let text = format!("{DEFAULT_CONFIG}\n[gardening]\nmodel = \"x\"\nkeep_days = 30\n");
    let config = parse(&text).unwrap();
    let keys: Vec<&str> = config
        .unknown_keys()
        .iter()
        .map(|u| u.key.as_str())
        .collect();
    assert_eq!(keys, ["gardening"]);
    assert_eq!(
        config.unknown_keys()[0].line,
        Some(line_of(&text, "[gardening]"))
    );
    let saved = hyperme_core::config::set_value(&text, "dictation", "min_hold_ms", "300").unwrap();
    assert!(saved.contains("[gardening]\nmodel = \"x\""), "{saved}");
    assert_eq!(parse(&saved).unwrap().unknown_keys().len(), 1);

    // A file with nothing unknown has no warnings.
    assert!(parse(DEFAULT_CONFIG).unwrap().unknown_keys().is_empty());
}

/// #327 AC-3: a known key with a wrong type still refuses the file, with the file and line.
#[test]
fn ac3_a_known_key_with_a_wrong_type_still_fails() {
    let text = default_with("sounds = true", "sounds = \"loud\"");
    let err = parse(&text).unwrap_err().to_string();
    assert!(err.contains("/tmp/hyperme/config.toml"), "{err}");
    assert!(
        err.contains(&format!("line {}", line_of(&text, "sounds = "))),
        "{err}"
    );
    assert!(err.contains("sounds"), "{err}");
}

/// #167 AC-8: a file written before hands-free existed still loads, with the default window.
#[test]
fn an_older_file_without_double_tap_loads() {
    let text = default_with("double_tap_ms = 400\n", "");
    assert_eq!(parse(&text).unwrap().dictation.double_tap_ms, 400);
}

#[test]
fn missing_key_is_named() {
    let text = default_with("deadline_ms = 1500\n", "");
    let err = parse(&text).unwrap_err().to_string();
    assert!(err.contains("deadline_ms"), "{err}");
}

#[test]
fn wrong_type_names_the_line() {
    let text = default_with("min_hold_ms = 250", "min_hold_ms = \"long\"");
    let err = parse(&text).unwrap_err().to_string();
    assert!(
        err.contains(&format!("line {}", line_of(&text, "min_hold_ms"))),
        "{err}"
    );
}

/// Design, "Config": out-of-range values name the key.
#[test]
fn out_of_range_values_name_the_key() {
    let cases = [
        (
            "min_hold_ms = 250",
            "min_hold_ms = 10",
            "dictation.min_hold_ms",
        ),
        (
            "max_length_s = 300",
            "max_length_s = 0",
            "dictation.max_length_s",
        ),
        // #167 AC-8.
        (
            "double_tap_ms = 400",
            "double_tap_ms = 1001",
            "dictation.double_tap_ms",
        ),
        (
            "short_dictation_words = 4",
            "short_dictation_words = 51",
            "dictation.short_dictation_words",
        ),
        (
            "deadline_ms = 1500",
            "deadline_ms = 50",
            "cleanup.deadline_ms",
        ),
        (
            "retention_days = 30",
            "retention_days = 0",
            "history.retention_days",
        ),
        (
            "size_limit_mb = 1024",
            "size_limit_mb = 1",
            "history.size_limit_mb",
        ),
    ];
    for (from, to, key) in cases {
        let err = parse(&default_with(from, to)).unwrap_err();
        let msg = err.to_string();
        assert!(matches!(err, ConfigError::Invalid { .. }), "{to}: {msg}");
        assert!(msg.contains(key), "{to}: {msg}");
        assert!(msg.contains("/tmp/hyperme/config.toml"), "{to}: {msg}");
    }
}

#[test]
fn empty_names_and_wrong_schemes_are_rejected() {
    let cases = [
        (
            "provider = \"speechmatics\"",
            "provider = \"whisperx\"",
            "speech.provider",
        ),
        ("model = \"melia-1\"", "model = \"\"", "speech.model"),
        (
            "provider = \"groq\"",
            "provider = \" \"",
            "cleanup.provider",
        ),
        (
            "reasoning_effort = \"low\"",
            "reasoning_effort = \"\"",
            "cleanup.reasoning_effort",
        ),
        (
            "level = \"light\"",
            "level = \"light\"\nprompt = \"\"",
            "cleanup.prompt",
        ),
    ];
    for (from, to, key) in cases {
        let msg = parse(&default_with(from, to)).unwrap_err().to_string();
        assert!(msg.contains(key), "{to}: {msg}");
    }
    // A file from before the provider catalogue still sets endpoints, and they are checked
    // against the provider's protocol.
    let before = include_str!("fixtures/config-before-96.toml");
    for (from, to, key) in [
        (
            "endpoint = \"wss://eu.rt.speechmatics.com/v2\"",
            "endpoint = \"https://eu.rt.speechmatics.com/v2\"",
            "speech.endpoint",
        ),
        (
            "endpoint = \"https://api.groq.com/openai/v1\"",
            "endpoint = \"api.groq.com\"",
            "cleanup.endpoint",
        ),
    ] {
        assert!(before.contains(from), "{from}");
        let msg = parse(&before.replacen(from, to, 1))
            .unwrap_err()
            .to_string();
        assert!(msg.contains(key), "{to}: {msg}");
    }
}

/// R-8: hold Fn by default; Right Option and chords are offered.
#[test]
fn hotkeys_fn_right_option_and_chords() {
    let parse_hotkey = |value: &str| {
        parse(&default_with(
            "hotkey = \"fn\"",
            &format!("hotkey = \"{value}\""),
        ))
        .map(|c| c.dictation.hotkey)
    };
    assert_eq!(parse_hotkey("right_option").unwrap(), Hotkey::RightOption);
    assert_eq!(
        parse_hotkey("ctrl+option+space").unwrap(),
        Hotkey::Chord {
            modifiers: vec![Modifier::Ctrl, Modifier::Option],
            key: "space".into()
        }
    );
    assert_eq!(
        parse_hotkey("Cmd+Shift+D").unwrap(),
        Hotkey::Chord {
            modifiers: vec![Modifier::Cmd, Modifier::Shift],
            key: "d".into()
        }
    );
    for bad in [
        "",
        "space",
        "ctrl+",
        "ctrl+shift",
        "ctrl+a+b",
        "hyper+a",
        "ctrl+ctrl+a",
    ] {
        let msg = parse_hotkey(bad).unwrap_err().to_string();
        assert!(msg.contains("dictation.hotkey"), "{bad:?}: {msg}");
    }
}

/// Spec 27, R-26 (AC-1, R-1): the command key is optional and unset by default; it takes the
/// same values as the hotkey, must differ from it, and an error names its own key.
#[test]
fn the_command_key_is_optional_and_unset_by_default() {
    assert_eq!(Config::default().dictation.command_hotkey, None);
    let without = default_with("# command_hotkey = \"right_option\"\n", "");
    assert_eq!(parse(&without).unwrap().dictation.command_hotkey, None);
    let with_key = |value: &str| {
        parse(&default_with(
            "# command_hotkey = \"right_option\"",
            &format!("command_hotkey = \"{value}\""),
        ))
    };
    assert_eq!(
        with_key("right_option").unwrap().dictation.command_hotkey,
        Some(Hotkey::RightOption)
    );
    assert_eq!(
        with_key("ctrl+option+space")
            .unwrap()
            .dictation
            .command_hotkey,
        Some(Hotkey::Chord {
            modifiers: vec![Modifier::Ctrl, Modifier::Option],
            key: "space".into()
        })
    );
    for bad in ["", "space", "ctrl+"] {
        let msg = with_key(bad).unwrap_err().to_string();
        assert!(msg.contains("dictation.command_hotkey"), "{bad:?}: {msg}");
        assert!(!msg.contains("dictation.hotkey"), "{bad:?}: {msg}");
    }
    let msg = with_key("fn").unwrap_err().to_string();
    assert!(msg.contains("dictation.command_hotkey"), "{msg}");
}

/// Spec 27, R-26: the same chord written with its modifiers in another order is the same key,
/// so it clashes with the hotkey.
#[test]
fn the_command_key_clashes_with_the_hotkey_in_any_modifier_order() {
    let text = default_with(
        "hotkey = \"fn\"",
        "hotkey = \"ctrl+option+space\"\ncommand_hotkey = \"option+ctrl+space\"",
    );
    let msg = parse(&text).unwrap_err().to_string();
    assert!(msg.contains("dictation.command_hotkey"), "{msg}");
    assert!(msg.contains("overlaps dictation.hotkey"), "{msg}");
}

/// Spec 271, R-19 (CH-5): Chat's own Keep chats and days, defaults matching history's; a file
/// written before them reads as on and 30 days; the days take "unlimited" and the same range.
#[test]
fn chats_have_their_own_retention() {
    let config = parse(DEFAULT_CONFIG).unwrap();
    assert!(config.history.keep_chats);
    assert_eq!(config.history.chats_retention_days, Retention::Days(30));

    let before = DEFAULT_CONFIG
        .lines()
        .filter(|l| !l.starts_with("keep_chats") && !l.starts_with("chats_retention_days"))
        .collect::<Vec<_>>()
        .join("\n");
    let old = parse(&before).unwrap();
    assert!(old.history.keep_chats);
    assert_eq!(old.history.chats_retention_days, Retention::Days(30));

    let text = default_with(
        "chats_retention_days = 30",
        "chats_retention_days = \"unlimited\"",
    );
    assert_eq!(
        parse(&text).unwrap().history.chats_retention_days,
        Retention::Unlimited
    );
    let bad = default_with("chats_retention_days = 30", "chats_retention_days = 0");
    let msg = parse(&bad).unwrap_err().to_string();
    assert!(msg.contains("history.chats_retention_days"), "{msg}");
}

/// Spec 271, R-14 and R-24 (PRD 7.2, Q-11), as amended by spec 560 (R-23): the answers model
/// is the chat task's, a cheap and fast hosted model by default, with a 6 s deadline to the
/// first word; a file written before it takes the defaults; a bad deadline is refused.
#[test]
fn answers_have_their_own_model() {
    let config = parse(DEFAULT_CONFIG).unwrap();
    let chat = config.task(hyperme_core::config::Task::Chat);
    assert_eq!(chat.provider, "groq");
    assert!(!chat.model.is_empty());
    assert_eq!(config.answers.deadline_ms, 6000);
    assert!(
        chat.endpoint.starts_with("https://"),
        "filled from the catalogue"
    );

    let start = DEFAULT_CONFIG.find("[answers]").unwrap();
    let end = DEFAULT_CONFIG[start + 1..]
        .find("\n[")
        .map_or(DEFAULT_CONFIG.len(), |i| start + 2 + i);
    let before = format!("{}{}", &DEFAULT_CONFIG[..start], &DEFAULT_CONFIG[end..]);
    assert!(!before.contains("[answers]"));
    assert_eq!(parse(&before).unwrap().answers, config.answers);

    let bad = default_with("deadline_ms = 6000", "deadline_ms = 100");
    let msg = parse(&bad).unwrap_err().to_string();
    assert!(msg.contains("answers.deadline_ms"), "{msg}");
}

/// R-18: history keeps 30 days or unlimited.
#[test]
fn retention_can_be_unlimited() {
    let text = default_with("retention_days = 30", "retention_days = \"unlimited\"");
    assert_eq!(
        parse(&text).unwrap().history.retention_days,
        Retention::Unlimited
    );
    let bad = default_with("retention_days = 30", "retention_days = \"forever\"");
    let msg = parse(&bad).unwrap_err().to_string();
    assert!(msg.contains("retention_days"), "{msg}");
}

#[test]
fn dictionary_path_is_optional() {
    let text = default_with(
        "# dictionary = \"/Users/you/hyperme-dictionary.txt\"",
        "dictionary = \"/tmp/terms.txt\"",
    );
    assert_eq!(
        parse(&text).unwrap().dictation.dictionary,
        Some(PathBuf::from("/tmp/terms.txt"))
    );
}

/// R-26: the config file holds no secrets. A key-like field is rejected, with its line, and
/// the error never repeats the value.
#[test]
fn key_like_fields_are_rejected() {
    let secret = "fake-key-aaaa";
    for field in [
        "api_key",
        "key",
        "groq_key",
        "token",
        "access_token",
        "secret",
        "password",
    ] {
        let line = format!("{field} = \"{secret}\"");
        let text = default_with("deadline_ms = 1500", &format!("deadline_ms = 1500\n{line}"));
        let err = parse(&text).unwrap_err();
        let msg = err.to_string();
        assert!(matches!(err, ConfigError::Secret { .. }), "{field}: {msg}");
        assert!(msg.contains(&format!("cleanup.{field}")), "{field}: {msg}");
        assert!(
            msg.contains(&format!("line {}", line_of(&text, &line))),
            "{field}: {msg}"
        );
        assert!(msg.contains("keychain"), "{field}: {msg}");
        assert!(
            !msg.contains(secret),
            "{field}: the error repeats the secret: {msg}"
        );
    }
    // Unquoted, the line is not valid TOML; the error must still not echo it.
    let text = default_with(
        "deadline_ms = 1500",
        &format!("deadline_ms = 1500\napi_key = {secret}"),
    );
    let msg = parse(&text).unwrap_err().to_string();
    assert!(
        msg.contains("cleanup.api_key") || msg.contains("api_key"),
        "{msg}"
    );
    assert!(!msg.contains(secret), "the error repeats the secret: {msg}");
    // A dotted key in another section.
    let text = format!("{DEFAULT_CONFIG}\n[extra]\ngroq.api_key = \"{secret}\"\n");
    let msg = parse(&text).unwrap_err().to_string();
    assert!(msg.contains("api_key") && !msg.contains(secret), "{msg}");
    // `hotkey` is not a secret.
    assert!(parse(DEFAULT_CONFIG).is_ok());
}

/// AC-18 (config half): keys go through the `SecretStore` trait; with a key in a fake store,
/// the config file written and read never contains it.
#[test]
fn config_file_never_contains_a_key() {
    let secret = "fake-key-bbbb";
    let store = MemorySecretStore::default();
    store.set("groq", secret).unwrap();
    store.set("speechmatics", "fake-key-cccc").unwrap();

    let dir = temp_dir("never_contains_key");
    let path = dir.join("config.toml");
    let config = Config::load_or_create(&path).unwrap();
    assert_eq!(
        store.get(&config.cleanup.provider).unwrap().as_deref(),
        Some(secret)
    );

    let written = std::fs::read_to_string(&path).unwrap();
    assert!(!written.contains(secret));
    assert!(!written.contains("fake-key-cccc"));
    assert!(!format!("{config:?}").contains(secret));
}

#[test]
fn secret_store_replaces_and_deletes() {
    let store = MemorySecretStore::default();
    assert_eq!(store.get("groq").unwrap(), None);
    store.set("groq", "one").unwrap();
    store.set("groq", "two").unwrap();
    assert_eq!(store.get("groq").unwrap().as_deref(), Some("two"));
    store.delete("groq").unwrap();
    assert_eq!(store.get("groq").unwrap(), None);
}

#[test]
fn unreadable_path_names_the_file() {
    let dir = temp_dir("unreadable");
    // A folder where the file should be: reading it fails.
    let path = dir.join("config.toml");
    std::fs::create_dir_all(&path).unwrap();
    let msg = Config::load_or_create(&path).unwrap_err().to_string();
    assert!(msg.contains(&path.display().to_string()), "{msg}");
}

/// Slice 9 (Settings): a change from the Settings window rewrites only that value in the file,
/// keeping its comments, and is validated like the file itself.
#[test]
fn set_value_rewrites_one_line_and_keeps_comments() {
    use hyperme_core::config::set_value;
    let text = set_value(DEFAULT_CONFIG, "cleanup", "deadline_ms", "2000").unwrap();
    assert_eq!(parse(&text).unwrap().cleanup.deadline_ms, 2000);
    assert_eq!(text.lines().count(), DEFAULT_CONFIG.lines().count());
    assert!(text.contains("# After this many ms without cleaned text"));

    // Strings are written quoted; the same key name in another section is not touched.
    let text = set_value(
        DEFAULT_CONFIG,
        "cleanup",
        "model",
        "\"llama-3.1-8b-instant\"",
    )
    .unwrap();
    let config = parse(&text).unwrap();
    assert_eq!(config.cleanup.model, "llama-3.1-8b-instant");
    assert_eq!(config.speech.model, "melia-1");

    let text = set_value(DEFAULT_CONFIG, "dictation", "hotkey", "\"right_option\"").unwrap();
    assert_eq!(parse(&text).unwrap().dictation.hotkey, Hotkey::RightOption);
    let text = set_value(DEFAULT_CONFIG, "history", "retention_days", "\"unlimited\"").unwrap();
    assert_eq!(
        parse(&text).unwrap().history.retention_days,
        Retention::Unlimited
    );
}

/// 1356 AC-2, and spec 1293's R-55: without a line the sound is kept 30 days and the notes are
/// made; Settings can write each one.
#[test]
fn meetings_have_their_settings() {
    use hyperme_core::config::set_value;
    use hyperme_core::meeting_keep::KeepSound;
    use hyperme_core::meeting_steps::AFTER;
    let meetings = Config::default().meetings;
    assert_eq!(meetings.keep_sound, KeepSound::ThirtyDays);
    assert!(meetings.make_notes);
    for (word, keep) in [
        ("until-notes", KeepSound::UntilNotes),
        ("7-days", KeepSound::SevenDays),
        ("30-days", KeepSound::ThirtyDays),
    ] {
        let value = format!("\"{word}\"");
        let text = set_value(DEFAULT_CONFIG, "meetings", "keep_sound", &value).unwrap();
        let meetings = parse(&text).unwrap().meetings;
        assert_eq!((meetings.keep_sound, meetings.make_notes), (keep, true));
    }
    // The name the steps use is the name in the file.
    let text = set_value(DEFAULT_CONFIG, "meetings", AFTER[0].setting, "false").unwrap();
    assert!(!parse(&text).unwrap().meetings.make_notes);
}

/// 1356: a limit that cannot be read, or a misspelt setting, is said and never guessed.
#[test]
fn a_wrong_meetings_setting_refuses_the_file() {
    for (line, says) in [
        ("keep_sound = \"3-days\"", "30-days"),
        ("keep_sound = 0", "keep_sound"),
        ("keep_sund = \"until-notes\"", "did you mean `keep_sound`"),
        ("make_note = false", "did you mean `make_notes`"),
    ] {
        let text = format!("{DEFAULT_CONFIG}\n[meetings]\n{line}\n");
        let message = parse(&text).unwrap_err().to_string();
        assert!(message.contains(says), "{line}: {message}");
    }
}

#[test]
fn set_value_adds_a_commented_out_key() {
    use hyperme_core::config::set_value;
    let text = set_value(
        DEFAULT_CONFIG,
        "dictation",
        "dictionary",
        "\"/tmp/terms.txt\"",
    )
    .unwrap();
    assert_eq!(
        parse(&text).unwrap().dictation.dictionary,
        Some(PathBuf::from("/tmp/terms.txt"))
    );
}

/// A value the file would reject is rejected before anything is written, with the key named;
/// so is a key-like field (R-26) and a key the file does not have.
#[test]
fn set_value_refuses_invalid_values_and_secrets() {
    use hyperme_core::config::set_value;
    let err = set_value(DEFAULT_CONFIG, "cleanup", "deadline_ms", "5")
        .unwrap_err()
        .to_string();
    assert!(err.contains("cleanup.deadline_ms"), "{err}");
    let err = set_value(DEFAULT_CONFIG, "cleanup", "api_key", "\"fake-key-gggg\"")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("keychain") && !err.contains("fake-key-gggg"),
        "{err}"
    );
    let err = set_value(DEFAULT_CONFIG, "cleanup", "volume", "3")
        .unwrap_err()
        .to_string();
    assert!(err.contains("volume"), "{err}");
    let err = set_value(DEFAULT_CONFIG, "nowhere", "x", "1")
        .unwrap_err()
        .to_string();
    assert!(err.contains("nowhere"), "{err}");
}

/// The bead at rest (owner, 26 November 2026, U-13 brought forward): on by default, and a
/// config file written before the setting existed still loads, with the bead on.
#[test]
fn the_bead_shows_while_idle_by_default() {
    assert!(Config::default().dictation.show_while_idle);
    let older = default_with("show_while_idle = true\n", "");
    assert!(!older.contains("show_while_idle"));
    assert!(parse(&older).unwrap().dictation.show_while_idle);
    let off = default_with("show_while_idle = true", "show_while_idle = false");
    assert!(!parse(&off).unwrap().dictation.show_while_idle);
}

/// P2-2 AC-2: a file written before levels, with `prompt = "v4"` (the old default) and no
/// level, still loads and gets the default level: the owner's installed app moves to it with no
/// hand-editing.
#[test]
fn an_old_file_with_the_old_default_prompt_gets_the_default_level() {
    let old = default_with("level = \"light\"", "prompt = \"v4\"");
    let c = parse(&old).unwrap().cleanup;
    assert_eq!(c.level, Config::default().cleanup.level);
    assert_eq!(c.prompt, None);
}

/// P2-2 AC-3: any other prompt, or `v4` next to a level, is a deliberate override and kept.
#[test]
fn a_chosen_prompt_stays_an_override() {
    let v3 = default_with("level = \"light\"", "prompt = \"v3\"");
    assert_eq!(parse(&v3).unwrap().cleanup.prompt.as_deref(), Some("v3"));
    let both = default_with("level = \"light\"", "level = \"medium\"\nprompt = \"v4\"");
    let c = parse(&both).unwrap().cleanup;
    assert_eq!(c.level, CleanupLevel::Medium);
    assert_eq!(c.prompt.as_deref(), Some("v4"));
}

/// P2-2 AC-4: the three levels parse; anything else is refused with the key named.
#[test]
fn cleanup_levels_parse_and_others_are_refused() {
    for (text, level) in [
        ("none", CleanupLevel::None),
        ("light", CleanupLevel::Light),
        ("medium", CleanupLevel::Medium),
    ] {
        let file = default_with("level = \"light\"", &format!("level = \"{text}\""));
        assert_eq!(parse(&file).unwrap().cleanup.level, level);
    }
    let bad = default_with("level = \"light\"", "level = \"heavy\"");
    let msg = parse(&bad).unwrap_err().to_string();
    assert!(msg.contains("level"), "{msg}");
}

/// P2-2 AC-5: level `none` never calls the cleanup model: every dictation takes the short
/// path (dictionary substitution, a capital and a full stop).
#[test]
fn level_none_sends_every_dictation_down_the_short_path() {
    let none = parse(&default_with("level = \"light\"", "level = \"none\"")).unwrap();
    assert_eq!(Settings::from_config(&none).short_words, usize::MAX);
    let light = Config::default();
    assert_eq!(Settings::from_config(&light).short_words, 4);
}

/// #221: a file written before microphone handling loads with the system default and muting on,
/// and Settings can still save both, adding the line to its section.
#[test]
fn microphone_settings_load_from_an_older_file_and_save_into_it() {
    use hyperme_core::config::set_value;
    let older: String = DEFAULT_CONFIG
        .lines()
        .filter(|l| {
            !l.starts_with("microphones")
                && !l.starts_with("mute_while_dictating")
                && !l.starts_with("built_in_mic_with_bluetooth")
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let config = parse(&older).unwrap();
    assert!(config.dictation.microphones.is_empty());
    assert!(config.dictation.mute_while_dictating);
    // #645, AC-6: the Bluetooth switch is on by default, in an older file too.
    assert!(config.dictation.built_in_mic_with_bluetooth);
    assert!(
        parse(DEFAULT_CONFIG)
            .unwrap()
            .dictation
            .built_in_mic_with_bluetooth
    );
    let off = set_value(&older, "dictation", "built_in_mic_with_bluetooth", "false").unwrap();
    assert!(!parse(&off).unwrap().dictation.built_in_mic_with_bluetooth);

    let text = set_value(
        &older,
        "dictation",
        "microphones",
        r#"["Shure MV7", "AirPods Pro"]"#,
    )
    .unwrap();
    let text = set_value(&text, "dictation", "mute_while_dictating", "false").unwrap();
    let config = parse(&text).unwrap();
    assert_eq!(config.dictation.microphones, ["Shure MV7", "AirPods Pro"]);
    assert!(!config.dictation.mute_while_dictating);
    assert_eq!(config.speech, parse(DEFAULT_CONFIG).unwrap().speech);
}

/// Spec 235, R-4 (IN-2): Keep usage stats is on by default, and a file written before Insights
/// reads as on.
#[test]
fn keep_usage_is_on_by_default_and_for_older_files() {
    assert!(parse(DEFAULT_CONFIG).unwrap().history.keep_usage);
    let before = DEFAULT_CONFIG
        .lines()
        .filter(|l| !l.starts_with("keep_usage"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(parse(&before).unwrap().history.keep_usage);
    let off = default_with("keep_usage = true", "keep_usage = false");
    assert!(!parse(&off).unwrap().history.keep_usage);
}

/// Spec 391, R-6 and AC-17 (QS-4, changed by the owner on 4 December 2026): the quick-sheet
/// shortcut is ⌥Space unless another chord is set, and "off" turns it off; a chord that shares a
/// key with the dictation key or the command key, a held key or a macOS shortcut (⌃⌥Space and
/// ⌃Space switch the input source) is refused, and the error names its own key.
#[test]
fn the_sheet_shortcut_is_option_space_and_refuses_a_clash() {
    let default = Config::default();
    assert_eq!(default.dictation.sheet_hotkey, None);
    assert_eq!(
        default.dictation.sheet_shortcut(),
        Some(Hotkey::Chord {
            modifiers: vec![Modifier::Option],
            key: "space".into()
        })
    );
    assert_eq!(default.dictation.sheet_shortcut_clash(), None);

    let with = |sheet: &str, hotkey: &str| {
        parse(&default_with(
            "hotkey = \"fn\"",
            &format!("hotkey = \"{hotkey}\"\nsheet_hotkey = \"{sheet}\""),
        ))
    };
    assert_eq!(
        with("cmd+shift+k", "fn")
            .unwrap()
            .dictation
            .sheet_shortcut(),
        Some(Hotkey::Chord {
            modifiers: vec![Modifier::Cmd, Modifier::Shift],
            key: "k".into()
        })
    );
    // "off": no shortcut, and nothing to clash with, even beside Right Option.
    let off = with("off", "right_option").unwrap();
    assert_eq!(off.dictation.sheet_hotkey, Some(SheetHotkey::Off));
    assert_eq!(off.dictation.sheet_shortcut(), None);
    assert_eq!(off.dictation.sheet_shortcut_clash(), None);
    // The dictation key's own chord, in any modifier order, and a chord holding Fn with Fn.
    for (sheet, hotkey) in [
        ("option+ctrl+space", "ctrl+option+space"),
        ("fn+ctrl+k", "fn"),
        ("ctrl+option+k", "right_option"),
        ("fn", "right_option"),
        ("cmd+space", "fn"),
        ("ctrl+space", "fn"),
        ("ctrl+option+space", "fn"),
        ("shift+a", "fn"),
        ("fn+k", "right_option"),
    ] {
        let msg = with(sheet, hotkey).unwrap_err().to_string();
        assert!(msg.contains("dictation.sheet_hotkey"), "{sheet:?}: {msg}");
    }
    let command = parse(&default_with(
        "# command_hotkey = \"right_option\"",
        "command_hotkey = \"ctrl+shift+k\"\nsheet_hotkey = \"shift+ctrl+k\"",
    ))
    .unwrap_err()
    .to_string();
    assert!(command.contains("dictation.sheet_hotkey"), "{command}");
    assert!(command.contains("command key"), "{command}");

    // Unset with Right Option as the dictation key: the file still loads, and the default is
    // known to clash, so it is not listened to.
    let right = parse(&default_with(
        "hotkey = \"fn\"",
        "hotkey = \"right_option\"",
    ))
    .unwrap();
    assert_eq!(right.dictation.sheet_hotkey, None);
    assert_eq!(
        right.dictation.sheet_shortcut_clash(),
        Some("dictation key")
    );
}

/// Issue 1025, AC-2 and AC-3: speech expects English and Spanish by default, in a file written
/// before the switch too, and Settings can turn it off, adding the line to `[speech]`.
#[test]
fn issue1025_english_and_spanish_only_is_on_by_default_and_can_be_turned_off() {
    use hyperme_core::config::set_value;
    assert!(
        parse(DEFAULT_CONFIG)
            .unwrap()
            .speech
            .english_and_spanish_only
    );
    let older: String = DEFAULT_CONFIG
        .lines()
        .filter(|l| !l.starts_with("english_and_spanish_only"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(parse(&older).unwrap().speech.english_and_spanish_only);
    let off = set_value(&older, "speech", "english_and_spanish_only", "false").unwrap();
    assert!(!parse(&off).unwrap().speech.english_and_spanish_only);
}

/// Spec 507, section 9 (AC-1): deep tasks are off unless the file turns them on, and a project
/// needs only a name and a folder.
#[test]
fn deep_runs_are_off_and_a_project_has_its_defaults() {
    let config = parse(DEFAULT_CONFIG).unwrap();
    assert!(!config.deep_runs.enabled);
    assert!(config.deep_runs.usable().is_empty());

    let project = "[[deep_runs.projects]]\nname = \"Sample\"\nfolders = [\"~/work/sample\"]\n";
    let with = |switch: &str, project: &str| {
        let text = DEFAULT_CONFIG.replacen(
            "[deep_runs]\nenabled = false",
            &format!("[deep_runs]\nenabled = {switch}\n{project}"),
            1,
        );
        assert_ne!(text, DEFAULT_CONFIG);
        parse(&text)
    };
    assert!(
        with("false", project)
            .unwrap()
            .deep_runs
            .usable()
            .is_empty()
    );
    let on = with("true", project).unwrap();
    let [sample] = on.deep_runs.usable() else {
        panic!("{:?}", on.deep_runs);
    };
    assert_eq!(sample.agent, "claude-code");
    assert_eq!(sample.model, "sonnet");
    assert_eq!(sample.mcp_config, ["~/.claude.json"]);
    assert_eq!((sample.budget_usd, sample.max_turns), (1.0, 40));
    assert_eq!((sample.time_limit_min, sample.keep_thread), (10, true));

    let named = |n: usize| format!("[[deep_runs.projects]]\nname = \"P{n}\"\nfolders = [\"/p\"]\n");
    for (wrong, says) in [
        (project.replace("~/work", "work"), "whole paths"),
        (project.replace("[\"~/work/sample\"]", "[]"), "whole paths"),
        (project.replace("Sample", " "), "empty"),
        (format!("{project}{project}"), "another project"),
        (format!("{project}agent = \"other\"\n"), "claude-code"),
        (format!("{project}budget_usd = 0.0\n"), "more than 0"),
        (format!("{project}time_limit_min = 0\n"), "from 1 to"),
        (format!("{project}max_turn = 3\n"), "max_turn"),
        ((0..5).map(named).collect(), "at most 4"),
    ] {
        let error = with("true", &wrong).unwrap_err().to_string();
        assert!(error.contains(says), "{wrong}: {error}");
    }
}
