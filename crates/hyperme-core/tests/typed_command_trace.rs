//! #617 AC-1, AC-2: a command typed in the ask box that runs past the deadline leaves a trace of
//! its own and one warning that names the stage, with none of the words.
//!
//! Its own test binary, as `commands_trace.rs`: the trace layer sees only spans whose callsites
//! first register under its dispatcher.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::commands::keywords::KeywordTable;
use hyperme_core::commands::stages::{CommandModel, Context, ModelAnswer, Stages, Understood};
use hyperme_core::commands::tools::{Tool, ToolRegistry};
use hyperme_core::config::Config;
use hyperme_core::trace::{FinishedTrace, TYPED_COMMAND, TraceLayer, TraceSink};
use hyperme_core::traits::Error;
use time::macros::datetime;
use tracing::Instrument;
use tracing::field::{Field, Visit};
use tracing::instrument::WithSubscriber;
use tracing_subscriber::layer::{Context as LayerContext, Layer, SubscriberExt};

/// Classifies as `tasks`; stage 3 never answers in time.
struct Slow;

impl CommandModel for Slow {
    async fn classify(&self, _: &str, _: &str) -> Result<String, Error> {
        Ok("tasks".to_owned())
    }

    async fn call_tool(&self, _: &str, _: &str, _: &[&Tool]) -> Result<ModelAnswer, Error> {
        tokio::time::sleep(Duration::from_secs(30)).await;
        Ok(ModelAnswer::Invalid)
    }
}

#[derive(Default)]
struct Sink(Mutex<Vec<FinishedTrace>>);

impl TraceSink for Sink {
    fn finished(&self, trace: &FinishedTrace) {
        self.0.lock().unwrap().push(trace.clone());
    }
}

/// The warnings logged, as text.
#[derive(Clone, Default)]
struct Warnings(Arc<Mutex<Vec<String>>>);

impl<S: tracing::Subscriber> Layer<S> for Warnings {
    fn on_event(&self, event: &tracing::Event<'_>, _: LayerContext<'_, S>) {
        struct Text<'a>(&'a mut String);
        impl Visit for Text<'_> {
            fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
                self.0.push_str(&format!("{}={value:?} ", field.name()));
            }
        }
        if *event.metadata().level() == tracing::Level::WARN {
            let mut line = String::new();
            event.record(&mut Text(&mut line));
            self.0.lock().unwrap().push(line);
        }
    }
}

/// AC-1: the typed command's trace has its kind, outcome `failed` and error kind `deadline`, and
/// one warning names the stage that ran out of time (stage 3, after a stage 1 miss). AC-2: the
/// trace shows stage 1 missed and the row the classifier named. No words anywhere.
#[tokio::test]
async fn a_typed_command_past_the_deadline_leaves_a_trace_and_one_warning() {
    let sink = Arc::new(Sink::default());
    let sinks: Vec<Arc<dyn TraceSink>> = vec![sink.clone()];
    let warnings = Warnings::default();
    let dispatch = tracing::Dispatch::new(
        tracing_subscriber::registry()
            .with(TraceLayer::new(sinks))
            .with(warnings.clone()),
    );
    let config = Config::default();
    let registry = ToolRegistry::built_in();
    let table = KeywordTable::new(&config.commands.keywords);
    let stages = Stages {
        registry: &registry,
        table: &table,
        classifier: &Slow,
        fields: &Slow,
        fallback: None,
        joined: None,
        deadline: Duration::from_millis(100),
    };
    let context = Context {
        now: datetime!(2026-11-26 09:00),
        rules: hyperme_core::tasks::DayRules::default(),
        time_zone: "Europe/Madrid".to_owned(),
        app: None,
        dictionary: String::new(),
        selection: None,
    };
    async {
        let root = hyperme_core::trace::typed_command();
        let understood = stages
            .understand("pasa lo del seguro del coche al lunes", &context)
            .instrument(root.clone())
            .await;
        assert!(matches!(understood, Understood::TooLong), "{understood:?}");
        root.record("outcome", "failed");
        root.record("error_kind", "deadline");
    }
    .with_subscriber(dispatch)
    .await;

    let traces = sink.0.lock().unwrap().clone();
    assert_eq!(traces.len(), 1);
    let trace = &traces[0];
    assert_eq!(trace.root().name, TYPED_COMMAND);
    assert_eq!(trace.root().name("outcome"), Some("failed"));
    assert_eq!(trace.root().name("error_kind"), Some("deadline"));
    assert_eq!(trace.span("router").unwrap().name("stage1"), Some("miss"));
    assert_eq!(trace.span("classifier").unwrap().name("row"), Some("tasks"));
    assert!(trace.span("fields").is_some());

    let warnings = warnings.0.lock().unwrap().clone();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("fields"), "{warnings:?}");
    assert!(warnings[0].contains("stage 1 miss"), "{warnings:?}");
    for text in [format!("{trace:?}"), warnings[0].clone()] {
        assert!(!text.contains("seguro"), "no words: {text}");
    }
}
