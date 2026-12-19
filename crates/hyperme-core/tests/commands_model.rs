//! Spec 1037, slice 2: the Commands model setting and Automatic (R-11, R-12, R-12a, R-15).
//! Tests cite the spec's requirements and acceptance criteria.

use std::path::{Path, PathBuf};

use hyperme_core::config::{
    Config, DEFAULT_CONFIG, How, Role, SPEECH_ALLOWANCE_MS, Task, automatic_commands,
    choose_provider, choose_task_model, clear_task_reasoning, reset_to_recommended,
    set_commands_automatic, set_commands_level, set_task_reasoning,
};

fn parse(text: &str) -> Config {
    Config::parse(text, Path::new("/tmp/hyperme/config.toml")).unwrap()
}

/// A hand-added provider `id` with one tool-calling model `<id>-model` and one joined score.
fn scored(id: &str, right: u32, answers: u32, p50_ms: u64, p90_ms: u64, usd: f64) -> String {
    format!(
        r#"
[providers.{id}]
name = "Stand-in {id}"
protocol = "openai-chat"
endpoint = "http://127.0.0.1:9999/{id}/v1"
roles = ["cleanup", "tasks"]

[[providers.{id}.models]]
id = "{id}-model"
tools = true
price_input_per_million_usd = 0
price_output_per_million_usd = 0
reasoning = ["off", "medium"]

[[providers.{id}.models.commands]]
split = "joined"
reasoning = "medium"
answers = {answers}
right = {right}
p50_ms = {p50_ms}
p90_ms = {p90_ms}
usd_per_command = {usd:?}
measured = "2026-12-18"
source = "docs/results/2026-12-18-command-split.md"
"#
    )
}

/// The default file with the stand-ins after it.
fn with(stand_ins: &[String]) -> Config {
    parse(&format!("{DEFAULT_CONFIG}\n{}", stand_ins.concat()))
}

/// Keys for these providers only.
fn keys<'a>(ids: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
    move |p| ids.contains(&p)
}

/// AC-11 (R-12, step 3): of the reachable scored models, the most accurate is chosen, at the
/// level it was measured at, on its provider's endpoint.
#[test]
fn automatic_picks_the_most_accurate_reachable() {
    let config = with(&[
        scored("sharp", 95, 100, 900, 1500, 0.002),
        scored("rough", 80, 100, 300, 500, 0.0001),
    ]);
    let choice = automatic_commands(&config, &keys(&["groq", "sharp", "rough"]));
    assert_eq!(choice.how, How::Automatic);
    assert_eq!(
        (choice.task.provider.as_str(), choice.task.model.as_str()),
        ("sharp", "sharp-model")
    );
    assert_eq!(choice.task.reasoning.as_deref(), Some("medium"));
    assert_eq!(choice.task.endpoint, "http://127.0.0.1:9999/sharp/v1");
    assert_eq!(choice.score.map(|s| s.right), Some(95));
}

/// AC-11 (R-12, steps 3 and 4): shares within one point of the highest are equal, measured from
/// the top so they do not chain; among them the cheaper wins, then the faster.
#[test]
fn automatic_breaks_a_tie_on_cost() {
    let config = with(&[
        scored("top", 95, 100, 900, 1500, 0.002),
        scored("close", 94, 100, 900, 1500, 0.001),
        scored("chained", 93, 100, 900, 1500, 0.0001),
    ]);
    let choice = automatic_commands(&config, &keys(&["top", "close", "chained"]));
    assert_eq!(choice.task.provider, "close");

    let config = with(&[
        scored("slow", 95, 100, 900, 1500, 0.001),
        scored("quick", 95, 100, 400, 1500, 0.001),
    ]);
    let choice = automatic_commands(&config, &keys(&["slow", "quick"]));
    assert_eq!(choice.task.provider, "quick");
}

