//! Local traces (specs/182-trace-store): the span names and fields a dictation records, the
//! layer that turns closed spans into one [`FinishedTrace`] per dictation, and the timing log
//! rebuilt on those traces (spec 25 R-30, spec 182 R-12).
//!
//! The core only creates spans; where they go is chosen when the app installs its subscriber.
//! Fields are declared in [`SCHEMA`]: the layer keeps those and drops anything else, so text can
//! never reach a trace (spec 182 R-5).

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::time::Instant;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Span, Subscriber};
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::registry::LookupSpan;

use crate::traits::{EditTiming, TimingLine, TimingLog};

/// Runs a future (such as [`crate::dictation::Engine::run`]) with a given subscriber, for tools
/// and tests that do not install a global one.
pub use tracing::instrument::WithSubscriber;

/// A subscriber that collects traces into `sinks`: what the app installs, and what tools and
/// tests run the engine with.
pub fn subscriber(sinks: Vec<Arc<dyn TraceSink>>) -> tracing::Dispatch {
    use tracing_subscriber::layer::SubscriberExt;
    tracing::Dispatch::new(tracing_subscriber::registry().with(TraceLayer::new(sinks)))
}

/// [`subscriber`] with the warnings and errors file (R-14) as well.
pub fn subscriber_with(
    sinks: Vec<Arc<dyn TraceSink>>,
    warnings: crate::warnings::WarningsLayer,
) -> tracing::Dispatch {
    subscriber_layers(sinks, warnings, Vec::new())
}

/// A layer added under HyperMe's own: a developer export (R-15, R-16).
pub type ExtraLayer = Box<dyn Layer<tracing_subscriber::Registry> + Send + Sync>;

/// [`subscriber_with`] plus `extra` layers, such as the developer exports of
/// `hyperme-devtrace`.
pub fn subscriber_layers(
    sinks: Vec<Arc<dyn TraceSink>>,
    warnings: crate::warnings::WarningsLayer,
    extra: Vec<ExtraLayer>,
) -> tracing::Dispatch {
    use tracing_subscriber::layer::SubscriberExt;
    tracing::Dispatch::new(
        tracing_subscriber::registry()
            // An empty list of layers would report a level hint of OFF and silence the rest.
            .with((!extra.is_empty()).then_some(extra))
            .with(TraceLayer::new(sinks))
            .with(warnings),
    )
}

/// Installs [`subscriber_layers`] for the whole process, once, as the app does at start-up.
/// Returns `false` if a subscriber was already installed.
pub fn install_with(
    sinks: Vec<Arc<dyn TraceSink>>,
    warnings: crate::warnings::WarningsLayer,
    extra: Vec<ExtraLayer>,
) -> bool {
    tracing::dispatcher::set_global_default(subscriber_layers(sinks, warnings, extra)).is_ok()
}

/// Installs [`subscriber`] for the whole process, once, as the app does at start-up. Returns
/// `false` if a subscriber was already installed.
pub fn install(sinks: Vec<Arc<dyn TraceSink>>) -> bool {
    tracing::dispatcher::set_global_default(subscriber(sinks)).is_ok()
}

/// The root span of one dictation or retry.
pub const DICTATION: &str = "dictation";
/// Key-down to the first captured sample.
pub const MIC_START: &str = "mic_start";
/// Key-down to key release (or the maximum length).
pub const CAPTURE: &str = "capture";
/// Key release (or the retry's start) to the final transcript.
pub const SPEECH: &str = "speech";
/// The dictionary pass over the transcript.
pub const DICTIONARY: &str = "dictionary";
/// The cleanup call, with a `first_token` event.
pub const CLEANUP: &str = "cleanup";
/// The text ready to the paste (or copy) sent.
pub const INSERT: &str = "insert";
/// The event on [`CLEANUP`] when its first cleaned token arrives.
pub const FIRST_TOKEN: &str = "first_token";
/// The event on [`ANSWER`] when Hyper's agent shows its first step (spec 922, AC-42): its time, and never
/// what the step says. Apart from [`FIRST_TOKEN`], which Chat's budget reads.
pub const FIRST_STEP: &str = "first_step";
/// Saving the finished dictation to the history, after the paste or copy (#195).
pub const HISTORY_WRITE: &str = "history_write";
/// "Mute audio while dictating" muting the output, after the start sound (#1075): whether it
/// muted, and the output's kind and sample rate. Never its name.
pub const OUTPUT_MUTE: &str = "output_mute";
/// The output given back at the stop (#1075): whether every switch went back, the kind and
/// sample rate then.
pub const OUTPUT_RESTORE: &str = "output_restore";

