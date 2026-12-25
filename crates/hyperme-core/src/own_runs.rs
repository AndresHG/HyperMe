//! What this project's own paid runs (benches, checks, the quality harness) may send through
//! OpenRouter: open-weight models only (owner, 24 December 2026; `CLAUDE.md`, "Working rules").
//! The app never calls this: a user picks any model in Settings.

/// The models our runs may use on OpenRouter, by exact id: a maker with open models can sell
/// closed ones too. Each one's weights were public on its maker's Hugging Face page (named
/// beside it) on 24 December 2026. To add one, check that page first.
const OPEN_ON_OPENROUTER: [&str; 8] = [
    "deepseek/deepseek-v4.1-flash", // deepseek-ai/DeepSeek-V4.1-Flash
    "google/gemma-4-26b-a4b-it",    // google/gemma-4-26B-A4B-it
    "mistralai/mistral-5-flash",    // mistralai/NemoChonk-Flash-422B-A24B-Preview
    "openai/gpt-oss-120b",          // openai/gpt-oss-120b
    "openai/gpt-oss-20b",           // openai/gpt-oss-20b
    "qwen/qwen3.8-27b",             // Qwen/Qwen3.8-27B
    "qwen/qwen4-35b-a3b",           // Qwen/Qwen4-35B-A3B
    "z-ai/glm-5.3-flash",           // zai-org/GLM-5.3-Flash
];

/// Refuses an OpenRouter model id that is not on the allow-list, saying what to do instead.
pub fn check_openrouter_model(model: &str) -> Result<(), String> {
    // A variant such as `:free` is the same model; `@preset/…` can stand for any.
    let id = model.split(':').next().unwrap_or_default();
    if OPEN_ON_OPENROUTER.contains(&id) && !model.contains('@') {
        return Ok(());
    }
    let instead = match model.split('/').next() {
        Some("anthropic") => "use Anthropic's own API with the Anthropic key",
        Some(maker) if maker == "openai" || maker.starts_with("gpt-") => {
            "use OpenAI's own API with the OpenAI key; OpenRouter needs the owner's yes for that \
             one run and a change to the allow-list for it"
        }
        Some("google") => "use Google's own API with the Google key",
        _ => {
            "use its maker's own API; if its maker has published its weights, add its exact id to \
             OPEN_ON_OPENROUTER in crates/hyperme-core/src/own_runs.rs"
        }
    };
    Err(format!(
        "{model}: our own runs send only listed open-weight models through OpenRouter; {instead}"
    ))
}

/// [`check_openrouter_model`] when `endpoint` is OpenRouter's; any other endpoint passes.
pub fn check_endpoint(endpoint: &str, model: &str) -> Result<(), String> {
    if endpoint.to_ascii_lowercase().contains("openrouter.ai") {
        check_openrouter_model(model)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Owner's rule of 24 December 2026: a listed model passes, with a variant suffix or not;
    /// everything else is refused, such as a closed model of a maker that also has open ones,
    /// a preset (which can name any model) and OpenRouter's own router.
    #[test]
    fn only_listed_open_weight_models_pass() {
        for open in [
            "openai/gpt-oss-20b",
            "mistralai/mistral-5-flash",
            "qwen/qwen4-35b-a3b",
            "deepseek/deepseek-v4.1-flash",
            "z-ai/glm-5.3-flash:batch",
        ] {
            assert_eq!(check_openrouter_model(open), Ok(()));
        }
        for refused in [
            "anthropic/claude-haiku-5.5",
            "openai/gpt-6-luna",
            "google/gemini-3.5-flash-lite",
            "qwen/qwen4-max",
            "z-ai/glm-5.3-prime",
            "z-ai/glm-5.3-flashx",
            "mistralai/codestral-2508",
            "openai/gpt-oss-20b@preset/ours",
            "openai/gpt-oss-20b:free@preset/ours",
            "@preset/ours",
            "openrouter/auto",
            "",
        ] {
            assert!(check_openrouter_model(refused).is_err(), "{refused}");
        }
    }

    /// The refusal names the API to use; only OpenAI's leaves room for the owner's yes.
    #[test]
    fn the_refusal_names_the_api_to_use() {
        let refusal = |model| check_openrouter_model(model).unwrap_err();
        let claude = refusal("anthropic/claude-haiku-5.5");
        assert!(claude.contains("Anthropic's own API"), "{claude}");
        assert!(!claude.contains("yes"), "{claude}");
        for luna in ["openai/gpt-6-luna", "gpt-6-luna"].map(refusal) {
            assert!(luna.contains("OpenAI's own API"), "{luna}");
            assert!(luna.contains("the owner's yes"), "{luna}");
        }
        let gemini = refusal("google/gemini-3.5-flash-lite");
        assert!(gemini.contains("Google's own API"), "{gemini}");
        let unknown = refusal("someone/new-model");
        assert!(unknown.contains("own_runs.rs"), "{unknown}");
    }

    #[test]
    fn only_openrouters_endpoint_is_checked() {
        let luna = "openai/gpt-6-luna";
        assert!(check_endpoint("https://openrouter.ai/api/v1", luna).is_err());
        assert_eq!(check_endpoint("https://api.openai.com/v1", luna), Ok(()));
    }
}