/// AC-11 (R-12, step 2): a model whose p90 plus the speech allowance passes the command deadline
/// is never chosen, however accurate.
#[test]
fn automatic_drops_a_model_over_the_deadline() {
    let deadline = Config::default().commands.deadline_ms;
    let over = deadline - SPEECH_ALLOWANCE_MS + 1;
    let config = with(&[
        scored("late", 99, 100, 900, over, 0.0001),
        scored(
            "ontime",
            90,
            100,
            900,
            deadline - SPEECH_ALLOWANCE_MS,
            0.002,
        ),
    ]);
    let choice = automatic_commands(&config, &keys(&["late", "ontime"]));
    assert_eq!(choice.task.provider, "ontime");
}

/// AC-11 (R-12, step 2): p90 plus the speech allowance exactly at the deadline does not pass
/// it, so the model is kept.
#[test]
fn automatic_keeps_a_model_exactly_at_the_deadline() {
    let deadline = Config::default().commands.deadline_ms;
    let config = with(&[scored(
        "edge",
        95,
        100,
        900,
        deadline - SPEECH_ALLOWANCE_MS,
        0.001,
    )]);
    let choice = automatic_commands(&config, &keys(&["edge"]));
    assert_eq!(choice.how, How::Automatic);
    assert_eq!(choice.task.provider, "edge");
}

/// AC-11 (R-12, step 1; R-20): a scored model on a provider without a key is never chosen.
#[test]
fn automatic_skips_providers_without_a_key() {
    let config = with(&[
        scored("sharp", 99, 100, 900, 1500, 0.0001),
        scored("keyed", 90, 100, 900, 1500, 0.002),
    ]);
    let choice = automatic_commands(&config, &keys(&["groq", "keyed"]));
    assert_eq!(choice.task.provider, "keyed");
}

/// AC-11 (R-12, step 1): a scored model that does not call tools, or one on a provider that
/// does not take tasks, is not a candidate.
#[test]
fn automatic_skips_a_model_without_tools_or_the_tasks_role() {
    let no_tools =
        scored("wordy", 99, 100, 900, 1500, 0.0001).replace("tools = true", "tools = false");
    let no_role = scored("cleanonly", 99, 100, 900, 1500, 0.0001)
        .replace("roles = [\"cleanup\", \"tasks\"]", "roles = [\"cleanup\"]");
    let config = with(&[no_tools, no_role, scored("able", 90, 100, 900, 1500, 0.002)]);
    let choice = automatic_commands(&config, &keys(&["wordy", "cleanonly", "able"]));
    assert_eq!(choice.task.provider, "able");
}

/// AC-11 (R-12, step 5; R-1a): with no reachable scored model, the default model as today, with
/// no score.
#[test]
fn automatic_falls_back_unmeasured() {
    let config = with(&[scored("sharp", 99, 100, 900, 1500, 0.0001)]);
    let choice = automatic_commands(&config, &keys(&["groq"]));
    assert_eq!(choice.how, How::Unmeasured);
    assert_eq!(choice.task, config.task(Task::Commands));
    assert_eq!(choice.task.model, "openai/gpt-oss-20b");
    assert!(choice.score.is_none());
}

/// AC-12 (R-15): adding a key that brings a more accurate scored model changes the pick; a
/// picked model stays, whatever the keys.
#[test]
fn automatic_follows_keys_and_never_overrides_a_pick() {
    let stand_ins = [
        scored("good", 90, 100, 900, 1500, 0.001),
        scored("better", 97, 100, 900, 1500, 0.002),
    ];
    let config = with(&stand_ins);
    let before = automatic_commands(&config, &keys(&["groq", "good"]));
    assert_eq!(before.task.provider, "good");
    let after = automatic_commands(&config, &keys(&["groq", "good", "better"]));
    assert_eq!(after.task.provider, "better");

    let picked = parse(&format!(
        "{DEFAULT_CONFIG}\n{}\n[models.commands]\nprovider = \"good\"\nmodel = \"good-model\"\n\
         reasoning = \"medium\"\n",
        stand_ins.concat()
    ));
    let choice = automatic_commands(&picked, &keys(&["groq", "good", "better"]));
    assert_eq!(choice.how, How::Picked);
    assert_eq!(choice.task.provider, "good");
    assert_eq!(choice.score.map(|s| s.right), Some(90));
}

