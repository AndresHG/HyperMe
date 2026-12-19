//! Spec 27 AC-13, R-29 (#284): a command's stages as spans in the dictation's trace.
//!
//! Its own test binary: the trace layer's spans are seen only by a dispatcher that exists when
//! their callsites first register, and other tests running the same stages on other threads at
//! the same time race that registration (tracing-core's interest cache). The app sets its one
//! dispatcher at startup, so it never meets this.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::commands::keywords::KeywordTable;
use hyperme_core::commands::stages::{
    CommandModel, Context, Joined, ModelAnswer, ReadBy, Rescue, Stages, Understood,
};
use hyperme_core::commands::tools::{Tool, ToolCall, ToolRegistry};
use hyperme_core::config::Config;
use hyperme_core::trace::{DictationTrace, FinishedTrace, Outcome, TraceLayer, TraceSink};
use hyperme_core::traits::Error;
use serde_json::json;
use time::macros::datetime;
use tracing::Instrument;
use tracing::instrument::WithSubscriber;
use tracing_subscriber::layer::SubscriberExt;

/// A model that classifies as `tasks` and answers from a script.
struct Fake(Mutex<Vec<Result<ModelAnswer, Error>>>);

impl Fake {
    fn new(answers: Vec<ModelAnswer>) -> Fake {
        Fake(Mutex::new(answers.into_iter().map(Ok).collect()))
    }
}

impl CommandModel for Fake {
    async fn classify(&self, _: &str, _: &str) -> Result<String, Error> {
        Ok("tasks".to_owned())
    }

    async fn call_tool(&self, _: &str, _: &str, _: &[&Tool]) -> Result<ModelAnswer, Error> {
        self.0.lock().unwrap().remove(0)
    }
}

fn update() -> ModelAnswer {
    ModelAnswer::Calls(vec![ToolCall {
        name: "update_task".to_owned(),
        arguments: json!({"task": "the car insurance", "day": "Monday"}),
    }])
}

/// One command run inside a dictation's trace, and that trace.
async fn traced(stages: Stages<'_, Fake, Fake>, context: &Context) -> FinishedTrace {
    let sink = Arc::new(Sink::default());
    let sinks: Vec<Arc<dyn TraceSink>> = vec![sink.clone()];
    let dispatch =
        tracing::Dispatch::new(tracing_subscriber::registry().with(TraceLayer::new(sinks)));
    async {
        let mut trace = DictationTrace::dictation();
        let understood = stages
            .understand("pasa lo del seguro del coche al lunes", context)
            .instrument(trace.command())
            .await;
        assert!(
            matches!(understood, Understood::Call { .. }),
            "{understood:?}"
        );
        trace.end(Outcome::Acted);
    }
    .with_subscriber(dispatch)
    .await;
    let traces = sink.0.lock().unwrap().clone();
    assert_eq!(traces.len(), 1);
    traces.into_iter().next().unwrap()
}

/// The names of the command's spans, in order, from `command` on.
fn names(trace: &FinishedTrace) -> Vec<&str> {
    trace
        .spans
        .iter()
        .map(|s| &*s.name)
        .skip_while(|name| *name != "command")
        .collect()
}

#[derive(Default)]
struct Sink(Mutex<Vec<FinishedTrace>>);

impl TraceSink for Sink {
    fn finished(&self, trace: &FinishedTrace) {
        self.0.lock().unwrap().push(trace.clone());
    }
}

