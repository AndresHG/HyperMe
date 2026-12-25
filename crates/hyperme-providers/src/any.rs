//! One client per protocol, chosen at run time (specs/96-provider-settings, design.md, "Enum
//! dispatch"). The traits return `impl Future`, so they cannot be trait objects without boxing
//! every call; an enum over the protocols costs one `match` per call and keeps the engine
//! generic. Adding a protocol adds a variant here; the engine and its tests do not change.
//!
//! [`resolve`] builds the providers a config names. The app uses it at launch, after each
//! change in Settings, and for Test, so Test and dictation cannot disagree.

use std::sync::Arc;

use hyperme_core::commands::stages::{Joined, ReadBy, Rescue};
use hyperme_core::config::{
    self, CommandScore, CommandsChoice, Config, Protocol, ReasoningWire, ResolvedTask, Role,
};
use hyperme_core::dictation::Providers;
use hyperme_core::dictionary::Dictionary;
use hyperme_core::fallback::Fallback;
use hyperme_core::secrets::SecretStore;
use hyperme_core::traits::{Error, ErrorKind, LiveSession, SpeechProvider, Transcript, Via};

use crate::assemblyai::{AssemblyAi, AssemblyAiSession};
use crate::cleanup::Cleaner;
use crate::commands::StageModel;
use crate::llm::{self, AnswersModel, AnthropicMessages, AnyModel, OpenAiChat, OpenAiResponses};
use crate::openai_rt::{OpenAiRealtime, OpenAiSession};
use crate::speechmatics::{Speechmatics, SpeechmaticsSession};

/// A speech provider of any protocol the app has.
#[derive(Debug)]
pub enum AnySpeech {
    Speechmatics(Speechmatics),
    OpenAi(OpenAiRealtime),
    AssemblyAi(AssemblyAi),
}

/// A live session of any speech protocol.
#[derive(Debug)]
pub enum AnySession {
    Speechmatics(SpeechmaticsSession),
    OpenAi(OpenAiSession),
    AssemblyAi(AssemblyAiSession),
}

impl SpeechProvider for AnySpeech {
    type Session = AnySession;

    async fn open(&self) -> Result<AnySession, Error> {
        match self {
            AnySpeech::Speechmatics(p) => p.open().await.map(AnySession::Speechmatics),
            AnySpeech::OpenAi(p) => p.open().await.map(AnySession::OpenAi),
            AnySpeech::AssemblyAi(p) => p.open().await.map(AnySession::AssemblyAi),
        }
    }

    fn set_terms(&self, terms: &[String]) {
        match self {
            AnySpeech::Speechmatics(p) => p.set_terms(terms),
            AnySpeech::OpenAi(p) => p.set_terms(terms),
            AnySpeech::AssemblyAi(p) => p.set_terms(terms),
        }
    }
}

impl LiveSession for AnySession {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        match self {
            AnySession::Speechmatics(s) => s.send_audio(pcm).await,
            AnySession::OpenAi(s) => s.send_audio(pcm).await,
            AnySession::AssemblyAi(s) => s.send_audio(pcm).await,
        }
    }

    async fn finish(self) -> Result<Transcript, Error> {
        match self {
            AnySession::Speechmatics(s) => s.finish().await,
            AnySession::OpenAi(s) => s.finish().await,
            AnySession::AssemblyAi(s) => s.finish().await,
        }
    }
}

/// The speech the engine uses: the role's provider, with its fallback when one is set and
/// ready (R-25, R-26, R-24a). Shared, so a session can open the fallback on release.
pub type Speech = Fallback<Arc<AnySpeech>>;

/// The cleanup the engine uses: the role's provider, with its fallback when one is set and
/// ready (R-24, R-24a), each a [`Cleaner`] over the provider layer (spec 560, D-2).
pub type Cleanup = Fallback<Cleaner>;