/// The root span of one question to Chat (spec 271, R-23); its kind in the trace store.
pub const QUESTION: &str = "question";
/// Key release to the question routed: speech, the dictionary and the router.
pub const ROUTE: &str = "route";
/// The answers request, with a [`FIRST_TOKEN`] event; it ends with the last token.
pub const ANSWER: &str = "answer";
/// A command handed to the command handler (spec 27, R-29): from the hand-over to the
/// handler's decision, with the tool it called.
pub const COMMAND: &str = "command";
/// The root span of one command typed in the quick sheet's ask box (#617): the stages it runs,
/// its outcome and, when the deadline passed, `error_kind = "deadline"`.
pub const TYPED_COMMAND: &str = "typed_command";
/// Stage 1, the keyword table (R-8), with whether it matched and the row a match names.
pub const ROUTER: &str = "router";
/// Stage 2, the classifier (R-8a), with the row it named (#617).
pub const CLASSIFIER: &str = "classifier";
/// Stage 3, the tool call (R-9): the tools offered, the attempts and whether the fallback
/// answered.
pub const FIELDS: &str = "fields";
/// The root span of one Draft on a mail (spec 381, R-33): from the press to the card, with the
/// outcome and the answers provider and model. Never a subject, an address or mail text.
pub const DRAFT: &str = "draft";
/// The root span of a Draft's save after ↵ (spec 381, R-33): the `create_draft` call alone.
pub const DRAFT_WRITE: &str = "draft_write";
/// One thread read for a Draft or a summary (spec 381, R-33), with the messages read.
pub const MAIL_READ: &str = "mail_read";

/// What a declared field may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    U64,
    Bool,
    /// A short name: an enum value, a language code, or a provider or model name. Never text.
    Name,
}

