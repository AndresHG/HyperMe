//! One client per protocol, chosen at run time (specs/96-provider-settings, design.md, "Enum
//! dispatch"). The traits return `impl Future`, so they cannot be trait objects without boxing
//! every call; an enum over the protocols costs one `match` per call and keeps the engine
//! generic. Adding a protocol adds a variant here; the engine and its tests do not change.
//!
//! [`resolve`] builds the providers a config names. The app uses it at launch, after each
//! change in Settings, and for Test, so Test and dictation cannot disagree.

use std::sync::Arc;

use hyperme_core::config::{self, Config, Protocol, ReasoningWire, ResolvedTask, Role, Task};
use hyperme_core::dictation::Providers;
use hyperme_core::fallback::Fallback;
use hyperme_core::secrets::SecretStore;
use hyperme_core::traits::{
    CleanupProvider, Error, ErrorKind, LiveSession, SpeechProvider, TextEditor, Transcript, Via,
};

use crate::assemblyai::{AssemblyAi, AssemblyAiSession};
use crate::cleanup::ChatCleanup;
use crate::commands::{ChatModel, FieldsModel, MessagesModel, ResponsesModel};
use crate::openai_rt::{OpenAiRealtime, OpenAiSession};
use crate::soniox::{Soniox, SonioxSession};
use crate::speechmatics::{Speechmatics, SpeechmaticsSession};
use crate::transcribe::{Upload, UploadSession};

/// A speech provider of any protocol the app has.
#[derive(Debug)]
pub enum AnySpeech {
    Speechmatics(Speechmatics),
    OpenAi(OpenAiRealtime),
    Soniox(Soniox),
    AssemblyAi(AssemblyAi),
    Upload(Upload),
}

/// A live session of any speech protocol.
#[derive(Debug)]
pub enum AnySession {
    Speechmatics(SpeechmaticsSession),
    OpenAi(OpenAiSession),
    Soniox(SonioxSession),
    AssemblyAi(AssemblyAiSession),
    Upload(UploadSession),
}

/// A cleanup provider of any protocol the app has. Every cleanup host today speaks the
/// OpenAI-compatible chat protocol.
#[derive(Debug)]
pub enum AnyCleanup {
    Chat(ChatCleanup),
}

impl SpeechProvider for AnySpeech {
    type Session = AnySession;

    async fn open(&self) -> Result<AnySession, Error> {
        match self {
            AnySpeech::Speechmatics(p) => p.open().await.map(AnySession::Speechmatics),
            AnySpeech::OpenAi(p) => p.open().await.map(AnySession::OpenAi),
            AnySpeech::Soniox(p) => p.open().await.map(AnySession::Soniox),
            AnySpeech::AssemblyAi(p) => p.open().await.map(AnySession::AssemblyAi),
            AnySpeech::Upload(p) => p.open().await.map(AnySession::Upload),
        }
    }

    fn set_terms(&self, terms: &[String]) {
        match self {
            AnySpeech::Speechmatics(p) => p.set_terms(terms),
            AnySpeech::OpenAi(p) => p.set_terms(terms),
            AnySpeech::Soniox(p) => p.set_terms(terms),
            AnySpeech::AssemblyAi(p) => p.set_terms(terms),
            AnySpeech::Upload(p) => p.set_terms(terms),
        }
    }
}

impl LiveSession for AnySession {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        match self {
            AnySession::Speechmatics(s) => s.send_audio(pcm).await,
            AnySession::OpenAi(s) => s.send_audio(pcm).await,
            AnySession::Soniox(s) => s.send_audio(pcm).await,
            AnySession::AssemblyAi(s) => s.send_audio(pcm).await,
            AnySession::Upload(s) => s.send_audio(pcm).await,
        }
    }

    async fn finish(self) -> Result<Transcript, Error> {
        match self {
            AnySession::Speechmatics(s) => s.finish().await,
            AnySession::OpenAi(s) => s.finish().await,
            AnySession::Soniox(s) => s.finish().await,
            AnySession::AssemblyAi(s) => s.finish().await,
            AnySession::Upload(s) => s.finish().await,
        }
    }
}

impl CleanupProvider for AnyCleanup {
    fn set_dictionary(&self, line: &str) {
        match self {
            AnyCleanup::Chat(p) => p.set_dictionary(line),
        }
    }

    async fn warm(&self) -> Result<(), Error> {
        match self {
            AnyCleanup::Chat(p) => p.warm().await,
        }
    }

    async fn clean(
        &self,
        raw: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        match self {
            AnyCleanup::Chat(p) => p.clean(raw, app, on_text).await,
        }
    }
}

impl TextEditor for AnyCleanup {
    async fn edit(
        &self,
        instruction: &str,
        selection: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        match self {
            AnyCleanup::Chat(p) => p.edit(instruction, selection, app, on_text).await,
        }
    }
}