/// The key a provider needs, or empty for one the catalogue marks as needing none (R-14). A
/// provider that shares another's key reads that one (D-2). A missing key that is needed
/// fails, naming the keychain entry.
fn key_for(config: &Config, provider: &str, keys: &dyn SecretStore) -> Result<String, Error> {
    let needed = config.provider(provider).is_none_or(|p| p.key_required);
    let provider = config.key_account(provider);
    match keys.get(provider) {
        Ok(Some(key)) => Ok(key),
        Ok(None) if !needed => Ok(String::new()),
        Ok(None) => Err(Error {
            kind: ErrorKind::Auth,
            message: format!("No {provider} key yet"),
        }),
        Err(e) => Err(Error {
            kind: ErrorKind::Device,
            message: e.to_string(),
        }),
    }
}

/// Whether `provider` can be used now: it has a key, or its catalogue entry says it needs none
/// (R-12, R-14). Settings switches a role only when this holds, so dictation never loses a
/// working provider to one without a key.
pub fn key_ready(config: &Config, provider: &str, keys: &dyn SecretStore) -> bool {
    key_for(config, provider, keys).is_ok()
}

/// The speech provider the config names, with its key.
pub fn speech(config: &Config, keys: &dyn SecretStore) -> Result<AnySpeech, Error> {
    speech_for(config, &config.speech, keys)
}

/// The speech fallback the config names, alone, for its Test (R-24a). Fails when none is set.
pub fn speech_fallback(config: &Config, keys: &dyn SecretStore) -> Result<AnySpeech, Error> {
    let s = config.speech_fallback().ok_or_else(|| Error {
        kind: ErrorKind::Other,
        message: "no speech fallback is set".to_owned(),
    })?;
    speech_for(config, &s, keys)
}

/// The role's speech with its fallback. A fallback that cannot be built, its key missing for
/// example, is skipped (R-24a).
pub fn speech_with_fallback(config: &Config, keys: &dyn SecretStore) -> Result<Speech, Error> {
    let main = Arc::new(speech(config, keys)?);
    let fallback = config.speech_fallback().and_then(|s| {
        let built = speech_for(config, &s, keys).ok()?;
        Some((Arc::new(built), via(config, s.provider, s.model)))
    });
    Ok(Fallback::new(main, fallback))
}

fn via(config: &Config, provider: String, model: String) -> Via {
    let name = config
        .provider(&provider)
        .map_or_else(|| provider.clone(), |p| p.name.clone());
    Via {
        provider,
        model,
        name,
    }
}

fn speech_for(
    config: &Config,
    s: &config::Speech,
    keys: &dyn SecretStore,
) -> Result<AnySpeech, Error> {
    let key = key_for(config, &s.provider, keys)?;
    match protocol(config, &s.provider)? {
        Protocol::SpeechmaticsRt => Ok(AnySpeech::Speechmatics(Speechmatics::new(s, key))),
        Protocol::OpenaiRealtime => Ok(AnySpeech::OpenAi(OpenAiRealtime::new(s, key))),
        Protocol::AssemblyaiRt => Ok(AnySpeech::AssemblyAi(AssemblyAi::new(s, key))),
        other => Err(wrong_role(&s.provider, other, "speech")),
    }
}

/// The cleanup provider the config names, with its key.
pub fn cleanup(config: &Config, keys: &dyn SecretStore) -> Result<Cleaner, Error> {
    cleanup_for(config, &config.cleanup, keys)
}

/// The cleanup fallback the config names, alone, for its Test (R-24a). Fails when none is set.
pub fn cleanup_fallback(config: &Config, keys: &dyn SecretStore) -> Result<Cleaner, Error> {
    let c = config.cleanup_fallback().ok_or_else(|| Error {
        kind: ErrorKind::Other,
        message: "no cleanup fallback is set".to_owned(),
    })?;
    cleanup_for(config, &c, keys)
}