/// Every span the layer keeps, with the only fields it keeps for each (spec 182 R-3, R-4, R-5).
pub const SCHEMA: &[(&str, &[(&str, Kind)])] = &[
    (
        DICTATION,
        &[
            ("history_id", Kind::U64),
            // A key no other trace has, for a command log row to find its own trace even after
            // its history id is reused (review of PR 365).
            ("trace_key", Kind::U64),
            ("retry_of", Kind::U64),
            // #1224 AC-10: how long before this span started the key was pressed.
            ("press_wait_us", Kind::U64),
            ("outcome", Kind::Name),
            ("error_kind", Kind::Name),
            ("language", Kind::Name),
            ("words", Kind::U64),
            ("fallback", Kind::Bool),
            ("speech_provider", Kind::Name),
            ("speech_model", Kind::Name),
            ("cleanup_provider", Kind::Name),
            ("cleanup_model", Kind::Name),
            ("cleanup_level", Kind::Name),
            ("cleanup_via", Kind::Name),
            ("cleanup_via_model", Kind::Name),
            // Issue #1036: the main cleanup provider answered with its limit.
            ("cleanup_limited", Kind::Bool),
            ("speech_via", Kind::Name),
            ("speech_via_model", Kind::Name),
            // Spec 151, R-29: a voice edit's selection, numbers and the read path only.
            ("edit_read", Kind::Name),
            ("selection_words", Kind::U64),
            ("selection_read_ms", Kind::U64),
        ],
    ),
    (
        MIC_START,
        &[
            ("no_audio", Kind::Bool),
            // #1224: how long before this span closed (the first frame) the first sample was
            // captured, as the microphone told it at that instant.
            ("first_sample_ago_us", Kind::U64),
            // Spec 671 AC-18: how the microphone is connected, one of five fixed words or
            // `unknown`, never its name or id.
            ("input", Kind::Name),
        ],
    ),
    (CAPTURE, &[]),
    (
        SPEECH,
        &[("audio_bytes", Kind::U64), ("attempts", Kind::U64)],
    ),
    (DICTIONARY, &[("entries_applied", Kind::U64)]),
    (
        CLEANUP,
        &[
            ("tokens_in", Kind::U64),
            ("tokens_out", Kind::U64),
            ("attempts", Kind::U64),
        ],
    ),
    (INSERT, &[]),
    (HISTORY_WRITE, &[]),
    (
        OUTPUT_MUTE,
        &[
            ("applied", Kind::Bool),
            ("output", Kind::Name),
            ("rate_hz", Kind::U64),
        ],
    ),
    (
        OUTPUT_RESTORE,
        &[
            ("restored", Kind::Bool),
            ("output", Kind::Name),
            ("rate_hz", Kind::U64),
        ],
    ),
    (
        QUESTION,
        &[
            ("turn_id", Kind::U64),
            ("outcome", Kind::Name),
            ("error_kind", Kind::Name),
            ("day_context_offered", Kind::Bool),
            ("day_context_called", Kind::Bool),
            // Spec 560, R-62: the task, its provider, model and reasoning level.
            ("task", Kind::Name),
            ("task_provider", Kind::Name),
            ("task_model", Kind::Name),
            ("task_reasoning", Kind::Name),
        ],
    ),
    (ROUTE, &[]),
    (
        ANSWER,
        &[("tokens_in", Kind::U64), ("tokens_out", Kind::U64)],
    ),
    (COMMAND, &[("tool", Kind::Name)]),
    (
        TYPED_COMMAND,
        &[("outcome", Kind::Name), ("error_kind", Kind::Name)],
    ),
    (ROUTER, &[("stage1", Kind::Name), ("row", Kind::Name)]),
    (CLASSIFIER, &[("row", Kind::Name)]),
    (
        FIELDS,
        &[
            ("tools_offered", Kind::U64),
            ("attempts", Kind::U64),
            ("fallback", Kind::Bool),
        ],
    ),
    (
        DRAFT,
        &[
            ("outcome", Kind::Name),
            ("error_kind", Kind::Name),
            // Spec 560, R-62: the task, its provider, model and reasoning level.
            ("task", Kind::Name),
            ("task_provider", Kind::Name),
            ("task_model", Kind::Name),
            ("task_reasoning", Kind::Name),
        ],
    ),
    (
        DRAFT_WRITE,
        &[("outcome", Kind::Name), ("error_kind", Kind::Name)],
    ),
    (MAIL_READ, &[("messages", Kind::U64)]),
];

/// The spans that start a trace: a dictation, a question (spec 271, R-23), a Draft and its save
/// (spec 381, R-33), or a typed command (#617).
const ROOTS: &[&str] = &[DICTATION, QUESTION, DRAFT, DRAFT_WRITE, TYPED_COMMAND];

/// Events the layer keeps, by name, on the span they belong to.
const EVENTS: &[&str] = &[FIRST_TOKEN, FIRST_STEP];

/// The longest [`Kind::Name`] value kept.
const NAME_MAX: usize = 64;

fn declared(span: &str) -> Option<&'static [(&'static str, Kind)]> {
    SCHEMA
        .iter()
        .find(|(name, _)| *name == span)
        .map(|(_, fields)| *fields)
}

/// One field value in a finished trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    U64(u64),
    Bool(bool),
    Name(String),
}

