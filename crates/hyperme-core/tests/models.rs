//! Spec 560, slice 1a: the merged catalogue, roles, `[models]` and the move of an older file's
//! models into it. Tests cite `specs/560-provider-layer/spec.md`.

use std::collections::BTreeSet;
use std::path::Path;

use hyperme_core::config::{
    Config, DEFAULT_CONFIG, ModelEntry, Protocol, ReasoningWire, Role, Task, choose_task_model,
    cleanup_wire, migrate_models,
};

/// The default file as it was before spec 560: models under `[commands]` and `[answers]`.
const BEFORE: &str = include_str!("fixtures/config-before-560.toml");

fn parse(text: &str) -> Result<Config, String> {
    Config::parse(text, Path::new("config.toml")).map_err(|e| e.to_string())
}

/// Sets `key = value` on the line that sets it in `[section]`, as a hand edit would.
fn set_in(text: &str, section: &str, key: &str, value: &str) -> String {
    let mut current = String::new();
    let mut done = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                current = trimmed.trim_matches(['[', ']']).to_owned();
            } else if current == section
                && !done
                && trimmed
                    .split_once('=')
                    .is_some_and(|(k, _)| k.trim() == key)
            {
                done = true;
                return format!("{key} = {value}");
            }
            line.to_owned()
        })
        .collect();
    assert!(done, "no {key} in [{section}]");
    lines.join("\n") + "\n"
}

/// The text without `[section]` and its lines.
fn without(text: &str, section: &str) -> String {
    let mut inside = false;
    text.lines()
        .filter(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                inside = trimmed == format!("[{section}]");
            }
            !inside
        })
        .map(|l| format!("{l}\n"))
        .collect()
}

/// A task's provider, model and level, as resolved.
fn resolved(config: &Config, task: Task) -> (String, String, Option<String>) {
    let t = config.task(task);
    (t.provider, t.model, t.reasoning)
}

fn owned(provider: &str, model: &str, reasoning: Option<&str>) -> (String, String, Option<String>) {
    (
        provider.to_owned(),
        model.to_owned(),
        reasoning.map(str::to_owned),
    )
}

/// The owner's file (R-32a): Voice commands on Claude Haiku through the Messages API, no
/// `[answers]`.
fn owners(effort: &str) -> String {
    let text = set_in(BEFORE, "commands", "provider", "\"anthropic-messages\"");
    let text = set_in(&text, "commands", "model", "\"claude-haiku-5-5\"");
    let text = set_in(
        &text,
        "commands",
        "reasoning_effort",
        &format!("\"{effort}\""),
    );
    without(&text, "answers")
}