/// Whether a role's fallback is set, and if so whether it is ready (R-24a): `None` when none
/// is set; `Some(false)` when its key is missing, so the Setup check turns its row red.
pub fn fallback_ready(config: &Config, role: Role, keys: &dyn SecretStore) -> Option<bool> {
    let provider = match role {
        Role::Cleanup => &config.cleanup.fallback.as_ref()?.provider,
        Role::Speech => &config.speech.fallback.as_ref()?.provider,
        // Commands use the cleanup fallback; they set none of their own (spec 27, R-21).
        Role::Commands => return None,
    };
    Some(key_ready(config, provider, keys))
}

/// The role's cleanup with its fallback. A fallback that cannot be built, its key missing for
/// example, is skipped: it never blocks or slows a dictation (R-24a).
pub fn cleanup_with_fallback(config: &Config, keys: &dyn SecretStore) -> Result<Cleanup, Error> {
    let main = cleanup(config, keys)?;
    let fallback = config.cleanup_fallback().and_then(|c| {
        let built = cleanup_for(config, &c, keys).ok()?;
        Some((built, via(config, c.provider, c.model)))
    });
    Ok(Fallback::new(main, fallback))
}

/// A cleanup on its provider's own API (spec 560, slice 3): chat completions, Responses or
/// Messages, on one host for the provider and endpoint, with what its `reasoning_effort` meant
/// over chat completions ([`config::cleanup_wire`]).
fn cleanup_for(
    config: &Config,
    c: &config::Cleanup,
    keys: &dyn SecretStore,
) -> Result<Cleaner, Error> {
    let key = key_for(config, &c.provider, keys)?;
    let protocol = protocol(config, &c.provider)?;
    let model = own_model(
        protocol,
        &c.provider,
        &c.endpoint,
        &c.model,
        &key,
        "cleanup",
    )?;
    let wire = cleanup_wire(config, c, protocol);
    Ok(Cleaner::new(model, wire, c)?.with_edit_prompt(&config.edit.prompt))
}

/// The models of a voice command (specs/27-voice-commands): stage 2 on the cleanup provider
/// itself, sharing its warm host (C-8); stage 3 on the commands task's model (spec 560, R-23),
/// on whichever protocol it speaks (issue #547), sharing cleanup's host too when it is the same
/// provider and endpoint (R-7); and the cleanup fallback for stage 3 (R-21), skipped when it
/// cannot be built so it never blocks a command. A Commands model that cannot be built (its
/// provider has no key) leaves stage 3 to that fallback, as Settings promises ("If this model
/// fails, the language model's fallback answers"; issue 868); with neither, the models fail to
/// build. `cleanup` is the live cleanup provider, the one warmed on key-down. All three are the
/// provider layer's clients (spec 560, slice 2).
#[derive(Debug)]
pub struct CommandModels {
    pub classifier: StageModel,
    pub fields: StageModel,
    pub fallback: Option<StageModel>,
    /// `fields` is the cleanup fallback, standing in for a Commands model that could not be
    /// built (issue 868): its answers are the fallback's, and there is no second fallback.
    pub fields_by_fallback: bool,
    /// The Commands model's joined score at the level it runs at, when one was measured
    /// (specs/1037-commands-model, R-12a).
    pub score: Option<CommandScore>,
    /// The catalogue lists the cleanup model as calling tools, so it can take stage 3 when a
    /// joined call fails and no fallback is set (spec 1037, R-5, R-24).
    pub cleanup_calls_tools: bool,
}

impl CommandModels {
    /// The joined call (spec 1037, R-1, R-24): only for a Commands model with a measured score
    /// that is not a stand-in. Its rescue (R-5) is the cleanup fallback when one is built, else
    /// the cleanup model when the catalogue lists it with tools, else none.
    pub fn joined(&self) -> Option<Joined<'_, StageModel>> {
        if self.score.is_none() || self.fields_by_fallback {
            return None;
        }
        let rescue = match &self.fallback {
            Some(fallback) => Some(Rescue {
                model: fallback,
                by: ReadBy::Fallback,
            }),
            None => self.cleanup_calls_tools.then_some(Rescue {
                model: &self.classifier,
                by: ReadBy::Cleanup,
            }),
        };
        Some(Joined { rescue })
    }

    /// Whether the command key's key-down opens the Commands host ahead of time (spec 1037,
    /// R-9): only for the joined call, and only when that host is not cleanup's, which the
    /// engine's key-down warm-up already opens.
    pub fn warms_on_command_key(&self) -> bool {
        self.joined().is_some()
            && !self
                .fields
                .host()
                .shares_connections_with(self.classifier.host())
    }
}