/// One closed span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishedSpan {
    pub name: &'static str,
    /// Index of the parent in [`FinishedTrace::spans`]; `None` for the root.
    pub parent: Option<usize>,
    /// Microseconds from the root's start.
    pub start_us: u64,
    pub duration_us: u64,
    pub fields: Vec<(&'static str, FieldValue)>,
    /// Event name and its offset in microseconds from the root's start.
    pub events: Vec<(&'static str, u64)>,
}

impl FinishedSpan {
    pub fn end_us(&self) -> u64 {
        self.start_us + self.duration_us
    }

    pub fn field(&self, name: &str) -> Option<&FieldValue> {
        self.fields.iter().find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    pub fn u64(&self, name: &str) -> Option<u64> {
        match self.field(name) {
            Some(FieldValue::U64(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn bool(&self, name: &str) -> Option<bool> {
        match self.field(name) {
            Some(FieldValue::Bool(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn name(&self, name: &str) -> Option<&str> {
        match self.field(name) {
            Some(FieldValue::Name(v)) => Some(v),
            _ => None,
        }
    }

    pub fn event_us(&self, name: &str) -> Option<u64> {
        self.events
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, at)| *at)
    }
}

/// One dictation's trace: the root first, then its descendants by start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishedTrace {
    pub spans: Vec<FinishedSpan>,
}

impl FinishedTrace {
    pub fn root(&self) -> &FinishedSpan {
        &self.spans[0]
    }

    /// The first span with this name.
    pub fn span(&self, name: &str) -> Option<&FinishedSpan> {
        self.spans.iter().find(|s| s.name == name)
    }
}

/// Where finished traces go: the timing log, and later the trace store. Called on the thread
/// that closed the root, so it must return quickly (spec 182 R-7, R-11).
pub trait TraceSink: Send + Sync + 'static {
    fn finished(&self, trace: &FinishedTrace);
}

/// A span the layer is following, kept in the registry's extensions.
struct Open {
    name: &'static str,
    start: Instant,
    fields: Vec<(&'static str, FieldValue)>,
    events: Vec<(&'static str, Instant)>,
}

/// The spans of a trace closed so far, kept on the root.
#[derive(Default)]
struct Closed {
    spans: Vec<(u64, Option<u64>, Open, Instant)>,
}

/// Keeps only declared fields of the declared kind.
struct Keep<'a> {
    declared: &'static [(&'static str, Kind)],
    fields: &'a mut Vec<(&'static str, FieldValue)>,
}

impl Keep<'_> {
    fn put(&mut self, field: &Field, value: FieldValue) {
        let Some((name, kind)) = self.declared.iter().find(|(n, _)| *n == field.name()) else {
            return;
        };
        let fits = match (&value, kind) {
            (FieldValue::U64(_), Kind::U64) | (FieldValue::Bool(_), Kind::Bool) => true,
            (FieldValue::Name(s), Kind::Name) => {
                s.len() <= NAME_MAX && !s.chars().any(|c| c.is_control())
            }
            _ => false,
        };
        if !fits {
            return;
        }
        self.fields.retain(|(n, _)| n != name);
        self.fields.push((name, value));
    }
}

impl Visit for Keep<'_> {
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.put(field, FieldValue::U64(value));
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        if let Ok(value) = u64::try_from(value) {
            self.put(field, FieldValue::U64(value));
        }
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.put(field, FieldValue::Bool(value));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.put(field, FieldValue::Name(value.to_owned()));
    }

    // Debug values (messages, structs) are never kept: they could hold anything.
    fn record_debug(&mut self, _field: &Field, _value: &dyn fmt::Debug) {}
}

/// Collects the spans of each dictation into a [`FinishedTrace`] and hands it to the sinks when
/// the root closes. Spans not in [`SCHEMA`] are ignored.
pub struct TraceLayer {
    sinks: Vec<Arc<dyn TraceSink>>,
}

impl fmt::Debug for TraceLayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TraceLayer")
            .field("sinks", &self.sinks.len())
            .finish()
    }
}

impl TraceLayer {
    pub fn new(sinks: Vec<Arc<dyn TraceSink>>) -> Self {
        TraceLayer { sinks }
    }
}

