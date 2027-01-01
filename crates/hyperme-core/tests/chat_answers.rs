//! Spec 271 slice 3 (#312): the answers request. A fake answers model records what it was sent
//! and streams what the test scripts; no test calls a paid API or needs a key.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::chat::{
    AnswerEvent, AnswerModel, AnswerOutcome, Answers, DAY_CONTEXT, DayMeeting, Earlier, FollowUp,
    Message, Question, ToolRunner, day_context, follow_up,
};
use hyperme_core::commands::day::DayRows;
use hyperme_core::commands::keywords::KeywordTable;
use hyperme_core::commands::stages::Context;
use hyperme_core::commands::tools::{Tool, ToolRegistry};
use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::people::Mailbox;
use hyperme_core::tasks::{Due, Reminder, Source, Status, Task};
use hyperme_core::traits::{Error, ErrorKind};
use serde_json::{Value, json};
use time::macros::{date, datetime, time};
use tokio::sync::mpsc::UnboundedSender;

fn config() -> Config {
    Config::parse(DEFAULT_CONFIG, std::path::Path::new("config.toml")).unwrap()
}

/// One scripted reply: events to stream, after a delay, or a failure.
#[derive(Clone)]
enum Reply {
    Events(Duration, Vec<AnswerEvent>),
    Fail,
}

/// One request the fake saw: its messages and the names of the tools offered.
type Seen = (Vec<Message>, Vec<String>);