/// `choice` is the held [`CommandsChoice`] ([`config::automatic_commands`]; spec 1037, R-12a):
/// stage 3 runs on its task.
pub fn command_models(
    config: &Config,
    choice: &CommandsChoice,
    keys: &dyn SecretStore,
    cleanup: &Cleanup,
) -> Result<CommandModels, Error> {
    let cleanup = cleanup.main();
    let task = &choice.task;
    let fields = if on_host(task, cleanup.host()) {
        protocol(config, &task.provider).map(|protocol| {
            StageModel::new(
                cleanup.inner().with_model(&task.model),
                task_wire(config, task, protocol),
            )
        })
    } else {
        fields_model(config, task, keys)
    };
    // A fallback that cannot be built is skipped, and said in the log by its provider and the
    // error's kind alone: the message may hold what the user typed (R-8; issue #636).
    let fallback = config
        .cleanup_fallback()
        .and_then(|f| match fallback_model(config, &f, keys) {
            Ok(model) => Some(model),
            Err(error) => {
                tracing::warn!(
                    provider = %f.provider,
                    kind = ?error.kind,
                    "the commands fallback was not built; commands run without one"
                );
                None
            }
        });
    // Issue 868: without its Commands model, stage 3 runs on the fallback, said in the log by
    // the provider and the error's kind alone.
    let (fields, fallback, fields_by_fallback) = match (fields, fallback) {
        (Ok(fields), fallback) => (fields, fallback, false),
        (Err(error), Some(fallback)) => {
            tracing::warn!(
                provider = %task.provider,
                kind = ?error.kind,
                "the Commands model was not built; the fallback fills commands in"
            );
            (fallback, None, true)
        }
        (Err(error), None) => return Err(error),
    };
    // The classifier sends cleanup's own reasoning to its model on its warm host (C-8).
    let classifier = StageModel::new(
        cleanup.inner().with_model(cleanup.model()),
        cleanup.reasoning().clone(),
    );
    let cleanup_calls_tools = config
        .provider(cleanup.host().provider())
        .is_some_and(|entry| {
            entry
                .models
                .iter()
                .any(|m| m.id == cleanup.model() && m.tools)
        });
    Ok(CommandModels {
        classifier,
        fields,
        fallback,
        fields_by_fallback,
        score: choice.score.clone(),
        cleanup_calls_tools,
    })
}

/// Whether a task runs on cleanup's provider and endpoint, so it can share its warm host.
fn on_host(task: &ResolvedTask, host: &crate::chat::ChatHost) -> bool {
    task.provider == host.provider() && task.endpoint.trim_end_matches('/') == host.endpoint()
}