impl<S> Layer<S> for TraceLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let name = attrs.metadata().name();
        let Some(fields) = declared(name) else {
            return;
        };
        let Some(span) = ctx.span(id) else {
            return;
        };
        let mut open = Open {
            name,
            start: Instant::now(),
            fields: Vec::new(),
            events: Vec::new(),
        };
        attrs.record(&mut Keep {
            declared: fields,
            fields: &mut open.fields,
        });
        let mut extensions = span.extensions_mut();
        if ROOTS.contains(&name) {
            extensions.insert(Closed::default());
        }
        extensions.insert(open);
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else {
            return;
        };
        let mut extensions = span.extensions_mut();
        if let Some(open) = extensions.get_mut::<Open>() {
            let Some(fields) = declared(open.name) else {
                return;
            };
            values.record(&mut Keep {
                declared: fields,
                fields: &mut open.fields,
            });
        }
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let name = event.metadata().name();
        let Some(name) = EVENTS.iter().find(|n| **n == name) else {
            return;
        };
        let Some(span) = ctx.event_span(event) else {
            return;
        };
        if let Some(open) = span.extensions_mut().get_mut::<Open>() {
            open.events.push((name, Instant::now()));
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let end = Instant::now();
        let Some(span) = ctx.span(&id) else {
            return;
        };
        let Some(open) = span.extensions_mut().remove::<Open>() else {
            return;
        };
        // The nearest followed ancestor, and the dictation this span belongs to.
        let parent = span
            .scope()
            .skip(1)
            .find(|s| s.extensions().get::<Open>().is_some())
            .map(|s| s.id().into_u64());
        let root = span
            .scope()
            .find(|s| s.extensions().get::<Closed>().is_some());
        let Some(root) = root else {
            return;
        };
        if root.id() != id {
            if let Some(closed) = root.extensions_mut().get_mut::<Closed>() {
                closed.spans.push((id.into_u64(), parent, open, end));
            }
            return;
        }
        let Some(closed) = span.extensions_mut().remove::<Closed>() else {
            return;
        };
        let trace = assemble(id.into_u64(), open, end, closed);
        for sink in &self.sinks {
            sink.finished(&trace);
        }
    }
}

fn assemble(root_id: u64, root: Open, root_end: Instant, closed: Closed) -> FinishedTrace {
    let base = root.start;
    let us = |at: Instant| at.saturating_duration_since(base).as_micros() as u64;
    let mut children = closed.spans;
    children.sort_by_key(|(_, _, open, _)| open.start);
    let ids: Vec<u64> = std::iter::once(root_id)
        .chain(children.iter().map(|(id, ..)| *id))
        .collect();
    let finish = |open: Open, parent: Option<usize>, end: Instant| FinishedSpan {
        name: open.name,
        parent,
        start_us: us(open.start),
        duration_us: end.saturating_duration_since(open.start).as_micros() as u64,
        fields: open.fields,
        events: open.events.into_iter().map(|(n, at)| (n, us(at))).collect(),
    };
    let mut spans = vec![finish(root, None, root_end)];
    for (_, parent, open, end) in children {
        let parent = parent.and_then(|p| ids.iter().position(|id| *id == p));
        spans.push(finish(open, parent.or(Some(0)), end));
    }
    FinishedTrace { spans }
}