/// AC-12 (R-11): picking the default model, with an Anthropic key present, keeps
/// `[models.commands]`, so the pick stays a pick and commands do not reach Anthropic.
#[test]
fn picking_the_default_model_stays_a_pick() {
    let out =
        choose_provider(DEFAULT_CONFIG, Role::Commands, "groq", "openai/gpt-oss-20b").unwrap();
    let config = parse(&out);
    assert!(config.models.contains_key("commands"), "{out}");
    let choice = automatic_commands(&config, &keys(&["groq", "anthropic"]));
    assert_eq!(choice.how, How::Picked);
    assert_eq!(choice.task.provider, "groq");
    let commands: Vec<_> = config
        .destinations(&choice.task)
        .into_iter()
        .filter(|d| d.role == Role::Commands)
        .map(|d| d.name)
        .collect();
    assert_eq!(commands, ["Groq"]);
}

/// AC-12 (R-11): a level change that lands on the default's level keeps the section.
#[test]
fn a_level_change_onto_the_default_keeps_the_section() {
    let high = format!(
        "{DEFAULT_CONFIG}\n[models.commands]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         reasoning = \"high\"\n"
    );
    let out = set_task_reasoning(&high, Task::Commands, "low").unwrap();
    let config = parse(&out);
    assert!(config.models.contains_key("commands"), "{out}");
    assert_eq!(
        config.task(Task::Commands).reasoning.as_deref(),
        Some("low")
    );
    // Unmeasured (no key brings a scored model), the row shows the default model: a level set
    // onto the default's adds a section, which stays too.
    let config = Config::default();
    let unmeasured = automatic_commands(&config, &keys(&["groq"]));
    assert_eq!(unmeasured.how, How::Unmeasured);
    let added = set_commands_level(DEFAULT_CONFIG, &unmeasured, Some("low")).unwrap();
    let after = parse(&added);
    assert!(after.models.contains_key("commands"), "{added}");
    assert_eq!(
        automatic_commands(&after, &keys(&["groq", "anthropic"])).how,
        How::Picked
    );
}

/// AC-12 (R-11, R-10a): a level chosen while Automatic shows a model picks that model, the one
/// Settings showed, at that level; "Provider default" picks it with no level.
#[test]
fn a_level_under_automatic_picks_the_shown_model() {
    let config = Config::default();
    let shown = automatic_commands(&config, &keys(&["groq", "anthropic"]));
    assert_eq!(shown.how, How::Automatic);
    let out = set_commands_level(DEFAULT_CONFIG, &shown, Some("medium")).unwrap();
    let task = parse(&out).task(Task::Commands);
    assert_eq!(
        (
            task.provider.as_str(),
            task.model.as_str(),
            task.reasoning.as_deref()
        ),
        ("anthropic", "claude-haiku-5-5", Some("medium"))
    );
    let out = set_commands_level(DEFAULT_CONFIG, &shown, None).unwrap();
    let task = parse(&out).task(Task::Commands);
    assert_eq!(
        (task.provider.as_str(), task.model.as_str(), task.reasoning),
        ("anthropic", "claude-haiku-5-5", None)
    );
}

/// R-11 ("Provider default"): clearing the level of a picked row keeps the section, its
/// provider and model, with no level, and leaves the rest of the file as it was.
#[test]
fn clearing_the_level_keeps_the_pick() {
    let own = format!(
        "{DEFAULT_CONFIG}\n[models.commands]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n\
         reasoning = \"low\"\n"
    );
    let out = clear_task_reasoning(&own, Task::Commands).unwrap();
    assert!(out.starts_with(DEFAULT_CONFIG.trim_end()), "{out}");
    let config = parse(&out);
    assert!(config.models.contains_key("commands"), "{out}");
    let task = config.task(Task::Commands);
    assert_eq!(
        (task.provider.as_str(), task.model.as_str(), task.reasoning),
        ("anthropic", "claude-haiku-5-5", None)
    );
}