/// A task's model for Chat and questions or for email (spec 560, R-23; specs/271-chat, R-14;
/// spec 381, R-28): `task` is [`Config::task`], or [`Config::task_with_model`] for Switch
/// model. It speaks its provider's own API (R-5): Messages for Anthropic, Responses for OpenAI,
/// chat completions for the rest. On the cleanup provider and endpoint it shares the live
/// cleanup host, whatever the protocol, so it finds the connection the key-down warm-up opened
/// (R-7); elsewhere it gets its own. A level the catalogue model does not take fails here, before
/// anything is sent (R-9). A provider without a key fails: a task never falls back to another
/// model (R-27), and mail never goes to a fallback (spec 381, R-28).
pub fn task_model(
    config: &Config,
    task: &ResolvedTask,
    keys: &dyn SecretStore,
    cleanup: &Cleanup,
) -> Result<AnswersModel, Error> {
    let (provider, endpoint, model) = (&task.provider, &task.endpoint, &task.model);
    let protocol = protocol(config, provider)?;
    let listed = config.listed_model(provider, model);
    llm::check_level(provider, model, listed, task.reasoning.as_deref())?;
    let wire = task_wire(config, task, protocol);
    let cleanup = cleanup.main();
    let built = match protocol {
        Protocol::OpenaiChat | Protocol::OpenaiResponses | Protocol::AnthropicMessages
            if on_host(task, cleanup.host()) =>
        {
            cleanup.inner().with_model(model)
        }
        Protocol::OpenaiChat | Protocol::OpenaiResponses | Protocol::AnthropicMessages => {
            let key = key_for(config, provider, keys)?;
            own_model(protocol, provider, endpoint, model, &key, "tasks")?
        }
        other => return Err(wrong_role(provider, other, "tasks")),
    };
    Ok(AnswersModel::new(built, wire))
}

/// The model of exactly this task, with its own key and no fallback, for requests that say their own
/// reasoning: the notes of a meeting (spec 1293, R-28). It works without the dictation providers.
pub fn own_task_model(
    config: &Config,
    task: &ResolvedTask,
    keys: &dyn SecretStore,
) -> Result<AnyModel, Error> {
    let (provider, model) = (&task.provider, &task.model);
    let protocol = protocol(config, provider)?;
    let listed = config.listed_model(provider, model);
    llm::check_level(provider, model, listed, task.reasoning.as_deref())?;
    let key = key_for(config, provider, keys)?;
    own_model(protocol, provider, &task.endpoint, model, &key, "tasks")
}

/// A model of the layer on its own host (spec 560, R-3, R-7): the client of the protocol its
/// provider speaks. `role` names what it is for when the protocol cannot do it.
fn own_model(
    protocol: Protocol,
    provider: &str,
    endpoint: &str,
    model: &str,
    key: &str,
    role: &str,
) -> Result<AnyModel, Error> {
    match protocol {
        Protocol::OpenaiChat => OpenAiChat::new(provider, endpoint, model, key).map(AnyModel::Chat),
        Protocol::OpenaiResponses => {
            OpenAiResponses::new(provider, endpoint, model, key).map(AnyModel::Responses)
        }
        Protocol::AnthropicMessages => {
            AnthropicMessages::new(provider, endpoint, model, key).map(AnyModel::Messages)
        }
        other => Err(wrong_role(provider, other, role)),
    }
}

/// Settings' Test for the Commands row (specs/27-voice-commands, R-25; spec 560, R-54): one
/// tool-calling request to `task`, the model that runs commands (spec 1037, R-12a, R-16), which
/// must call the tool it is offered. A
/// model that answers in words, or a host that refuses tools, fails here instead of on the next
/// command.
///
/// The key is read when this is called; the request runs when the future is awaited.
pub fn check_commands(
    config: &Config,
    task: &ResolvedTask,
    keys: &dyn SecretStore,
) -> Result<impl std::future::Future<Output = Result<(), Error>> + Send + use<>, Error> {
    use hyperme_core::commands::stages::{CommandModel, ModelAnswer};
    use hyperme_core::commands::tools::ToolRegistry;
    let model = fields_model(config, task, keys)?;
    let task = task.clone();
    Ok(async move {
        let registry = ToolRegistry::built_in();
        let tools: Vec<_> = registry.get("just_dictation").into_iter().collect();
        match model
            .call_tool("Call just_dictation.", "<command>test</command>", &tools)
            .await?
        {
            ModelAnswer::Calls(calls) if !calls.is_empty() => Ok(()),
            _ => Err(Error {
                kind: ErrorKind::Other,
                message: format!(
                    "{}: {} did not call a tool; pick a model that can",
                    task.provider, task.model
                ),
            }),
        }
    })
}