/// One older file: what its requests carried before spec 560, read from the old file by the
/// old build's rules (written out by hand here, not computed by the migration), and the
/// sections the move should write.
struct Case {
    name: &'static str,
    text: String,
    /// The old request's reasoning for commands, and for questions and mail (one `[answers]`).
    old_commands: ReasoningWire,
    old_answers: ReasoningWire,
    /// `[models.default]` and `[models.commands]` written, as provider, model, level.
    default: Option<(&'static str, &'static str, Option<&'static str>)>,
    commands: Option<(&'static str, &'static str, Option<&'static str>)>,
    /// A line the move records beyond the keys it moved (R-32: an effort a model cannot take).
    note: Option<&'static str>,
}

/// Sets the old `[commands]` provider, model and effort.
fn commands_on(text: &str, provider: &str, model: &str, effort: &str) -> String {
    let text = set_in(text, "commands", "provider", &format!("\"{provider}\""));
    let text = set_in(&text, "commands", "model", &format!("\"{model}\""));
    set_in(
        &text,
        "commands",
        "reasoning_effort",
        &format!("\"{effort}\""),
    )
}

fn effort(word: &str) -> ReasoningWire {
    ReasoningWire::Effort(word.to_owned())
}

fn cases() -> Vec<Case> {
    let groq_low = Some(("groq", "openai/gpt-oss-20b", Some("low")));
    // The default file before spec 560 sent gpt-oss `reasoning_effort: low` for both.
    let low = || effort("low");
    vec![
        // R-32a: Haiku "off" on the Messages API was `thinking: disabled`.
        Case {
            name: "the owner's file, off",
            text: owners("off"),
            old_commands: ReasoningWire::Disabled,
            old_answers: low(),
            default: None,
            commands: Some(("anthropic", "claude-haiku-5-5", Some("off"))),
            note: None,
        },
        // R-32a, after his answer to Q-6: adaptive thinking at low.
        Case {
            name: "the owner's file, low",
            text: owners("low"),
            old_commands: ReasoningWire::Adaptive("low".to_owned()),
            old_answers: low(),
            default: None,
            commands: Some(("anthropic", "claude-haiku-5-5", Some("low"))),
            note: None,
        },
        Case {
            name: "the shipped default",
            text: BEFORE.to_owned(),
            old_commands: low(),
            old_answers: low(),
            default: groq_low,
            commands: None,
            note: None,
        },
        // Responses with `reasoning.effort: none`.
        Case {
            name: "commands on openai-responses, none",
            text: commands_on(BEFORE, "openai-responses", "gpt-6-luna", "none"),
            old_commands: effort("none"),
            old_answers: low(),
            default: groq_low,
            commands: Some(("openai", "gpt-6-luna", Some("off"))),
            note: None,
        },
        // Messages with `thinking: between_tools`.
        Case {
            name: "Sonnet on between-tools",
            text: commands_on(
                BEFORE,
                "anthropic-messages",
                "claude-sonnet-5-5",
                "between-tools",
            ),
            old_commands: ReasoningWire::BetweenTools,
            old_answers: low(),
            default: groq_low,
            commands: Some(("anthropic", "claude-sonnet-5-5", Some("off"))),
            note: None,
        },
        // "off" on chat completions sent no field; gpt-oss takes no "off" (R-11c).
        Case {
            name: "answers on gpt-oss with off",
            text: set_in(BEFORE, "answers", "reasoning_effort", "\"off\""),
            old_commands: low(),
            old_answers: ReasoningWire::Omit,
            default: Some(("groq", "openai/gpt-oss-20b", None)),
            commands: groq_low,
            note: None,
        },
        Case {
            name: "commands on gpt-oss with off, answers on low",
            text: set_in(BEFORE, "commands", "reasoning_effort", "\"off\""),
            old_commands: ReasoningWire::Omit,
            old_answers: low(),
            default: groq_low,
            commands: Some(("groq", "openai/gpt-oss-20b", None)),
            note: None,
        },
        Case {
            name: "commands on gpt-oss with off, no answers",
            text: without(
                &set_in(BEFORE, "commands", "reasoning_effort", "\"off\""),
                "answers",
            ),
            old_commands: ReasoningWire::Omit,
            old_answers: low(),
            default: None,
            commands: Some(("groq", "openai/gpt-oss-20b", None)),
            note: None,
        },
        // The old `openai` entry spoke chat completions: "off" sent no field.
        Case {
            name: "commands on the old openai chat entry, Luna off",
            text: commands_on(BEFORE, "openai", "gpt-6-luna", "off"),
            old_commands: ReasoningWire::Omit,
            old_answers: low(),
            default: groq_low,
            commands: Some(("openai", "gpt-6-luna", None)),
            note: None,
        },
        Case {
            name: "commands on openrouter, Luna off",
            text: commands_on(BEFORE, "openrouter", "openai/gpt-6-luna", "off"),
            old_commands: ReasoningWire::Omit,
            old_answers: low(),
            default: groq_low,
            commands: Some(("openrouter", "openai/gpt-6-luna", None)),
            note: None,
        },
        Case {
            name: "answers set, commands equal",
            text: ["commands", "answers"]
                .iter()
                .fold(BEFORE.to_owned(), |t, s| {
                    let t = set_in(&t, s, "provider", "\"openai\"");
                    set_in(&t, s, "model", "\"gpt-6-luna\"")
                }),
            old_commands: low(),
            old_answers: low(),
            default: Some(("openai", "gpt-6-luna", Some("low"))),
            commands: None,
            note: None,
        },
        // A header with a trailing comment is still found.
        Case {
            name: "a commented header",
            text: owners("low").replacen("[commands]\n", "[commands]  # mine\n", 1),
            old_commands: ReasoningWire::Adaptive("low".to_owned()),
            old_answers: low(),
            default: None,
            commands: Some(("anthropic", "claude-haiku-5-5", Some("low"))),
            note: None,
        },
    ]
}

/// The `[models.<key>]` section of `text`, as provider, model and level.
fn section(text: &str, key: &str) -> Option<(String, String, Option<String>)> {
    let table: toml::Table = toml::from_str(text).unwrap();
    let m = table.get("models")?.get(key)?;
    let s = |k: &str| m.get(k).and_then(|v| v.as_str()).map(str::to_owned);
    Some((s("provider")?, s("model")?, s("reasoning")))
}

/// Moves `text` and checks what every move keeps: the sections written, the old keys commented
/// out under a note and every other line kept, `[cleanup]` untouched, nothing left unknown, the
/// in-memory reading of the old file (R-33c) sending what the written one sends, and a second
/// move doing nothing (R-33a). Returns the moved config and the keys moved.
fn moved(case: &Case) -> (Config, Vec<String>) {
    let name = case.name;
    let before = parse(&case.text).unwrap_or_else(|e| panic!("{name}: {e}"));
    let migration = migrate_models(&case.text)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
        .unwrap_or_else(|| panic!("{name}: nothing moved"));
    let after = parse(&migration.text).unwrap_or_else(|e| panic!("{name}: {e}"));
    let expect = |m: Option<(&str, &str, Option<&str>)>| m.map(|(p, m, r)| owned(p, m, r));
    assert_eq!(
        section(&migration.text, "default"),
        expect(case.default),
        "{name}"
    );
    assert_eq!(
        section(&migration.text, "commands"),
        expect(case.commands),
        "{name}"
    );
    for task in Task::ALL {
        assert_eq!(
            before.task_wire(task),
            after.task_wire(task),
            "{name}: {task:?}"
        );
        assert_eq!(
            resolved(&before, task),
            resolved(&after, task),
            "{name}: {task:?}"
        );
    }
    assert_eq!(before.cleanup, after.cleanup, "{name}: cleanup changed");
    assert_eq!(
        before.cleanup_fallback(),
        after.cleanup_fallback(),
        "{name}"
    );
    let lines: BTreeSet<&str> = migration.text.lines().collect();
    for line in case.text.lines() {
        let commented = format!("# {}", line.trim_start());
        assert!(
            lines.contains(line) || lines.contains(commented.as_str()),
            "{name}: lost {line:?}"
        );
    }
    assert!(migration.text.contains("by HyperMe (spec 560)."), "{name}");
    assert!(
        after.unknown_keys().is_empty(),
        "{name}: {:?}",
        after.unknown_keys()
    );
    assert_eq!(migrate_models(&migration.text).unwrap(), None, "{name}");
    (after, migration.moved)
}

/// AC-1 (R-32, R-32a, R-33): each older file becomes the expected one, and every task sends the
/// reasoning the old build sent for it, as the old file's rules give it: the same field, or
/// across a change of protocol the same level (R-32).
#[test]
fn ac1_older_files_move_to_models_with_the_same_requests() {
    for case in cases() {
        let (after, keys) = moved(&case);
        let name = case.name;
        assert_eq!(after.task_wire(Task::Commands), case.old_commands, "{name}");
        assert_eq!(after.task_wire(Task::Chat), case.old_answers, "{name}");
        assert_eq!(after.task_wire(Task::Email), case.old_answers, "{name}");
        assert!(
            keys.iter()
                .all(|k| k.starts_with("commands.") || k.starts_with("answers.")),
            "{name}: {keys:?}"
        );
        if let Some(note) = case.note {
            assert!(keys.iter().any(|k| k == note), "{name}: {keys:?}");
        }
    }
}

/// AC-1 (R-32): an effort on a catalogue model that takes no level cannot be kept: it is
/// dropped, and the keys moved say so, for the log line.
#[test]
fn ac1_an_effort_a_model_cannot_take_is_dropped_and_said() {
    let case = Case {
        name: "commands on gemini-3.5-flash-lite at low",
        text: commands_on(BEFORE, "gemini", "gemini-3.5-flash-lite", "low"),
        old_commands: effort("low"),
        old_answers: effort("low"),
        default: Some(("groq", "openai/gpt-oss-20b", Some("low"))),
        commands: Some(("gemini", "gemini-3.5-flash-lite", None)),
        note: Some("commands.reasoning_effort dropped: gemini-3.5-flash-lite takes no level low"),
    };
    // `moved` compares the in-memory reading of the old file, which drops it the same way.
    let (after, keys) = moved(&case);
    assert!(
        keys.iter().any(|k| Some(k.as_str()) == case.note),
        "{keys:?}"
    );
    assert_eq!(after.task_wire(Task::Commands), ReasoningWire::Omit);
    assert_ne!(after.task_wire(Task::Commands), case.old_commands);
    assert_eq!(after.task_wire(Task::Chat), case.old_answers);
}

/// AC-1 (R-33): CRLF line endings and trailing blank lines stay as they were.
#[test]
fn ac1_line_endings_and_trailing_lines_stay() {
    let text = format!("{}\n\n", owners("low")).replace('\n', "\r\n");
    let migration = migrate_models(&text).unwrap().unwrap();
    assert!(
        !migration.text.replace("\r\n", "").contains('\n'),
        "a bare LF"
    );
    assert!(
        migration.text.ends_with("reasoning = \"low\"\r\n\r\n\r\n"),
        "{:?}",
        &migration.text[migration.text.len() - 60..]
    );
}

/// AC-1, AC-2 (R-32, R-33c): an older file that loaded before still loads. An effort the old
/// build sent as written but that is no level the model takes (a typed model's raw `none`, a
/// word a catalogue model does not list) is dropped and said so; only what the old build also
/// refused fails, named by the user's own key.
#[test]
fn ac1_old_efforts_no_model_takes_are_dropped_and_the_file_loads() {
    for (name, text, note) in [
        (
            "a typed model on groq with none",
            commands_on(BEFORE, "groq", "my-typed-model", "none"),
            "commands.reasoning_effort dropped: my-typed-model takes no level none",
        ),
        (
            "gpt-oss with a word it does not list",
            set_in(BEFORE, "commands", "reasoning_effort", "\"minimal\""),
            "commands.reasoning_effort dropped: openai/gpt-oss-20b takes no level minimal",
        ),
    ] {
        let before = parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(before.task(Task::Commands).reasoning, None, "{name}");
        let migration = migrate_models(&text).unwrap().unwrap();
        assert!(
            migration.moved.iter().any(|k| k == note),
            "{name}: {:?}",
            migration.moved
        );
        let after = parse(&migration.text).unwrap();
        assert_eq!(
            after.task_wire(Task::Commands),
            ReasoningWire::Omit,
            "{name}"
        );
        assert_eq!(
            before.task_wire(Task::Chat),
            after.task_wire(Task::Chat),
            "{name}"
        );
    }
    let error = parse(&set_in(BEFORE, "commands", "provider", "\"speechmatics\"")).unwrap_err();
    assert!(error.contains("[commands] provider"), "{error}");
}

/// AC-1 (R-32a), the owner's file to the letter: the old lines commented out under the note,
/// and the new section at the end.
#[test]
fn ac1_the_owners_file_reads_as_expected() {
    let migration = migrate_models(&owners("off")).unwrap().unwrap();
    assert!(
        migration.text.contains(
            "# Moved to [models.commands] by HyperMe (spec 560).\n\
             # provider = \"anthropic-messages\"\n\
             # model = \"claude-haiku-5-5\"\n"
        ),
        "{}",
        migration.text
    );
    assert!(migration.text.contains("# reasoning_effort = \"off\"\n"));
    assert!(migration.text.ends_with(
        "\n# Moved here from [commands] by HyperMe (spec 560).\n[models.commands]\n\
         provider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\nreasoning = \"off\"\n"
    ));
    assert!(!migration.text.contains("[models.default]"));
    assert_eq!(
        migration.moved,
        [
            "commands.provider",
            "commands.model",
            "commands.reasoning_effort"
        ]
    );
}

/// AC-2 (R-33a, R-33b, R-33c): a file already on `[models]` is left alone; one with both shapes
/// uses `[models]` and reports the old keys as unknown; one that cannot be read is not touched.
#[test]
fn ac2_migrated_mixed_and_broken_files_are_left_alone() {
    assert_eq!(migrate_models(DEFAULT_CONFIG).unwrap(), None);

    let both = DEFAULT_CONFIG.replacen(
        "[commands]\n",
        "[commands]\nprovider = \"openai\"\nmodel = \"gpt-6-luna\"\n",
        1,
    );
    let config = parse(&both).unwrap();
    assert_eq!(config.task(Task::Commands).provider, "groq");
    let unknown: Vec<&str> = config
        .unknown_keys()
        .iter()
        .map(|u| u.key.as_str())
        .collect();
    assert_eq!(unknown, ["commands.provider", "commands.model"]);
    assert!(config.unknown_keys()[0].line.is_some());
    assert_eq!(migrate_models(&both).unwrap(), None);

    assert!(migrate_models("not = [valid").is_err());
    let invalid = set_in(BEFORE, "commands", "deadline_ms", "1");
    assert!(migrate_models(&invalid).is_err());
}

/// AC-2 (R-34): a user's own entry named `anthropic-messages` keeps winning, and the move keeps
/// its references.
#[test]
fn ac2_a_users_own_entry_keeps_its_references() {
    let own = "\n[providers.anthropic-messages]\nname = \"My Claude\"\n\
               protocol = \"anthropic-messages\"\nendpoint = \"https://claude.example.com/v1\"\n\
               roles = [\"commands\"]\n";
    let text = format!("{}{own}", owners("low"));
    let migration = migrate_models(&text).unwrap().unwrap();
    let commands = section(&migration.text, "commands").unwrap();
    assert_eq!(
        commands,
        owned("anthropic-messages", "claude-haiku-5-5", Some("low"))
    );
    let after = parse(&migration.text).unwrap();
    assert_eq!(
        after.task(Task::Commands).endpoint,
        "https://claude.example.com/v1"
    );
}

/// AC-3 (R-18, R-30, R-50): one catalogue entry per language-model provider; each menu lists a
/// provider once; a file's `roles = ["commands"]` reads as tasks.
#[test]
fn ac3_one_entry_per_provider_and_commands_reads_as_tasks() {
    let config = Config::default();
    let language: BTreeSet<&str> = config
        .providers
        .iter()
        .filter(|(_, e)| e.roles.contains(&Role::Cleanup) || e.roles.contains(&Role::Commands))
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(
        language,
        BTreeSet::from([
            "anthropic",
            "gemini",
            "groq",
            "local",
            "openai",
            "openrouter"
        ])
    );
    for role in [Role::Speech, Role::Cleanup, Role::Commands] {
        let names: Vec<&str> = config
            .providers_for(role)
            .map(|(_, e)| e.name.as_str())
            .collect();
        let unique: BTreeSet<&str> = names.iter().copied().collect();
        assert_eq!(names.len(), unique.len(), "{role:?}: {names:?}");
    }

    for roles in ["[\"commands\"]", "[\"tasks\"]"] {
        let text = format!(
            "{DEFAULT_CONFIG}\n[providers.mine]\nname = \"Mine\"\nprotocol = \"openai-chat\"\n\
             endpoint = \"https://mine.example.com/v1\"\nroles = {roles}\n"
        );
        let config = parse(&text).unwrap();
        assert_eq!(config.provider("mine").unwrap().roles, [Role::Commands]);
        assert!(
            config
                .providers_for(Role::Commands)
                .any(|(id, _)| id == "mine")
        );
    }
}

/// AC-4 (R-12, R-13, R-19, R-21a): the config check takes the default model on Anthropic and
/// OpenAI; refuses a level the catalogue model does not list, naming the section, the model and
/// its levels; refuses an override with a provider and no model; and takes any shared word on a
/// model the catalogue does not list.
#[test]
fn ac4_the_config_check_on_models() {
    let with = |models: &str| {
        let text = without(DEFAULT_CONFIG, "models.default");
        parse(&format!("{text}\n{models}"))
    };
    for (provider, model) in [("anthropic", "claude-haiku-5-5"), ("openai", "gpt-6-luna")] {
        let config = with(&format!(
            "[models.default]\nprovider = \"{provider}\"\nmodel = \"{model}\"\nreasoning = \"low\"\n"
        ))
        .unwrap();
        assert_eq!(config.task(Task::Email).provider, provider);
    }

    let two_levels = "[providers.mine]\nname = \"Mine\"\nprotocol = \"openai-chat\"\n\
                      endpoint = \"https://mine.example.com/v1\"\nroles = [\"tasks\"]\n\
                      [[providers.mine.models]]\nid = \"small-1\"\ntools = true\n\
                      reasoning = [\"off\", \"low\"]\n";
    let error = with(&format!(
        "[models.default]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         [models.chat]\nprovider = \"mine\"\nmodel = \"small-1\"\nreasoning = \"high\"\n{two_levels}"
    ))
    .unwrap_err();
    assert!(
        error.contains("models.chat") && error.contains("small-1") && error.contains("off, low"),
        "{error}"
    );

    let error = with(
        "[models.default]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         [models.email]\nprovider = \"anthropic\"\n",
    )
    .unwrap_err();
    assert!(error.contains("models.email"), "{error}");

    let config = with(
        "[models.default]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         [models.chat]\nprovider = \"anthropic\"\nmodel = \"claude-unlisted-9\"\nreasoning = \"max\"\n",
    )
    .unwrap();
    assert_eq!(config.task(Task::Chat).reasoning.as_deref(), Some("max"));
    // R-19: chat is checked as a task, so a provider that can do tasks but not cleanup is fine.
    let only_tasks = with(&format!(
        "[models.default]\nprovider = \"mine\"\nmodel = \"small-1\"\nreasoning = \"low\"\n{two_levels}"
    ))
    .unwrap();
    assert_eq!(only_tasks.task(Task::Chat).provider, "mine");
}

/// R-21b, R-21c (AC-16's resolver, which this slice builds): an override without a level sends
/// none, so the provider decides; it never takes the default's endpoint. Switch model (R-26)
/// keeps a level the new model takes.
#[test]
fn an_override_without_a_level_sends_none_and_not_the_defaults_endpoint() {
    let text = without(DEFAULT_CONFIG, "models.default");
    let config = parse(&format!(
        "{text}\n[models.default]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         reasoning = \"medium\"\nendpoint = \"https://proxy.example.com/v1\"\n\
         [models.chat]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\nreasoning = \"medium\"\n\
         [models.email]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n"
    ))
    .unwrap();
    let email = config.task(Task::Email);
    assert_eq!(email.reasoning, None);
    assert_eq!(config.task_wire(Task::Email), ReasoningWire::Omit);
    assert_eq!(email.endpoint, "https://api.groq.com/openai/v1");
    assert_eq!(
        config.task(Task::Chat).endpoint,
        "https://api.anthropic.com/v1"
    );
    assert_eq!(
        config.task(Task::Commands).endpoint,
        "https://proxy.example.com/v1"
    );
    assert_eq!(
        config
            .task_with_model(Task::Chat, "claude-sonnet-5-5")
            .reasoning
            .as_deref(),
        Some("medium")
    );
}

/// AC-1, AC-2 (R-19 as the old build read it): `[answers]` was checked against the cleanup role,
/// so an older file with answers on the server on this Mac (or a cleanup server added in
/// Settings) still loads, moves to `[models.default]` there, and resolves the same; commands
/// keep needing a provider that does tasks.
#[test]
fn ac1_answers_on_a_cleanup_only_provider_still_load_and_move() {
    let text = set_in(
        &set_in(BEFORE, "answers", "provider", "\"local\""),
        "answers",
        "model",
        "\"llama3.2\"",
    );
    let before = parse(&text).unwrap();
    let migration = migrate_models(&text).unwrap().unwrap();
    assert_eq!(
        section(&migration.text, "default"),
        Some(owned("local", "llama3.2", Some("low")))
    );
    let after = parse(&migration.text).unwrap();
    for task in Task::ALL {
        assert_eq!(resolved(&before, task), resolved(&after, task), "{task:?}");
        assert_eq!(before.task_wire(task), after.task_wire(task), "{task:?}");
    }
    assert_eq!(after.task(Task::Chat).provider, "local");
    assert_eq!(after.task(Task::Commands).provider, "groq");

    let commands_on_local = format!(
        "{}\n[models.commands]\nprovider = \"local\"\nmodel = \"llama3.2\"\n",
        DEFAULT_CONFIG
    );
    let error = parse(&commands_on_local).unwrap_err();
    assert!(error.contains("models.commands.provider"), "{error}");
}

/// Spec 560, AC-30 (R-24, R-35): cleanup's `reasoning_effort` keeps the meaning it had over chat
/// completions on every protocol. `off` sends no field and another word goes as written on chat
/// completions and Responses (Luna's `none` too); on Messages every word sends the model's way of
/// not thinking, as Claude through the compatibility layer never thought, and a model that
/// cannot stop thinking gets no field.
#[test]
fn ac30_cleanup_words_keep_their_meaning_on_each_protocol() {
    let config = Config::default();
    let listed = |provider: &str, model: &str| config.listed_model(provider, model);
    let effort = |word: &str| ReasoningWire::Effort(word.to_owned());
    let oss = listed("groq", "openai/gpt-oss-20b");
    assert_eq!(
        cleanup_wire(Protocol::OpenaiChat, oss, "low"),
        effort("low")
    );
    assert_eq!(
        cleanup_wire(Protocol::OpenaiChat, oss, "off"),
        ReasoningWire::Omit
    );
    assert_eq!(
        cleanup_wire(Protocol::OpenaiChat, None, "none"),
        effort("none")
    );
    let luna = listed("openai", "gpt-6-luna");
    assert_eq!(
        cleanup_wire(Protocol::OpenaiResponses, luna, "low"),
        effort("low")
    );
    assert_eq!(
        cleanup_wire(Protocol::OpenaiResponses, luna, "none"),
        effort("none")
    );
    assert_eq!(
        cleanup_wire(Protocol::OpenaiResponses, luna, "off"),
        ReasoningWire::Omit
    );
    let haiku = listed("anthropic", "claude-haiku-5-5");
    let sonnet = listed("anthropic", "claude-sonnet-5-5");
    for word in ["off", "low"] {
        assert_eq!(
            cleanup_wire(Protocol::AnthropicMessages, haiku, word),
            ReasoningWire::Disabled
        );
        assert_eq!(
            cleanup_wire(Protocol::AnthropicMessages, sonnet, word),
            ReasoningWire::BetweenTools
        );
        // #641 i5: a model outside the catalogue gets no thinking field, which it cannot refuse.
        assert_eq!(
            cleanup_wire(Protocol::AnthropicMessages, None, word),
            ReasoningWire::Omit
        );
    }
    let always_thinks = ModelEntry {
        reasoning: vec!["low".to_owned(), "high".to_owned()],
        ..ModelEntry::named("claude-opus-5-5")
    };
    assert_eq!(
        cleanup_wire(Protocol::AnthropicMessages, Some(&always_thinks), "off"),
        ReasoningWire::Omit
    );
}

/// Spec 1293, R-27: with no model of its own, a meeting's notes take cleanup's provider, model and
/// address, not the default of the other tasks; a level alone sets the level of that model; and
/// picking the default of the others is kept in the file, since here it is a pick.
#[test]
fn meeting_notes_take_the_cleanup_model() {
    let text = set_in(
        DEFAULT_CONFIG,
        "models.default",
        "provider",
        "\"anthropic\"",
    );
    let text = set_in(&text, "models.default", "model", "\"claude-haiku-5-5\"");
    let config = parse(&text).unwrap();
    let notes = config.task(Task::MeetingNotes);
    assert_eq!(config.task(Task::Email).provider, "anthropic");
    assert_eq!(
        (notes.provider.as_str(), notes.model.as_str()),
        ("groq", "openai/gpt-oss-20b")
    );
    assert_eq!(notes.endpoint, "https://api.groq.com/openai/v1");
    assert_eq!(notes.reasoning.as_deref(), Some("low"));

    let level = parse(&format!(
        "{text}\n[models.meeting_notes]\nreasoning = \"high\"\n"
    ));
    let notes = level.unwrap().task(Task::MeetingNotes);
    assert_eq!(
        (notes.provider.as_str(), notes.reasoning.as_deref()),
        ("groq", Some("high"))
    );

    let pick = |provider, model| {
        choose_task_model(&text, Task::MeetingNotes, provider, model, Some("low")).unwrap()
    };
    let own = parse(&pick("anthropic", "claude-haiku-5-5")).unwrap();
    assert_eq!(own.task(Task::MeetingNotes).provider, "anthropic");
    assert!(!pick("groq", "openai/gpt-oss-20b").contains("[models.meeting_notes]"));
}

/// A cleanup level that is no level of a task leaves the field out, and the file still loads.
#[test]
fn a_cleanup_word_that_is_no_level_is_left_out() {
    for word in ["off", "none"] {
        let text = set_in(DEFAULT_CONFIG, "cleanup", "model", "\"not/listed\"");
        let text = set_in(&text, "cleanup", "reasoning_effort", &format!("\"{word}\""));
        let config = parse(&text).unwrap();
        assert_eq!(config.task(Task::MeetingNotes).reasoning, None, "{word}");
    }
}