impl AnyCleanup {
    /// Settings' Test: the key and the chosen model together (R-13).
    pub async fn check(&self) -> Result<(), Error> {
        match self {
            AnyCleanup::Chat(p) => p.check().await,
        }
    }

    /// Adds the user's dictionary to the prompt (spec 93, R-4): `line` is
    /// `Dictionary::prompt_line()`.
    pub fn with_dictionary(self, line: &str) -> Self {
        self.set_dictionary(line);
        self
    }
}

/// The speech the engine uses: the role's provider, with its fallback when one is set and
/// ready (R-25, R-26, R-24a). Shared, so a session can open the fallback on release.
pub type Speech = Fallback<Arc<AnySpeech>>;

/// The cleanup the engine uses: the role's provider, with its fallback when one is set and
/// ready (R-24, R-24a).
pub type Cleanup = Fallback<AnyCleanup>;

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
        Protocol::SonioxRt => Ok(AnySpeech::Soniox(Soniox::new(s, key))),
        Protocol::AssemblyaiRt => Ok(AnySpeech::AssemblyAi(AssemblyAi::new(s, key))),
        Protocol::OpenaiTranscribe => Upload::new(s, key).map(AnySpeech::Upload),
        other => Err(wrong_role(&s.provider, other, "speech")),
    }
}

/// The cleanup provider the config names, with its key.
pub fn cleanup(config: &Config, keys: &dyn SecretStore) -> Result<AnyCleanup, Error> {
    cleanup_for(config, &config.cleanup, keys)
}