/// AC-12 (R-11): with a pick in the file, a level applies to the pick, even when the held choice
/// is an Automatic one (a choice held from before the pick was written).
#[test]
fn a_level_applies_to_the_pick_whatever_the_held_choice() {
    let picked = format!(
        "{DEFAULT_CONFIG}\n[models.commands]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         reasoning = \"low\"\n"
    );
    let held = automatic_commands(&Config::default(), &keys(&["groq", "anthropic"]));
    assert_eq!(held.how, How::Automatic);
    let out = set_commands_level(&picked, &held, Some("high")).unwrap();
    let task = parse(&out).task(Task::Commands);
    assert_eq!(
        (
            task.provider.as_str(),
            task.model.as_str(),
            task.reasoning.as_deref()
        ),
        ("groq", "openai/gpt-oss-20b", Some("high"))
    );
}

/// AC-12 (R-11): "Reset to recommended" sets the row to Automatic: no `[models.commands]`.
#[test]
fn reset_to_recommended_makes_commands_automatic() {
    let own = format!(
        "{DEFAULT_CONFIG}\n[models.commands]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         reasoning = \"high\"\n"
    );
    let out = reset_to_recommended(&own).unwrap();
    let config = parse(&out);
    assert!(!config.models.contains_key("commands"), "{out}");
    let choice = automatic_commands(&config, &keys(&["groq", "anthropic"]));
    assert_eq!(choice.how, How::Automatic);
}

/// AC-13 (R-11): Advanced's menu set to Automatic removes `[models.commands]`, and its other
/// settings with it; a file with none is left as it was.
#[test]
fn picking_automatic_removes_the_section() {
    let own = format!(
        "{DEFAULT_CONFIG}\n[models.commands]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n\
         reasoning = \"low\"\n"
    );
    let out = set_commands_automatic(&own).unwrap();
    assert!(!parse(&out).models.contains_key("commands"), "{out}");
    assert!(!out.contains("claude-haiku-5-5\"\nreasoning"), "{out}");
    assert_eq!(
        set_commands_automatic(DEFAULT_CONFIG).unwrap(),
        DEFAULT_CONFIG
    );
}

/// AC-12 (spec 560, R-51 kept for Email; Chat is `commands_settings::ac23_…`): a pick equal to
/// the default removes the task's section.
#[test]
fn email_still_drops_a_pick_equal_to_the_default() {
    {
        let task = Task::Email;
        let own = format!(
            "{DEFAULT_CONFIG}\n[{}]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n",
            task.section()
        );
        let out = choose_task_model(&own, task, "groq", "openai/gpt-oss-20b", Some("low")).unwrap();
        assert!(!parse(&out).models.contains_key(task.key()), "{out}");
        let high = format!(
            "{DEFAULT_CONFIG}\n[{}]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
             reasoning = \"high\"\n",
            task.section()
        );
        let out = set_task_reasoning(&high, task, "low").unwrap();
        assert!(!parse(&out).models.contains_key(task.key()), "{out}");
    }
}

/// AC-6c (R-12a, R-20): with the default Groq setup and an Anthropic key, Automatic picks Haiku
/// at low, and the Privacy section lists Anthropic for commands.
#[test]
fn destinations_name_the_automatic_commands_provider() {
    let config = Config::default();
    let choice = automatic_commands(&config, &keys(&["groq", "anthropic"]));
    assert_eq!(choice.how, How::Automatic);
    assert_eq!(
        (
            choice.task.provider.as_str(),
            choice.task.model.as_str(),
            choice.task.reasoning.as_deref()
        ),
        ("anthropic", "claude-haiku-5-5", Some("low"))
    );
    let commands: Vec<_> = config
        .destinations(&choice.task)
        .into_iter()
        .filter(|d| d.role == Role::Commands)
        .map(|d| (d.name, d.model))
        .collect();
    assert_eq!(
        commands,
        [("Anthropic".to_owned(), "claude-haiku-5-5".to_owned())]
    );
}

