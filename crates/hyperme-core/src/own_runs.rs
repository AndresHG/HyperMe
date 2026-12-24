//! What this project's own paid runs (benches, checks, the quality harness) may send through
//! OpenRouter: open-weight models only (owner, 24 December 2026; `CLAUDE.md`, "Working rules").
//! The app never calls this: a user picks any model in Settings.

/// The open-weight models our runs may use on OpenRouter, by the start of their id. An
/// allow-list: a model it does not name is refused.
const OPEN_ON_OPENROUTER: [&str; 6] = [
    "deepseek/",
    "google/gemma-",
    "mistralai/",
    "openai/gpt-oss-",
    "qwen/",
    "z-ai/glm-",
];

/// Refuses an OpenRouter model id that is not on the allow-list, saying which API to use.
pub fn check_openrouter_model(model: &str) -> Result<(), String> {
    if OPEN_ON_OPENROUTER
        .iter()
        .any(|open| model.starts_with(open))
    {
        return Ok(());
    }
    let instead = match model.split('/').next() {
        Some("anthropic") => "use Anthropic's own API with the Anthropic key",
        Some("openai") => {
            "use OpenAI's own API with the OpenAI key; OpenRouter needs the owner's yes for that \
             one run and a change to the allow-list for it"
        }
        Some("google") => "use Google's own API with the Google key",
        _ => {
            "use its maker's own API; if its weights are open, add it to the allow-list in \
             crates/hyperme-core/src/own_runs.rs"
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

    /// Owner's rule of 24 December 2026: open-weight models pass; everything else is refused,
    /// a maker nobody listed and OpenRouter's own router included.
    #[test]
    fn only_listed_open_weight_models_pass() {
        for open in [
            "openai/gpt-oss-20b",
            "openai/gpt-oss-120b",
            "google/gemma-4-26b-a4b-it",
            "qwen/qwen4-35b-a3b",
            "z-ai/glm-5.3-flash",
            "deepseek/deepseek-v4.1-flash",
            "mistralai/mistral-5-flash",
        ] {
            assert_eq!(check_openrouter_model(open), Ok(()));
        }
        for closed in [
            "anthropic/claude-haiku-5.5",
            "openai/gpt-6-luna",
            "google/gemini-3.5-flash-lite",
            "someone/new-model",
            "openrouter/auto",
            "",
        ] {
            assert!(check_openrouter_model(closed).is_err(), "{closed}");
        }
    }

    /// The refusal names the API to use; only OpenAI's leaves room for the owner's yes.
    #[test]
    fn the_refusal_names_the_api_to_use() {
        let refusal = |model| check_openrouter_model(model).unwrap_err();
        let claude = refusal("anthropic/claude-haiku-5.5");
        assert!(claude.contains("Anthropic's own API"), "{claude}");
        assert!(!claude.contains("yes"), "{claude}");
        let luna = refusal("openai/gpt-6-luna");
        assert!(luna.contains("OpenAI's own API"), "{luna}");
        assert!(luna.contains("the owner's yes"), "{luna}");
        let gemini = refusal("google/gemini-3.5-flash-lite");
        assert!(gemini.contains("Google's own API"), "{gemini}");
    }

    #[test]
    fn only_openrouters_endpoint_is_checked() {
        let luna = "openai/gpt-6-luna";
        assert!(check_endpoint("https://openrouter.ai/api/v1", luna).is_err());
        assert_eq!(check_endpoint("https://api.openai.com/v1", luna), Ok(()));
    }
}