/// The cleanup fallback the config names, alone, for its Test (R-24a). Fails when none is set.
pub fn cleanup_fallback(config: &Config, keys: &dyn SecretStore) -> Result<AnyCleanup, Error> {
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

fn cleanup_for(
    config: &Config,
    c: &config::Cleanup,
    keys: &dyn SecretStore,
) -> Result<AnyCleanup, Error> {
    let key = key_for(config, &c.provider, keys)?;
    match protocol(config, &c.provider)? {
        // Spec 560, R-35: on OpenAI's and Anthropic's own APIs cleanup keeps posting today's
        // request to the same host's `/chat/completions` until slice 3.
        Protocol::OpenaiChat | Protocol::OpenaiResponses | Protocol::AnthropicMessages => {
            ChatCleanup::new(c, &key)
                .map(|p| AnyCleanup::Chat(p.with_edit_prompt(&config.edit.prompt)))
        }
        other => Err(wrong_role(&c.provider, other, "cleanup")),
    }
}

/// The models of a voice command (specs/27-voice-commands): stage 2 on the cleanup provider
/// itself, sharing its warm host (C-8); stage 3 on the commands task's model (spec 560, R-23),
/// on whichever protocol it speaks (issue #547), sharing cleanup's host too when it is the same
/// provider and endpoint over chat completions; and the cleanup fallback for stage 3 (R-21),
/// skipped when it cannot be built so it never blocks a command. `cleanup` is the live cleanup
/// provider, the one warmed on key-down.
#[derive(Debug)]
pub struct CommandModels {
    pub classifier: ChatModel,
    pub fields: FieldsModel,
    pub fallback: Option<FieldsModel>,
}

pub fn command_models(
    config: &Config,
    keys: &dyn SecretStore,
    cleanup: &Cleanup,
) -> Result<CommandModels, Error> {
    let AnyCleanup::Chat(cleanup) = cleanup.main();
    let task = config.task(Task::Commands);
    let host = cleanup.host();
    let fields =
        if protocol(config, &task.provider)? == Protocol::OpenaiChat && on_host(&task, host) {
            FieldsModel::Chat(ChatModel::on(
                host.clone(),
                &task.model,
                &chat_effort(config, &task),
            ))
        } else {
            fields_model(config, &task, keys)?
        };
    let fallback = config.cleanup_fallback().and_then(|f| {
        chat_model(
            config,
            &f.provider,
            &f.endpoint,
            &f.model,
            &f.reasoning_effort,
            keys,
        )
        .ok()
        .map(FieldsModel::Chat)
    });
    Ok(CommandModels {
        classifier: ChatModel::classifier_for(cleanup),
        fields,
        fallback,
    })
}

/// Whether a task runs on cleanup's provider and endpoint, so it can share its warm host.
fn on_host(task: &ResolvedTask, host: &crate::chat::ChatHost) -> bool {
    task.provider == host.provider() && task.endpoint.trim_end_matches('/') == host.endpoint()
}

/// A task's model for Chat and questions or for email (spec 560, R-23; specs/271-chat, R-14;
/// spec 381, R-28): `task` is [`Config::task`], or [`Config::task_with_model`] for Switch
/// model. Until slice 1b it asks over chat completions on every protocol, as Chat always did
/// (Anthropic's at its compatibility layer). On the cleanup provider and endpoint it shares the
/// live cleanup host, so it finds the connection the key-down warm-up opened; elsewhere it gets
/// its own. A provider without a key fails: a task never falls back to another model (R-27).
pub fn task_model(
    config: &Config,
    task: &ResolvedTask,
    keys: &dyn SecretStore,
    cleanup: &Cleanup,
) -> Result<ChatModel, Error> {
    let AnyCleanup::Chat(cleanup) = cleanup.main();
    let host = cleanup.host();
    let effort = chat_effort(config, task);
    if on_host(task, host) {
        return Ok(ChatModel::on(host.clone(), &task.model, &effort));
    }
    chat_model(
        config,
        &task.provider,
        &task.endpoint,
        &task.model,
        &effort,
        keys,
    )
}

/// Settings' Test for the Commands row (specs/27-voice-commands, R-25; spec 560, R-54): one
/// tool-calling request to the commands task's model, which must call the tool it is offered. A
/// model that answers in words, or a host that refuses tools, fails here instead of on the next
/// command.
///
/// The key is read when this is called; the request runs when the future is awaited.
pub fn check_commands(
    config: &Config,
    keys: &dyn SecretStore,
) -> Result<impl std::future::Future<Output = Result<(), Error>> + Send + use<>, Error> {
    use hyperme_core::commands::stages::{CommandModel, ModelAnswer};
    use hyperme_core::commands::tools::ToolRegistry;
    let task = config.task(Task::Commands);
    let model = fields_model(config, &task, keys)?;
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

/// The `reasoning_effort` a task sends over chat completions: the OpenAI word of its wire, or
/// `off` for none. Claude, asked at Anthropic's compatibility layer until slice 1b, gets none,
/// as before: that layer ignores the field.
fn chat_effort(config: &Config, task: &ResolvedTask) -> String {
    let protocol = config
        .provider(&task.provider)
        .map_or(Protocol::OpenaiChat, |p| p.protocol);
    match task_wire(config, task, protocol) {
        ReasoningWire::Effort(word) => word,
        _ => "off".to_owned(),
    }
}

/// Stage 3's model on the protocol the task's provider speaks (issue #547), its wire in the
/// words each existing client takes (slice 1b's layer takes the wire itself).
fn fields_model(
    config: &Config,
    task: &ResolvedTask,
    keys: &dyn SecretStore,
) -> Result<FieldsModel, Error> {
    let (provider, endpoint, model) = (&task.provider, &task.endpoint, &task.model);
    let key = key_for(config, provider, keys)?;
    let protocol = protocol(config, provider)?;
    let wire = task_wire(config, task, protocol);
    match protocol {
        Protocol::OpenaiChat => {
            ChatModel::new(provider, endpoint, model, &chat_effort(config, task), &key)
                .map(FieldsModel::Chat)
        }
        Protocol::OpenaiResponses => {
            // The client leaves `reasoning` out for `off`.
            let effort = match &wire {
                ReasoningWire::Effort(word) => word.as_str(),
                _ => "off",
            };
            ResponsesModel::new(provider, endpoint, model, effort, &key).map(FieldsModel::Responses)
        }
        Protocol::AnthropicMessages => {
            let effort = match &wire {
                ReasoningWire::Disabled | ReasoningWire::Omit | ReasoningWire::Effort(_) => "off",
                ReasoningWire::BetweenTools => "between-tools",
                ReasoningWire::Adaptive(level) => level.as_str(),
            };
            let built = MessagesModel::new(provider, endpoint, model, effort, &key)?;
            Ok(FieldsModel::Messages(if wire == ReasoningWire::Omit {
                built.leave_thinking_to_provider()
            } else {
                built
            }))
        }
        other => Err(wrong_role(provider, other, "commands")),
    }
}

/// A model over chat completions, as cleanup's fallback and the chat and email tasks ask until
/// spec 560's slices 1b and 2: on OpenAI's and Anthropic's hosts too, which serve it at the
/// same base URL (R-35). `reasoning_effort` is sent as written; `off` leaves it out.
fn chat_model(
    config: &Config,
    provider: &str,
    endpoint: &str,
    model: &str,
    reasoning_effort: &str,
    keys: &dyn SecretStore,
) -> Result<ChatModel, Error> {
    let key = key_for(config, provider, keys)?;
    match protocol(config, provider)? {
        Protocol::OpenaiChat | Protocol::OpenaiResponses | Protocol::AnthropicMessages => {
            ChatModel::new(provider, endpoint, model, reasoning_effort, &key)
        }
        other => Err(wrong_role(provider, other, "tasks")),
    }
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