/// AC-6e (R-12a): a `[models.commands]` section with only `reasoning` is a pick of the default
/// model at that level, even with a key that would bring a scored model.
#[test]
fn a_level_only_section_is_a_pick() {
    let config = parse(&format!(
        "{DEFAULT_CONFIG}\n[models.commands]\nreasoning = \"medium\"\n"
    ));
    let choice = automatic_commands(&config, &keys(&["groq", "anthropic"]));
    assert_eq!(choice.how, How::Picked);
    assert_eq!(
        (
            choice.task.provider.as_str(),
            choice.task.model.as_str(),
            choice.task.reasoning.as_deref()
        ),
        ("groq", "openai/gpt-oss-20b", Some("medium"))
    );
    assert!(choice.score.is_none());
}

/// The files that may read the configured commands row themselves (R-12a): the checks, the
/// migrations, the edits, the config file's own tests, Automatic, and the onboarding key notes,
/// which are asked for cleanup only.
const ALLOWED: [&str; 6] = [
    "crates/hyperme-core/src/config/validate.rs",
    "crates/hyperme-core/src/config/models.rs",
    "crates/hyperme-core/src/config/edit.rs",
    "crates/hyperme-core/src/config_file.rs",
    "crates/hyperme-core/src/config/commands_model.rs",
    "crates/hyperme-core/src/cost.rs",
];

/// Every `.rs` file under `dir`.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// `text` without its top-level `#[cfg(test)] mod … { … }` blocks: tests may read the row. A
/// `#[cfg(test)] mod x;` line declares a file of its own and hides nothing after it.
fn without_test_modules(text: &str) -> String {
    let mut out = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line == "#[cfg(test)]"
            && lines
                .peek()
                .is_some_and(|l| l.starts_with("mod ") && l.trim_end().ends_with('{'))
        {
            for inner in lines.by_ref() {
                if inner == "}" {
                    break;
                }
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Whether `text` calls `.task(…Task::Commands)`, however it is spelled or wrapped.
fn reads_the_commands_row(text: &str) -> bool {
    let flat: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    flat.match_indices(".task(").any(|(at, call)| {
        let args = &flat[at + call.len()..];
        args.split(')')
            .next()
            .is_some_and(|a| a.ends_with("Task::Commands"))
    })
}

/// AC-6e (R-12a): no code outside the allowed files reads `config.task(Task::Commands)`; every
/// other reader takes the held choice.
#[test]
fn only_the_allowed_files_read_the_commands_row() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in ["crates", "app/src-tauri/src"] {
        sources(&root.join(dir), &mut files);
    }
    let offenders: Vec<String> = files
        .iter()
        .filter_map(|f| {
            let name = f
                .strip_prefix(&root)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/");
            let production = !name.contains("/tests/") && !name.contains("/examples/");
            (production && !ALLOWED.contains(&name.as_str())).then_some((f, name))
        })
        .filter(|(f, _)| {
            std::fs::read_to_string(f)
                .is_ok_and(|text| reads_the_commands_row(&without_test_modules(&text)))
        })
        .map(|(_, name)| name)
        .collect();
    assert!(
        files.len() > 50,
        "the scan found only {} files",
        files.len()
    );
    assert!(offenders.is_empty(), "{offenders:?}");
    // The scan sees a reader in any spelling, and after a `#[cfg(test)] mod x;` line.
    assert!(reads_the_commands_row(
        "config\n    .task(hyperme_core::config::Task::Commands)"
    ));
    assert!(reads_the_commands_row(&without_test_modules(
        "#[cfg(test)]\nmod tests;\nfn f() { c.task(Task::Commands); }\n"
    )));
}