impl TimingLine {
    /// The timing log's line for a pasted dictation (spec 182 R-12), with the same columns and
    /// definitions as before traces: `None` for anything that did not paste, and for retries,
    /// which have no capture.
    pub fn from_trace(trace: &FinishedTrace) -> Option<TimingLine> {
        let root = trace.root();
        if root.name != DICTATION || root.name("outcome") != Some("pasted") {
            return None;
        }
        let ms = |us: u64| us / 1000;
        let release = trace.span(CAPTURE)?.end_us();
        let after = |at: u64| ms(at.saturating_sub(release));
        let insert = trace.span(INSERT)?;
        let mic = trace
            .span(MIC_START)
            .filter(|s| s.bool("no_audio") != Some(true));
        let first_audio = mic.map(|s| ms(s.end_us()));
        // #1224: from the key press: the wait for the engine, then the span's end less the age
        // the microphone gave at that end. No number without the press.
        let first_sample = mic.and_then(|s| {
            let wait = root.u64("press_wait_us")?;
            let ago = s.u64("first_sample_ago_us")?;
            // A sample after the frame would be a clock fault: no number rather than a 0.
            s.end_us().checked_sub(ago).map(|at| ms(wait + at))
        });
        Some(TimingLine {
            first_audio_ms: first_audio,
            first_sample_ms: first_sample,
            release_ms: ms(release),
            stt_ms: after(trace.span(SPEECH)?.end_us()),
            first_ms: trace
                .span(CLEANUP)
                .and_then(|s| s.event_us(FIRST_TOKEN))
                .map(after),
            total_ms: after(insert.start_us),
            paste_ms: after(insert.end_us()),
            language: root.name("language").map(str::to_owned),
            words: root.u64("words").unwrap_or(0) as usize,
            fallback: root.bool("fallback").unwrap_or(false),
            speech_via: root
                .name("speech_via")
                .zip(root.name("speech_via_model"))
                .map(|(p, m)| (p.to_owned(), m.to_owned())),
            cleanup_via: root
                .name("cleanup_via")
                .zip(root.name("cleanup_via_model"))
                .map(|(p, m)| (p.to_owned(), m.to_owned())),
            // Spec 151, R-29: `first_ms` is then the edit's first token, `total_ms` its last
            // and `paste_ms` key release to replaced.
            edit: root.name("edit_read").map(|read| EditTiming {
                read: read.to_owned(),
                words: root.u64("selection_words").unwrap_or(0) as usize,
                read_ms: root.u64("selection_read_ms").unwrap_or(0),
            }),
        })
    }
}

/// Writes the timing line of each pasted dictation while the timing switch is on (spec 25 R-30).
#[derive(Debug)]
pub struct TimingSink<T> {
    on: Arc<AtomicBool>,
    log: Mutex<T>,
}

impl<T: TimingLog> TimingSink<T> {
    /// `on` is shared with Settings, so turning timing on or off takes effect at once.
    pub fn new(on: Arc<AtomicBool>, log: T) -> Self {
        TimingSink {
            on,
            log: Mutex::new(log),
        }
    }
}

impl<T: TimingLog + Send + 'static> TraceSink for TimingSink<T> {
    fn finished(&self, trace: &FinishedTrace) {
        if !self.on.load(Ordering::Relaxed) {
            return;
        }
        if let Some(line) = TimingLine::from_trace(trace) {
            self.log
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .record(&line);
        }
    }
}

/// How a dictation ended, recorded on its root span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pasted,
    Copied,
    Failed,
    Cancelled,
    NothingHeard,
    /// A question handed to the question handler, which answered it (spec 27, spec 271).
    Answered,
    /// A command the command handler took (spec 27, slice 6).
    Acted,
}

impl Outcome {
    fn as_str(self) -> &'static str {
        match self {
            Outcome::Pasted => "pasted",
            Outcome::Copied => "copied",
            Outcome::Failed => "failed",
            Outcome::Cancelled => "cancelled",
            Outcome::NothingHeard => "nothing_heard",
            Outcome::Answered => "answered",
            Outcome::Acted => "acted",
        }
    }
}

/// The spans of one dictation, opened and closed by the engine at each stage. Dropping it closes
/// whatever is still open; a dictation that never set its outcome is recorded as cancelled (the
/// app quit, or an early return).
#[derive(Debug)]
pub struct DictationTrace {
    mic_start: Option<Span>,
    capture: Option<Span>,
    speech: Option<Span>,
    cleanup: Option<Span>,
    insert: Option<Span>,
    outcome: Option<Outcome>,
    key: u64,
    // Last, so every child closes before it.
    root: Span,
    /// The press that started it is recorded (`press_wait`).
    pressed: bool,
}