/// A fake answers model: each request takes the next reply and records the messages and the
/// names of the tools it was offered.
#[derive(Clone, Default)]
struct FakeModel {
    replies: Arc<Mutex<Vec<Reply>>>,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl FakeModel {
    fn new(replies: Vec<Reply>) -> Self {
        FakeModel {
            replies: Arc::new(Mutex::new(replies)),
            seen: Arc::default(),
        }
    }
    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

impl AnswerModel for FakeModel {
    fn model(&self) -> &str {
        "fake-model"
    }

    async fn stream(
        &self,
        messages: &[Message],
        tools: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        self.seen.lock().unwrap().push((
            messages.to_vec(),
            tools.iter().map(|t| t.name.clone()).collect(),
        ));
        let reply = self.replies.lock().unwrap().remove(0);
        match reply {
            Reply::Fail => Err(Error {
                kind: ErrorKind::Network,
                message: "fake: no connection".to_owned(),
            }),
            Reply::Events(delay, list) => {
                tokio::time::sleep(delay).await;
                for event in list {
                    let _ = events.send(event);
                }
                Ok(())
            }
        }
    }
}

fn tokens(parts: &[&str]) -> Reply {
    let mut events: Vec<AnswerEvent> = parts
        .iter()
        .map(|p| AnswerEvent::Text((*p).to_owned()))
        .collect();
    events.push(AnswerEvent::Usage {
        tokens_in: 50,
        tokens_out: parts.len() as u64,
    });
    Reply::Events(Duration::from_millis(100), events)
}

fn calls(name: &str, arguments: Value) -> Reply {
    Reply::Events(
        Duration::from_millis(100),
        vec![AnswerEvent::ToolCall {
            id: "call_1".to_owned(),
            name: name.to_owned(),
            arguments,
        }],
    )
}

/// The day and the search connector, as the app gives them; records what was asked.
#[derive(Default)]
struct Runner {
    asked: Mutex<Vec<(String, Value)>>,
}

impl ToolRunner for Runner {
    async fn run(&self, tool: &str, arguments: &Value) -> Result<String, String> {
        self.asked
            .lock()
            .unwrap()
            .push((tool.to_owned(), arguments.clone()));
        Ok(if tool == DAY_CONTEXT {
            json!({"days": [{"date": "2026-11-27", "meetings": [{"title": "Dentist", "start": "15:00", "end": "15:30"}], "tasks": []}]}).to_string()
        } else {
            "Lima is the capital of Peru.".to_owned()
        })
    }
}

fn context() -> Context {
    Context {
        now: datetime!(2026-11-27 12:30),
        rules: hyperme_core::tasks::DayRules::default(),
        time_zone: "Europe/Madrid".to_owned(),
        app: Some("SecretApp".to_owned()),
        dictionary: "\n\nNames: Calliope".to_owned(),
        selection: None,
    }
}

struct World {
    rows: DayRows,
    search: Vec<Tool>,
}

fn world(with_search: bool) -> World {
    let config = config();
    let search = if with_search {
        vec![Tool::read_tool(
            "web__search",
            "Search the web.",
            json!({"type": "object", "properties": {"query": {"type": "string"}}, "required": ["query"]}),
        )
        .unwrap()]
    } else {
        Vec::new()
    };
    World {
        rows: DayRows::new(&config.commands.day),
        search,
    }
}

fn answers<'a>(world: &'a World, model: &'a FakeModel) -> Answers<'a, FakeModel> {
    Answers {
        model,
        day_rows: &world.rows,
        search: world.search.iter().collect(),
        deadline: Duration::from_secs(6),
        idle: Duration::from_secs(6),
    }
}

async fn ask(
    world: &World,
    model: &FakeModel,
    text: &str,
    earlier: &[Earlier],
    day_used: bool,
) -> (AnswerOutcome, String, Runner) {
    let runner = Runner::default();
    let mut shown = String::new();
    let context = context();
    let question = Question {
        text,
        earlier,
        day_used,
        context: &context,
    };
    let outcome = answers(world, model)
        .answer(&question, &runner, |t| shown.push_str(t))
        .await;
    (outcome, shown, runner)
}

fn all_text(messages: &[Message]) -> String {
    format!("{messages:?}")
}

/// AC-1 half, R-14: the answer streams; the request holds the question, the earlier turns, the
/// date and time zone and the dictionary line, and nothing else of the Mac (not the app name).
#[tokio::test(start_paused = true)]
async fn the_answer_streams_and_the_request_holds_only_r14_fields() {
    let world = world(false);
    let model = FakeModel::new(vec![tokens(&["Li", "ma."])]);
    let earlier = [Earlier {
        question: "What is the capital of Chile?".to_owned(),
        answer: "Santiago.".to_owned(),
    }];
    let (outcome, shown, _) = ask(&world, &model, "And of Peru?", &earlier, false).await;
    assert_eq!(shown, "Lima.");
    let AnswerOutcome::Answered {
        text,
        day_offered,
        day_called,
        tokens_in,
        tokens_out,
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(text, "Lima.");
    assert_eq!((day_offered, day_called), (false, false));
    assert_eq!((tokens_in, tokens_out), (50, 2));
    let seen = model.seen();
    let sent = all_text(&seen[0].0);
    for wanted in [
        "And of Peru?",
        "What is the capital of Chile?",
        "Santiago.",
        "2026-11-27",
        "Europe/Madrid",
        "Calliope",
    ] {
        assert!(sent.contains(wanted), "{wanted} missing from {sent}");
    }
    assert!(!sent.contains("SecretApp"), "{sent}");
}

/// AC-7, R-15: with no day words, no `day_context` tool; "what do I have after lunch?" offers
/// it, the model calls it, and the answer comes from a second request that carries its result.
#[tokio::test(start_paused = true)]
async fn day_context_is_offered_only_on_day_words() {
    let world = world(false);
    let model = FakeModel::new(vec![tokens(&["Lima."])]);
    ask(&world, &model, "What is the capital of Peru?", &[], false).await;
    assert!(model.seen()[0].1.is_empty());

    for said in ["what do I have after lunch?", "¿tengo reuniones mañana?"] {
        let model = FakeModel::new(vec![
            calls(DAY_CONTEXT, json!({"range": "today"})),
            tokens(&["The dentist at 15:00."]),
        ]);
        let (outcome, shown, runner) = ask(&world, &model, said, &[], false).await;
        let seen = model.seen();
        assert_eq!(seen[0].1, [DAY_CONTEXT], "{said}");
        assert_eq!(runner.asked.lock().unwrap()[0].0, DAY_CONTEXT);
        assert!(all_text(&seen[1].0).contains("Dentist"));
        assert_eq!(shown, "The dentist at 15:00.");
        assert!(matches!(
            outcome,
            AnswerOutcome::Answered {
                day_offered: true,
                day_called: true,
                ..
            }
        ));
    }

    // A thread that already used the day keeps it on offer for a follow-up without day words.
    let model = FakeModel::new(vec![tokens(&["Yes."])]);
    ask(&world, &model, "and is that with Ana?", &[], true).await;
    assert_eq!(model.seen()[0].1, [DAY_CONTEXT]);
}

/// AC-7, R-15: `day_context` returns titles, times, states and the guests' names only: never a task's
/// notes or a guest's address, and a range of at most seven days.
#[test]
fn day_context_holds_titles_times_states_and_names_only() {
    let task = |id, title: &str, status, day| Task {
        id,
        title: title.to_owned(),
        notes: Some("private note: the code is 4512".to_owned()),
        status,
        day: Some(day),
        due: None,
        remind: None,
        source: Source::HyperMe,
        created_at: 0,
        arrived_day: day,
        rolled: 0,
        finished_at: None,
        blocked_by: Vec::new(),
        check_date: false,
    };
    let tasks = vec![
        task(1, "Send the report", Status::Open, date!(2026 - 11 - 27)),
        task(2, "Book flights", Status::Done, date!(2026 - 11 - 27)),
        task(3, "Next month", Status::Open, date!(2026 - 12 - 20)),
    ];
    let meetings = vec![(
        date!(2026 - 11 - 27),
        vec![DayMeeting {
            title: "Dentist".to_owned(),
            start: time!(15:00),
            end: time!(15:30),
            guests: vec![
                Mailbox {
                    address: Some("ana@example.com".to_owned()),
                    name: Some("Ana Ruiz".to_owned()),
                },
                Mailbox {
                    address: Some("noname@example.com".to_owned()),
                    name: None,
                },
            ],
        }],
    )];
    let value = day_context("today", date!(2026 - 11 - 27), 0, &tasks, &meetings);
    let shown = value.to_string();
    assert!(shown.contains("Send the report") && shown.contains("Book flights"));
    assert!(shown.contains("\"done\"") && shown.contains("15:00"));
    let invited = value["days"][0]["meetings"][0]["invited"].as_str().unwrap();
    assert!(invited.contains(">Ana Ruiz; 1 not named<"), "{invited}");
    for secret in ["4512", "@", "noname", "Next month"] {
        assert!(!shown.contains(secret), "{secret} in {shown}");
    }
    let week = day_context("this_week", date!(2026 - 11 - 27), 0, &tasks, &[]);
    let days = week["days"].as_array().unwrap();
    assert!(!days.is_empty() && days.len() <= 7);
    // Friday 27 to Sunday 29.
    assert_eq!(days.len(), 3);
    assert_eq!(
        day_context("tomorrow", date!(2026 - 11 - 27), 0, &tasks, &[])["days"][0]["date"],
        "2026-11-28"
    );
}

/// Specs/1291-alerts AC-15 (R-34): a to-do put off is not in Chat's today, whatever its day or due
/// time, until it is back.
#[test]
fn day_context_leaves_out_a_put_off_todo_until_it_is_back() {
    let today = date!(2026 - 11 - 27);
    let put_off = Task {
        id: 1,
        title: "Send the report".to_owned(),
        notes: None,
        status: Status::Open,
        day: Some(today),
        due: Some(Due {
            date: today,
            time: Some(time!(16:00)),
        }),
        remind: Some(Reminder {
            at: 1_000,
            local: None,
        }),
        source: Source::HyperMe,
        created_at: 0,
        arrived_day: today,
        rolled: 0,
        finished_at: None,
        blocked_by: Vec::new(),
        check_date: false,
    };
    let titles = |now_ms| {
        let value = day_context("today", today, now_ms, std::slice::from_ref(&put_off), &[]);
        value["days"][0]["tasks"].as_array().unwrap().len()
    };
    assert_eq!((titles(999), titles(1_000)), (0, 1));
}

/// AC-8, R-16: with no search connector, no search tool is offered; with a read connector's
/// search tool, it is, and its result reaches the second request.
#[tokio::test(start_paused = true)]
async fn search_is_offered_only_through_a_read_connector() {
    let world_without = world(false);
    let model = FakeModel::new(vec![tokens(&["I can't look that up."])]);
    ask(
        &world_without,
        &model,
        "Who won the match last night?",
        &[],
        false,
    )
    .await;
    assert!(model.seen()[0].1.is_empty());

    let world_with = world(true);
    let model = FakeModel::new(vec![
        calls("web__search", json!({"query": "capital of Peru"})),
        tokens(&["Lima."]),
    ]);
    let (_, shown, runner) = ask(
        &world_with,
        &model,
        "Who won the match last night?",
        &[],
        false,
    )
    .await;
    assert_eq!(model.seen()[0].1, ["web__search"]);
    assert_eq!(runner.asked.lock().unwrap()[0].0, "web__search");
    assert!(all_text(&model.seen()[1].0).contains("Lima is the capital"));
    assert_eq!(shown, "Lima.");
}

/// R-17: a call to a tool that was not offered is never run.
#[tokio::test(start_paused = true)]
async fn a_tool_not_offered_is_never_run() {
    let world = world(false);
    let model = FakeModel::new(vec![calls("add_tasks", json!({"tasks": [{"title": "x"}]}))]);
    let (outcome, _, runner) = ask(&world, &model, "What is 2 and 2?", &[], false).await;
    assert!(runner.asked.lock().unwrap().is_empty());
    assert!(matches!(outcome, AnswerOutcome::Failed(_)), "{outcome:?}");
}

/// AC-12, R-24: no first word within the deadline gives Took too long; a provider failure gives
/// Failed with its message.
#[tokio::test(start_paused = true)]
async fn the_deadline_and_failures() {
    let world = world(false);
    let slow = FakeModel::new(vec![Reply::Events(
        Duration::from_secs(7),
        vec![AnswerEvent::Text("late".to_owned())],
    )]);
    let (outcome, shown, _) = ask(&world, &slow, "Is it late?", &[], false).await;
    assert!(matches!(outcome, AnswerOutcome::TooLong), "{outcome:?}");
    assert!(shown.is_empty());

    let failing = FakeModel::new(vec![Reply::Fail]);
    let (outcome, _, _) = ask(&world, &failing, "Is it late?", &[], false).await;
    let AnswerOutcome::Failed(error) = outcome else {
        panic!("{outcome:?}");
    };
    assert!(error.message.contains("no connection"));
}

/// AC-9 (routing half), R-17: a follow-up that asks for an action goes back through the command
/// path; a question stays a question.
#[test]
fn a_follow_up_action_goes_to_the_command_path() {
    let config = config();
    let registry = ToolRegistry::built_in();
    let table = KeywordTable::new(&config.commands.keywords);
    assert_eq!(
        follow_up("move the dentist to Friday", &table, &registry),
        FollowUp::Command
    );
    assert_eq!(
        follow_up("recuérdame llamar a Ana", &table, &registry),
        FollowUp::Command
    );
    assert_eq!(
        follow_up("and what about tomorrow?", &table, &registry),
        FollowUp::Question
    );
    assert_eq!(
        follow_up("and Chile?", &table, &registry),
        FollowUp::Question
    );
}

/// R-24 (review of PR 328): after a tool round, a stream that never sends its next piece ends
/// the turn instead of hanging; so does one that stops mid-answer.
#[tokio::test(start_paused = true)]
async fn a_stall_after_a_tool_round_or_mid_answer_ends_the_turn() {
    let world = world(false);
    let stalled = FakeModel::new(vec![
        calls(DAY_CONTEXT, json!({"range": "today"})),
        Reply::Events(
            Duration::from_secs(3600),
            vec![AnswerEvent::Text("late".to_owned())],
        ),
    ]);
    let (outcome, _, _) = ask(&world, &stalled, "what's after lunch today?", &[], false).await;
    assert!(matches!(outcome, AnswerOutcome::TooLong), "{outcome:?}");

    /// A model that sends a first piece, then nothing for an hour.
    #[derive(Clone, Default)]
    struct Stops;
    impl AnswerModel for Stops {
        fn model(&self) -> &str {
            "stops"
        }
        async fn stream(
            &self,
            _: &[Message],
            _: &[&Tool],
            events: UnboundedSender<AnswerEvent>,
        ) -> Result<(), Error> {
            let _ = events.send(AnswerEvent::Text("The first".to_owned()));
            tokio::time::sleep(Duration::from_secs(3600)).await;
            Ok(())
        }
    }
    let stops = Stops;
    let answers = Answers {
        model: &stops,
        day_rows: &world.rows,
        search: Vec::new(),
        deadline: Duration::from_secs(6),
        idle: Duration::from_secs(6),
    };
    let context = context();
    let question = Question {
        text: "Tell me a story",
        earlier: &[],
        day_used: false,
        context: &context,
    };
    let outcome = answers.answer(&question, &Runner::default(), |_| {}).await;
    let AnswerOutcome::Failed(error) = outcome else {
        panic!("{outcome:?}")
    };
    assert!(error.message.contains("stopped"), "{}", error.message);
}

/// R-1 (review of PR 328): an answer with no text, only reasoning or nothing, is a failure, so
/// the card is never blank.
#[tokio::test(start_paused = true)]
async fn an_empty_answer_is_a_failure() {
    let world = world(false);
    let model = FakeModel::new(vec![tokens(&["  ", "\n"])]);
    let (outcome, _, _) = ask(&world, &model, "Anything?", &[], false).await;
    let AnswerOutcome::Failed(error) = outcome else {
        panic!("{outcome:?}")
    };
    assert!(error.message.contains("no answer"), "{}", error.message);
}

/// R-17 (review of PR 328): a tool call whose arguments do not fit the tool's schema is never
/// run; the model is told so and answers without it.
#[tokio::test(start_paused = true)]
async fn arguments_that_do_not_fit_are_never_run() {
    let world = world(false);
    let model = FakeModel::new(vec![
        calls(DAY_CONTEXT, json!({"range": "next year"})),
        tokens(&["I can only look at this week."]),
    ]);
    let (outcome, shown, runner) =
        ask(&world, &model, "what do I have tomorrow?", &[], false).await;
    assert!(runner.asked.lock().unwrap().is_empty());
    assert!(all_text(&model.seen()[1].0).contains("did not fit"));
    assert_eq!(shown, "I can only look at this week.");
    assert!(matches!(outcome, AnswerOutcome::Answered { .. }));
}

/// The system message the model was sent first, in a request the fake saw.
fn system_of(seen: &Seen) -> String {
    match &seen.0[0] {
        Message::System(text) => text.clone(),
        other => panic!("the first message is not the rules: {other:?}"),
    }
}

/// #971, AC-1: an English question is answered in English, named in the rules, even when the
/// thread's earlier turns are in Spanish; the line stays in the second round, after a tool
/// returned Spanish titles. AC-2 is the reverse: a Spanish question after English turns.
#[tokio::test(start_paused = true)]
async fn the_answer_is_asked_in_the_language_of_the_question() {
    let world = world(false);
    let spanish = [Earlier {
        question: "¿Qué es un año bisiesto?".to_owned(),
        answer: "Es un año con un día más, el 29 de febrero.".to_owned(),
    }];
    let model = FakeModel::new(vec![
        calls(DAY_CONTEXT, json!({"range": "today"})),
        tokens(&["The dentist at 15:00."]),
    ]);
    ask(&world, &model, "And what do I have today?", &spanish, false).await;
    for (round, seen) in model.seen().iter().enumerate() {
        let rules = system_of(seen);
        assert!(
            rules.contains("answer in English"),
            "round {round}: {rules}"
        );
        assert!(
            !rules.contains("answer in Spanish"),
            "round {round}: {rules}"
        );
    }

    let english = [Earlier {
        question: "What is a leap year?".to_owned(),
        answer: "A year with one more day, the 29th of February.".to_owned(),
    }];
    let model = FakeModel::new(vec![tokens(&["Cada cuatro años."])]);
    ask(&world, &model, "¿Y cada cuánto hay uno?", &english, false).await;
    let rules = system_of(&model.seen()[0]);
    assert!(rules.contains("answer in Spanish"), "{rules}");
    assert!(!rules.contains("answer in English"), "{rules}");
}

/// #971, AC-3: a question whose language cannot be told (a name, a number) keeps the rule of
/// the question's language and says the earlier turns do not set it; a question that names
/// another language ("in Spanish") may still get it.
#[tokio::test(start_paused = true)]
async fn an_unclear_question_keeps_the_rule_and_an_asked_language_wins() {
    let world = world(false);
    let model = FakeModel::new(vec![tokens(&["Lima."])]);
    ask(&world, &model, "Lima?", &[], false).await;
    let rules = system_of(&model.seen()[0]);
    assert!(!rules.contains("answer in English"), "{rules}");
    assert!(!rules.contains("answer in Spanish"), "{rules}");
    assert!(
        rules.contains("not the language of earlier turns"),
        "{rules}"
    );

    let model = FakeModel::new(vec![tokens(&["Año bisiesto."])]);
    ask(
        &world,
        &model,
        "How do you say leap year in Spanish?",
        &[],
        false,
    )
    .await;
    let rules = system_of(&model.seen()[0]);
    assert!(rules.contains("answer in English"), "{rules}");
    assert!(
        rules.contains("unless the question asks for another language"),
        "{rules}"
    );
}
