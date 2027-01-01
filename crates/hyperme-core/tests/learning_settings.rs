//! `[learning]` in the settings file (spec 12, `intake.md`, R-82 and R-83).

use std::path::Path;

use hyperme_core::config::{Config, DEFAULT_CONFIG, ReasoningWire};

const ALL: &str = r#"
[learning]
month_usd = 5
[learning.model]
provider = "anthropic"
model = "claude-sonnet-5-5"
reasoning = "low"
[learning.questions]
since = "2026-12-25T10:00:00+01:00"
"#;

fn parse(more: &str) -> Result<Config, String> {
    let text = format!("{DEFAULT_CONFIG}\n{more}");
    Config::parse(&text, Path::new("/tmp/hyperme/config.toml")).map_err(|e| e.to_string())
}

/// AC-51: off until every part is there and can be used, and never with the default model. The file opens
/// all the same.
#[test]
fn off_until_all_is_said() {
    assert_eq!(parse("").unwrap().learns_from_questions(), None);
    let config = parse(ALL).unwrap();
    assert!(config.unknown_keys().is_empty());
    let on = config.learns_from_questions().unwrap();
    assert_eq!(on.since_ms, 1_798_189_200_000);
    assert_eq!((on.month_usd, on.reads_a_day), (5.0, 50));
    assert_eq!(on.price, (2.0, 10.0));
    assert_eq!(on.reasoning, ReasoningWire::Adaptive("low".into()));
    let task = (&*on.task.provider, &*on.task.model);
    assert_eq!(task, ("anthropic", "claude-sonnet-5-5"));
    assert!(on.task.endpoint.starts_with("https://"));

    for (from, to) in [
        ("month_usd = 5", ""),
        ("month_usd = 5", "month_usd = 0"),
        ("month_usd = 5", "month_usd = -1.5"),
        ("month_usd = 5", "month_usd = inf"),
        ("month_usd = 5", "month_usd = nan"),
        ("provider = \"anthropic\"", ""),
        ("provider = \"anthropic\"", "provider = \"nobody\""),
        ("model = \"claude-sonnet-5-5\"", ""),
        // Nobody knows its price.
        ("\"claude-sonnet-5-5\"", "\"claude-unheard-of\""),
        ("\"low\"", "\"enormous\""),
        ("since = \"2026-12-25T10:00:00+01:00\"", ""),
        ("T10:00:00+01:00", ""),
        ("+01:00", ""),
    ] {
        assert!(ALL.contains(from), "{from}");
        let config = parse(&ALL.replace(from, to)).unwrap_or_else(|e| panic!("{to}: {e}"));
        assert_eq!(config.learns_from_questions(), None, "{from} -> {to}");
    }

    let half = parse(&ALL.replace(":00+01", ":00.5+01")).unwrap();
    let half = half.learns_from_questions().unwrap();
    assert_eq!(half.since_ms, 1_798_189_200_500);

    let fewer = ALL.replace("month_usd = 5", "month_usd = 2.5\nreads_a_day = 3");
    let on = parse(&fewer).unwrap().learns_from_questions().unwrap();
    assert_eq!((on.month_usd, on.reads_a_day), (2.5, 3));
}

/// A model that calls no tools or has half a price cannot be used, whoever wrote its entry.
#[test]
fn a_model_that_cannot_be_used() {
    let own = |entry: &str| {
        let own = ALL
            .replace("anthropic", "mine")
            .replace("claude-sonnet-5-5", "m");
        let own = own.replace("reasoning = \"low\"\n", "");
        parse(&format!(
            "{own}\n[providers.mine]\nname = \"Mine\"\nprotocol = \"openai-chat\"\nendpoint = \"http://127.0.0.1:9/v1\"\nroles = [\"cleanup\"]\n[[providers.mine.models]]\nid = \"m\"\n{entry}"
        ))
        .unwrap()
        .learns_from_questions()
    };
    let (input, output) = (
        "price_input_per_million_usd = 0.0\n",
        "price_output_per_million_usd = 1.0\n",
    );
    assert!(own(&format!("tools = true\n{input}{output}")).is_some());
    for entry in [
        format!("{input}{output}"),
        format!("tools = true\n{input}"),
        format!("tools = true\n{output}"),
    ] {
        assert_eq!(own(&entry), None, "{entry}");
    }
}