impl DictationTrace {
    /// A dictation from key-down: the root, `mic_start` and `capture` start now.
    pub fn dictation() -> Self {
        let root = new_root();
        let key = new_key();
        root.record("trace_key", key);
        DictationTrace {
            mic_start: Some(tracing::info_span!(
                parent: &root,
                "mic_start",
                no_audio = tracing::field::Empty,
                first_sample_ago_us = tracing::field::Empty,
                input = tracing::field::Empty
            )),
            capture: Some(tracing::info_span!(parent: &root, "capture")),
            speech: None,
            cleanup: None,
            insert: None,
            outcome: None,
            pressed: false,
            key,
            root,
        }
    }

    /// A retry of a saved dictation: the root and `speech` start now.
    pub fn retry(of: Option<i64>) -> Self {
        let root = new_root();
        if let Some(of) = of {
            root.record("retry_of", of);
        }
        let key = new_key();
        root.record("trace_key", key);
        let mut trace = DictationTrace {
            mic_start: None,
            capture: None,
            speech: None,
            cleanup: None,
            insert: None,
            outcome: None,
            pressed: false,
            key,
            root,
        };
        trace.speech = Some(trace.speech_span());
        trace
    }

    fn speech_span(&self) -> Span {
        tracing::info_span!(
            parent: &self.root,
            "speech",
            audio_bytes = tracing::field::Empty,
            attempts = tracing::field::Empty
        )
    }

    /// The key no other trace has (`trace_key`).
    pub fn key(&self) -> u64 {
        self.key
    }

    /// Runs `f` inside the dictation's root, so what it starts joins this trace: the output's
    /// mute and restore (#1075).
    pub fn in_scope<T>(&self, f: impl FnOnce() -> T) -> T {
        self.root.in_scope(f)
    }

    /// How long the key-down waited for the engine: from the press to this trace's start
    /// (#1224 AC-10). Only the first press counts: the second of a double tap can also come
    /// before a late engine starts.
    pub fn press_wait(&mut self, wait: std::time::Duration) {
        if !std::mem::replace(&mut self.pressed, true) {
            self.root.record("press_wait_us", wait.as_micros() as u64);
        }
    }

    pub fn history_id(&self, id: i64) {
        self.root.record("history_id", id);
    }

    /// The span a command's handler runs in (spec 27, R-29): the stages it runs open their own
    /// spans inside it, and it records the tool called.
    pub fn command(&self) -> Span {
        tracing::info_span!(parent: &self.root, "command", tool = tracing::field::Empty)
    }

    /// The first captured frame, with what the microphone knows at this instant (#1224): its
    /// kind (`unknown` when it cannot tell) and the age of its first sample, read last.
    pub fn first_audio(
        &mut self,
        input: Option<&'static str>,
        first_sample_ago: Option<std::time::Duration>,
    ) {
        if let Some(mic) = self.mic_start.take() {
            mic.record("input", input.unwrap_or("unknown"));
            if let Some(ago) = first_sample_ago {
                mic.record("first_sample_ago_us", ago.as_micros() as u64);
            }
        }
    }

    /// Key release: capture ends and speech starts.
    pub fn released(&mut self) {
        if let Some(mic) = self.mic_start.take() {
            mic.record("no_audio", true);
        }
        self.capture = None;
        self.speech = Some(self.speech_span());
    }

    /// The final transcript.
    pub fn transcript(&mut self, language: Option<&str>) {
        self.speech = None;
        if let Some(language) = language {
            self.root.record("language", language);
        }
    }

    /// The dictionary pass, already done, with how many entries it applied.
    pub fn dictionary(&self, applied: usize) {
        let span = tracing::info_span!(parent: &self.root, "dictionary", entries_applied = tracing::field::Empty);
        span.record("entries_applied", applied as u64);
    }

    pub fn words(&self, words: usize) {
        self.root.record("words", words as u64);
    }

    pub fn cleanup_started(&mut self) {
        self.cleanup = Some(tracing::info_span!(
            parent: &self.root,
            "cleanup",
            tokens_in = tracing::field::Empty,
            tokens_out = tracing::field::Empty,
            attempts = tracing::field::Empty
        ));
    }

