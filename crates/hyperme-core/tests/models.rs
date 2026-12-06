//! Spec 560, slice 1a: the merged catalogue, roles, `[models]` and the move of an older file's
//! models into it. Tests cite `specs/560-provider-layer/spec.md`.

use std::collections::BTreeSet;
use std::path::Path;

use hyperme_core::config::{Config, DEFAULT_CONFIG, Role, Task, migrate_models};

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

struct Case {
    name: &'static str,
    text: String,
    /// `[models.default]` and `[models.commands]` written, as provider, model, level.
    default: Option<(&'static str, &'static str, Option<&'static str>)>,
    commands: Option<(&'static str, &'static str, Option<&'static str>)>,
}

fn cases() -> Vec<Case> {
    let groq_low = Some(("groq", "openai/gpt-oss-20b", Some("low")));
    vec![
        // R-32a: Haiku "off" was `thinking: disabled` on Messages; "off" on Haiku sends the same.
        Case {
            name: "the owner's file, off",
            text: owners("off"),
            default: None,
            commands: Some(("anthropic", "claude-haiku-5-5", Some("off"))),
        },
        // R-32a, after his answer to Q-6: adaptive thinking at low, the same in both.
        Case {
            name: "the owner's file, low",
            text: owners("low"),
            default: None,
            commands: Some(("anthropic", "claude-haiku-5-5", Some("low"))),
        },
        // The shipped default: the default model is what both sections held; no override.
        Case {
            name: "the shipped default",
            text: BEFORE.to_owned(),
            default: groq_low,
            commands: None,
        },
        // `reasoning.effort: none` on Responses; Luna's "off" sends `none` (its reasoning_off).
        Case {
            name: "commands on openai-responses, none",
            text: set_in(
                &set_in(
                    &set_in(BEFORE, "commands", "provider", "\"openai-responses\""),
                    "commands",
                    "model",
                    "\"gpt-6-luna\"",
                ),
                "commands",
                "reasoning_effort",
                "\"none\"",
            ),
            default: groq_low,
            commands: Some(("openai", "gpt-6-luna", Some("off"))),
        },
        // `thinking: between_tools`; Sonnet's "off" sends the same (its reasoning_off).
        Case {
            name: "Sonnet on between-tools",
            text: set_in(
                &set_in(
                    &set_in(BEFORE, "commands", "provider", "\"anthropic-messages\""),
                    "commands",
                    "model",
                    "\"claude-sonnet-5-5\"",
                ),
                "commands",
                "reasoning_effort",
                "\"between-tools\"",
            ),
            default: groq_low,
            commands: Some(("anthropic", "claude-sonnet-5-5", Some("off"))),
        },
        // R-11c: gpt-oss with "off" sent no field and cannot stop thinking: no level, so still
        // no field. Commands kept the default file's low, so they get their own section.
        Case {
            name: "Groq gpt-oss with off",
            text: set_in(BEFORE, "answers", "reasoning_effort", "\"off\""),
            default: Some(("groq", "openai/gpt-oss-20b", None)),
            commands: groq_low,
        },
        // `[answers]` set and `[commands]` equal to it: one default, no override.
        Case {
            name: "answers set, commands equal",
            text: ["commands", "answers"]
                .iter()
                .fold(BEFORE.to_owned(), |t, s| {
                    let t = set_in(&t, s, "provider", "\"openai\"");
                    set_in(&t, s, "model", "\"gpt-6-luna\"")
                }),
            default: Some(("openai", "gpt-6-luna", Some("low"))),
            commands: None,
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

/// AC-1 (R-32, R-32a, R-33): each older file becomes the expected one, its comments and other
/// lines kept and the old keys commented out under a line saying where they went; every task
/// and `[cleanup]` resolve to the same provider, model and level before and after, and the
/// in-memory reading of the old file (R-33c) agrees with the written one.
#[test]
fn ac1_older_files_move_to_models_with_the_same_requests() {
    for case in cases() {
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
                resolved(&before, task),
                resolved(&after, task),
                "{name}: {task:?}"
            );
            let want = match task {
                Task::Commands => case.commands.or(case.default),
                Task::Chat | Task::Email => case.default,
            }
            .map_or_else(
                || owned("groq", "openai/gpt-oss-20b", Some("low")),
                |(p, m, r)| owned(p, m, r),
            );
            assert_eq!(resolved(&after, task), want, "{name}: {task:?}");
        }
        assert_eq!(before.cleanup, after.cleanup, "{name}: cleanup changed");
        assert_eq!(
            before.cleanup_fallback(),
            after.cleanup_fallback(),
            "{name}"
        );

        // Every line stays, the old keys as comments; nothing old is left switched on.
        let lines: BTreeSet<&str> = migration.text.lines().collect();
        for line in case.text.lines() {
            let moved = ["provider", "model", "endpoint", "reasoning_effort"]
                .iter()
                .any(|k| {
                    line.split_once('=')
                        .is_some_and(|(key, _)| key.trim() == *k)
                })
                && !line.trim_start().starts_with('#');
            let kept = if moved {
                format!("# {}", line.trim_start())
            } else {
                line.to_owned()
            };
            if moved {
                // Only keys of [commands] and [answers] are moved; [speech] and [cleanup] keep
                // theirs.
                assert!(
                    lines.contains(kept.as_str()) || lines.contains(line),
                    "{name}: {line}"
                );
            } else {
                assert!(lines.contains(kept.as_str()), "{name}: lost {line:?}");
            }
        }
        assert!(
            migration
                .moved
                .iter()
                .all(|k| k.starts_with("commands.") || k.starts_with("answers.")),
            "{name}: {:?}",
            migration.moved
        );
        assert!(migration.text.contains("by HyperMe (spec 560)."), "{name}");
        assert!(
            after.unknown_keys().is_empty(),
            "{name}: {:?}",
            after.unknown_keys()
        );
        // Once is enough (R-33a).
        assert_eq!(migrate_models(&migration.text).unwrap(), None, "{name}");
    }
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

/// R-21b, R-21c (AC-16's resolver, which this slice builds): an override without a level takes
/// the default's where its model has it, else the model's first; it never takes the default's
/// endpoint.
#[test]
fn an_override_takes_the_defaults_level_but_not_its_endpoint() {
    let text = without(DEFAULT_CONFIG, "models.default");
    let config = parse(&format!(
        "{text}\n[models.default]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         reasoning = \"medium\"\nendpoint = \"https://proxy.example.com/v1\"\n\
         [models.chat]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n\
         [models.email]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n"
    ))
    .unwrap();
    let chat = config.task(Task::Chat);
    assert_eq!(chat.reasoning.as_deref(), Some("medium"));
    assert_eq!(chat.endpoint, "https://api.anthropic.com/v1");
    assert_eq!(
        config.task(Task::Email).endpoint,
        "https://api.groq.com/openai/v1"
    );
    assert_eq!(
        config.task(Task::Commands).endpoint,
        "https://proxy.example.com/v1"
    );
    // Switch model (R-26): Sonnet takes the current level, medium.
    assert_eq!(
        config
            .task_with_model(Task::Chat, "claude-sonnet-5-5")
            .reasoning
            .as_deref(),
        Some("medium")
    );
}