/// Run inside the engine's `command` span, the stages are spans in the trace: the router with
/// whether a keyword matched, the classifier, and the tool call with the tools offered, its
/// attempts and the fallback; the command span names the tool called. Numbers and names only,
/// never the words.
#[tokio::test]
async fn the_stages_are_spans_in_the_trace() {
    let sink = Arc::new(Sink::default());
    let sinks: Vec<Arc<dyn TraceSink>> = vec![sink.clone()];
    let dispatch =
        tracing::Dispatch::new(tracing_subscriber::registry().with(TraceLayer::new(sinks)));
    let config = Config::default();
    let registry = ToolRegistry::built_in();
    let table = KeywordTable::new(&config.commands.keywords);
    let classifier = Fake::new(vec![]);
    let fields = Fake::new(vec![ModelAnswer::Invalid, update()]);
    let stages = Stages {
        registry: &registry,
        table: &table,
        classifier: &classifier,
        fields: &fields,
        fallback: None,
        joined: None,
        deadline: Duration::from_secs(4),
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
        let mut trace = DictationTrace::dictation();
        let understood = stages
            .understand("pasa lo del seguro del coche al lunes", &context)
            .instrument(trace.command())
            .await;
        assert!(matches!(understood, Understood::Call { .. }));
        trace.end(Outcome::Acted);
    }
    .with_subscriber(dispatch)
    .await;
    let traces = sink.0.lock().unwrap().clone();
    assert_eq!(traces.len(), 1);
    let trace = &traces[0];
    assert_eq!(
        trace.span("command").unwrap().name("tool"),
        Some("update_task")
    );
    assert_eq!(trace.span("router").unwrap().name("stage1"), Some("miss"));
    assert!(trace.span("classifier").is_some());
    let fields = trace.span("fields").unwrap();
    assert_eq!(fields.u64("tools_offered"), Some(4));
    assert_eq!(fields.u64("attempts"), Some(2));
    assert_eq!(fields.bool("fallback"), Some(false));
    assert!(
        !format!("{trace:?}").contains("seguro"),
        "no words in the trace"
    );

    // Retry from the page runs the stages with no dictation around them: their spans have no
    // root, so they start no trace of their own (review of PR 365). In the same test, so no
    // other test in this binary races the callsites.
    let fields = Fake::new(vec![update()]);
    let stages = Stages {
        fields: &fields,
        ..stages
    };
    let before = sink.0.lock().unwrap().len();
    let again: Vec<Arc<dyn TraceSink>> = vec![sink.clone()];
    let dispatch =
        tracing::Dispatch::new(tracing_subscriber::registry().with(TraceLayer::new(again)));
    async {
        let understood = stages
            .understand("pasa lo del seguro del coche al lunes", &context)
            .await;
        assert!(matches!(understood, Understood::Call { .. }));
    }
    .with_subscriber(dispatch)
    .await;
    assert_eq!(sink.0.lock().unwrap().len(), before, "no orphan trace");

    // Spec 1037, AC-9 (R-8, R-29): a joined call is one `fields` span offered every row's tools,
    // with no classifier span; a rescued one is the failed joined `fields` span, the classifier
    // and a second `fields` span. Same test, for the reason above.
    let fields = Fake::new(vec![update()]);
    let trace = traced(
        Stages {
            fields: &fields,
            joined: Some(Joined { rescue: None }),
            ..stages
        },
        &context,
    )
    .await;
    assert_eq!(names(&trace), ["command", "router", "fields"]);
    assert_eq!(trace.span("fields").unwrap().u64("tools_offered"), Some(6));
    assert_eq!(
        trace.span("command").unwrap().name("tool"),
        Some("update_task")
    );

    let failing = Fake(Mutex::new(vec![Err(Error {
        kind: hyperme_core::traits::ErrorKind::Limited,
        message: "anthropic: HTTP 429".to_owned(),
    })]));
    let rescue = Fake::new(vec![update()]);
    let trace = traced(
        Stages {
            fields: &failing,
            joined: Some(Joined {
                rescue: Some(Rescue {
                    model: &rescue,
                    by: ReadBy::Cleanup,
                }),
            }),
            ..stages
        },
        &context,
    )
    .await;
    assert_eq!(
        names(&trace),
        ["command", "router", "fields", "classifier", "fields"]
    );
    let fields: Vec<_> = trace.spans.iter().filter(|s| s.name == "fields").collect();
    assert_eq!(fields[0].u64("tools_offered"), Some(6));
    assert_eq!(fields[1].u64("tools_offered"), Some(4));
    assert_eq!(
        trace.span("command").unwrap().name("tool"),
        Some("update_task")
    );
}