/// What a task sends for reasoning on its provider's protocol: the one mapping the config's
/// migration uses too ([`config::reasoning_wire`]; spec 560, R-11 to R-11c).
fn task_wire(config: &Config, task: &ResolvedTask, protocol: Protocol) -> ReasoningWire {
    config::reasoning_wire(
        protocol,
        config.listed_model(&task.provider, &task.model),
        task.reasoning.as_deref(),
    )
}

/// What a cleanup's `reasoning_effort` sends on its provider's protocol: what the word meant
/// over chat completions (R-24, R-35; [`config::cleanup_wire`]).
fn cleanup_wire(config: &Config, c: &config::Cleanup, protocol: Protocol) -> ReasoningWire {
    config::cleanup_wire(
        protocol,
        config.listed_model(&c.provider, &c.model),
        &c.reasoning_effort,
    )
}

/// Stage 3's model on the protocol the task's provider speaks (issue #547; spec 560, R-3), on
/// its own host.
fn fields_model(
    config: &Config,
    task: &ResolvedTask,
    keys: &dyn SecretStore,
) -> Result<StageModel, Error> {
    let (provider, endpoint, model) = (&task.provider, &task.endpoint, &task.model);
    let key = key_for(config, provider, keys)?;
    let protocol = protocol(config, provider)?;
    let built = own_model(protocol, provider, endpoint, model, &key, "commands")?;
    Ok(StageModel::new(built, task_wire(config, task, protocol)))
}

/// Stage 3's fallback: cleanup's fallback provider and model (spec 27, R-21) on the protocol its
/// provider speaks (spec 560, R-24a), so Claude is asked through Messages and OpenAI through
/// Responses. Its reasoning is what cleanup's fallback sends ([`config::cleanup_wire`]): Luna's
/// `none` stays `reasoning.effort: none`, and Claude does not think, as cleanup's fallback runs
/// it.
fn fallback_model(
    config: &Config,
    fallback: &config::Cleanup,
    keys: &dyn SecretStore,
) -> Result<StageModel, Error> {
    let (provider, model) = (&fallback.provider, &fallback.model);
    let key = key_for(config, provider, keys)?;
    let protocol = protocol(config, provider)?;
    let built = own_model(
        protocol,
        provider,
        &fallback.endpoint,
        model,
        &key,
        "commands",
    )?;
    Ok(StageModel::new(
        built,
        cleanup_wire(config, fallback, protocol),
    ))
}

/// Both providers the config names. Fails without building either if one cannot be built, so
/// the app keeps the providers it has (R-12).
pub fn resolve(
    config: &Config,
    keys: &dyn SecretStore,
) -> Result<Providers<Speech, Cleanup>, Error> {
    Ok(Providers {
        speech: speech_with_fallback(config, keys)?,
        cleanup: cleanup_with_fallback(config, keys)?,
    })
}

/// The providers with the user's dictionary, as they are built at launch and on each switch
/// (spec 93, R-4; #1043, AC-7): its line in both cleanup prompts, its written forms as the speech
/// provider's words to expect (main and fallback). `cap` is `dictation.dictionary_prompt_cap`.
pub fn with_dictionary(
    providers: Providers<Speech, Cleanup>,
    dictionary: &Dictionary,
    cap: usize,
) -> Providers<Speech, Cleanup> {
    providers.speech.set_terms(&dictionary.speech_terms());
    Providers {
        cleanup: providers
            .cleanup
            .with_dictionary(&dictionary.prompt_line(cap)),
        ..providers
    }
}

fn protocol(config: &Config, provider: &str) -> Result<Protocol, Error> {
    // A parsed config always names providers in its catalogue; this guards hand-built ones.
    config
        .provider(provider)
        .map(|p| p.protocol)
        .ok_or_else(|| Error {
            kind: ErrorKind::Other,
            message: format!("{provider} is not in the provider catalogue"),
        })
}

fn wrong_role(provider: &str, protocol: Protocol, role: &str) -> Error {
    Error {
        kind: ErrorKind::Other,
        message: format!(
            "{provider} speaks {}, which cannot do {role}",
            protocol.name()
        ),
    }
}