    pub fn first_token(&self) {
        if let Some(cleanup) = &self.cleanup {
            tracing::info!(name: "first_token", parent: cleanup, "first_token");
        }
    }

    /// The text is ready: cleanup (if any) ends and the insert starts.
    pub fn ready(&mut self, fallback: bool) {
        self.cleanup = None;
        self.root.record("fallback", fallback);
        self.insert = Some(tracing::info_span!(parent: &self.root, "insert"));
    }

    /// A fallback speech provider transcribed the dictation (specs/96, R-27).
    pub fn speech_via(&self, provider: &str, model: &str) {
        self.root.record("speech_via", provider);
        self.root.record("speech_via_model", model);
    }

    /// A fallback cleanup provider answered (specs/96, R-27).
    pub fn cleanup_via(&self, provider: &str, model: &str) {
        self.root.record("cleanup_via", provider);
        self.root.record("cleanup_via_model", model);
    }

    /// Issue #1036: the main cleanup provider answered with its rate limit or quota, whether a
    /// fallback then cleaned the text or the raw transcript was pasted.
    pub fn cleanup_limited(&self) {
        self.root.record("cleanup_limited", true);
    }

    /// Spec 151, R-29: a voice edit, with how its selection was read (`ax` or `copy`), its
    /// length in words and how long the read took. Never the text.
    pub fn edit(&self, read: &'static str, words: usize, read_ms: u64) {
        self.root.record("edit_read", read);
        self.root.record("selection_words", words as u64);
        self.root.record("selection_read_ms", read_ms);
    }

    /// The paste or copy was sent.
    pub fn inserted(&mut self) {
        self.insert = None;
    }

    /// Runs `write`, the history write of the finished dictation, inside a `history_write` span
    /// (#195, R-2).
    pub fn history_write<T>(&self, write: impl FnOnce() -> T) -> T {
        let _span = tracing::info_span!(parent: &self.root, "history_write").entered();
        write()
    }

    pub fn end(&mut self, outcome: Outcome) {
        self.outcome = Some(outcome);
    }

    pub fn fail(&mut self, error_kind: &'static str) {
        self.root.record("error_kind", error_kind);
        self.outcome = Some(Outcome::Failed);
    }
}

/// The root of a command typed in the ask box (#617): the stages run inside it, and the caller
/// records its `outcome` and `error_kind`.
pub fn typed_command() -> Span {
    tracing::info_span!(
        "typed_command",
        outcome = tracing::field::Empty,
        error_kind = tracing::field::Empty,
    )
}

/// A trace's key: its start in microseconds since the Unix epoch, which no two dictations
/// share.
fn new_key() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_micros() as u64)
}

fn new_root() -> Span {
    tracing::info_span!(
        "dictation",
        history_id = tracing::field::Empty,
        trace_key = tracing::field::Empty,
        press_wait_us = tracing::field::Empty,
        retry_of = tracing::field::Empty,
        outcome = tracing::field::Empty,
        error_kind = tracing::field::Empty,
        language = tracing::field::Empty,
        words = tracing::field::Empty,
        fallback = tracing::field::Empty,
        cleanup_via = tracing::field::Empty,
        cleanup_via_model = tracing::field::Empty,
        cleanup_limited = tracing::field::Empty,
        speech_via = tracing::field::Empty,
        speech_via_model = tracing::field::Empty,
        edit_read = tracing::field::Empty,
        selection_words = tracing::field::Empty,
        selection_read_ms = tracing::field::Empty,
    )
}

impl Drop for DictationTrace {
    fn drop(&mut self) {
        let outcome = self.outcome.unwrap_or(Outcome::Cancelled);
        self.root.record("outcome", outcome.as_str());
        // Close the children before the root, in stage order.
        self.mic_start = None;
        self.capture = None;
        self.speech = None;
        self.cleanup = None;
        self.insert = None;
    }
}
