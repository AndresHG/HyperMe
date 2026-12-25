//! Spec 922 slice 1a (`specs/922-hyper-agent/spec.md`): the loop Chat and the agent share. Each
//! parameter does what it says, and Chat keeps its values. A scripted model, paused time, no
//! network and no key.

use std::sync::Mutex;
use std::time::Duration;

use hyperme_core::agent::{NotOffered, Outcome, Params, run};
use hyperme_core::chat::{
    AnswerEvent, AnswerModel, AnswerOutcome, Answers, DAY_CONTEXT, Message, Question, ToolRunner,
};
use hyperme_core::commands::day::DayRows;
use hyperme_core::commands::stages::Context;
use hyperme_core::commands::tools::Tool;
use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::traits::Error;
use serde_json::{Value, json};
use time::macros::datetime;
use tokio::sync::mpsc::UnboundedSender;
use tokio::time::Instant;

const LOOK: &str = "look_up";

/// One round of the script: each event with the wait before it.
type Round = Vec<(Duration, AnswerEvent)>;

/// A model that plays its rounds in order and records what each request held.
struct Scripted {
    rounds: Mutex<Vec<Round>>,
    seen: Mutex<Vec<(Vec<Message>, usize)>>,
}

impl Scripted {
    fn new(mut rounds: Vec<Round>) -> Self {
        rounds.reverse();
        Scripted {
            rounds: Mutex::new(rounds),
            seen: Mutex::default(),
        }
    }

    /// How many tools each request offered.
    fn offered(&self) -> Vec<usize> {
        self.seen.lock().unwrap().iter().map(|(_, n)| *n).collect()
    }

    /// The messages of request `n`, as text.
    fn sent(&self, n: usize) -> String {
        format!("{:?}", self.seen.lock().unwrap()[n].0)
    }
}

impl AnswerModel for Scripted {
    fn model(&self) -> &str {
        "scripted"
    }

    async fn stream(
        &self,
        messages: &[Message],
        tools: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        self.seen
            .lock()
            .unwrap()
            .push((messages.to_vec(), tools.len()));
        let round = self.rounds.lock().unwrap().pop().expect("a round left");
        for (wait, event) in round {
            tokio::time::sleep(wait).await;
            let _ = events.send(event);
        }
        Ok(())
    }
}

/// Counts what runs.
#[derive(Default)]
struct Runner {
    ran: Mutex<Vec<String>>,
}

impl ToolRunner for Runner {
    async fn run(&self, tool: &str, _: &Value) -> Result<String, String> {
        self.ran.lock().unwrap().push(tool.to_owned());
        Ok("found it".to_owned())
    }
}

fn say(text: &str) -> (Duration, AnswerEvent) {
    (Duration::ZERO, AnswerEvent::Text(text.to_owned()))
}

fn call(name: &str, arguments: Value) -> (Duration, AnswerEvent) {
    (
        Duration::ZERO,
        AnswerEvent::ToolCall {
            id: "c1".to_owned(),
            name: name.to_owned(),
            arguments,
        },
    )
}

fn look() -> Tool {
    Tool::read_tool(LOOK, "Looks.", json!({"type": "object"})).unwrap()
}

/// Values that are neither Chat's nor equal to each other, so a swap shows.
fn params() -> Params {
    Params {
        rounds: 4,
        deadline: Duration::from_secs(2),
        idle: Duration::from_secs(5),
        not_offered: NotOffered::End,
        early_text: true,
        about_mail: false,
    }
}

async fn go(model: &Scripted, params: Params) -> (Outcome, Vec<String>, Runner) {
    let (tool, runner) = (look(), Runner::default());
    let mut shown = Vec::new();
    let messages = vec![Message::User("x".to_owned())];
    let outcome = run(model, messages, &[&tool], params, &runner, |t| {
        shown.push(t.to_owned());
    })
    .await;
    (outcome, shown, runner)
}

/// AC-1 (R-8): `rounds` sets how many requests are made, and the last one offers no tool.
#[tokio::test(start_paused = true)]
async fn the_last_of_the_rounds_offers_no_tool() {
    let looks = || vec![call(LOOK, json!({}))];
    let model = Scripted::new(vec![looks(), looks(), looks(), vec![say("Done.")]]);
    let (outcome, _, runner) = go(&model, params()).await;
    assert_eq!(model.offered(), [1, 1, 1, 0]);
    assert_eq!(runner.ran.lock().unwrap().len(), 3);
    assert!(
        matches!(&outcome, Outcome::Answered { text, ran, .. } if text == "Done." && ran.len() == 3),
        "{outcome:?}"
    );
}

/// AC-1 (R-8): `deadline` runs from the start to the first word, tool rounds included; `idle`
/// takes over after it.
#[tokio::test(start_paused = true)]
async fn the_deadline_is_for_the_first_word_and_idle_for_the_rest() {
    let after = |secs, text: &str| {
        (
            Duration::from_secs(secs),
            AnswerEvent::Text(text.to_owned()),
        )
    };
    let start = Instant::now();
    let mut slow_call = call(LOOK, json!({}));
    slow_call.0 = Duration::from_secs(1);
    let model = Scripted::new(vec![vec![slow_call], vec![after(3, "late")]]);
    let (outcome, _, _) = go(&model, params()).await;
    assert!(matches!(outcome, Outcome::TooLong), "{outcome:?}");
    assert_eq!(start.elapsed().as_secs(), 2);

    // Past the deadline, but each piece within `idle` of the last; then one that is not.
    let start = Instant::now();
    let model = Scripted::new(vec![vec![
        say("One "),
        after(4, "two "),
        after(60, "three"),
    ]]);
    let (outcome, shown, _) = go(&model, params()).await;
    assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
    assert_eq!(shown, ["One ", "two "]);
    assert_eq!(start.elapsed().as_secs(), 9);
}

/// Never answers within any limit used here.
struct Stuck;

impl ToolRunner for Stuck {
    async fn run(&self, _: &str, _: &Value) -> Result<String, String> {
        tokio::time::sleep(Duration::from_secs(60)).await;
        Ok("too late".to_owned())
    }
}

/// AC-1 (R-8): a tool gets `idle` to answer; after it the model is told, and answers without it.
#[tokio::test(start_paused = true)]
async fn a_slow_tool_is_given_up_after_idle() {
    let model = Scripted::new(vec![
        vec![say("Looking. "), call(LOOK, json!({}))],
        vec![say("I could not look.")],
    ]);
    let tool = look();
    let messages = vec![Message::User("x".to_owned())];
    let start = Instant::now();
    let outcome = run(&model, messages, &[&tool], params(), &Stuck, |_| {}).await;
    assert_eq!(start.elapsed().as_secs(), 5);
    assert!(model.sent(1).contains("took too long"), "{}", model.sent(1));
    assert!(
        matches!(&outcome, Outcome::Answered { text, .. } if text == "Looking. I could not look."),
        "{outcome:?}"
    );
}

/// AC-1 (R-8): a call that was not offered never runs. It ends the request, or the model is told
/// and answers, as `not_offered` says.
#[tokio::test(start_paused = true)]
async fn a_call_not_offered_ends_the_request_or_goes_back() {
    let script = || {
        Scripted::new(vec![
            vec![call("delete_all", json!({}))],
            vec![say("I can't do that.")],
        ])
    };
    let model = script();
    let (outcome, _, runner) = go(&model, params()).await;
    assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
    assert_eq!(model.offered().len(), 1);
    assert!(runner.ran.lock().unwrap().is_empty());

    let model = script();
    let told = Params {
        not_offered: NotOffered::TellModel,
        ..params()
    };
    let (outcome, _, runner) = go(&model, told).await;
    assert!(
        matches!(&outcome, Outcome::Answered { text, ran, .. }
            if text == "I can't do that." && ran.is_empty()),
        "{outcome:?}"
    );
    assert!(runner.ran.lock().unwrap().is_empty());
    assert!(model.sent(1).contains("not available"), "{}", model.sent(1));
}

/// AC-1 (R-8): with `early_text` off, text shows only once its round ended with no call; what
/// was written before a call is not shown, but the model still sees it.
#[tokio::test(start_paused = true)]
async fn text_can_wait_until_its_round_is_final() {
    let model = Scripted::new(vec![
        vec![say("Added it. "), call(LOOK, json!({}))],
        vec![say("It is "), say("on Friday.")],
    ]);
    let held = Params {
        early_text: false,
        ..params()
    };
    let (outcome, shown, _) = go(&model, held).await;
    assert_eq!(shown, ["It is on Friday."]);
    assert!(
        matches!(&outcome, Outcome::Answered { text, .. } if text == "It is on Friday."),
        "{outcome:?}"
    );
    assert!(model.sent(1).contains("Added it."), "{}", model.sent(1));
}

/// AC-1 (R-8): Chat keeps its values on the shared loop: three rounds, the last with no tool, and
/// text shown as it arrives, once, also when it comes before a call.
#[tokio::test(start_paused = true)]
async fn chat_keeps_three_rounds_and_its_early_text() {
    let day = || call(DAY_CONTEXT, json!({"range": "today"}));
    let model = Scripted::new(vec![
        vec![say("Let me look. "), day()],
        vec![day()],
        // Longer than the deadline, shorter than `idle`: Chat passes each in its place.
        vec![
            (
                Duration::from_secs(3),
                AnswerEvent::Text("The dentist ".to_owned()),
            ),
            say("at 15:00."),
        ],
    ]);
    let config = Config::parse(DEFAULT_CONFIG, std::path::Path::new("config.toml")).unwrap();
    let rows = DayRows::new(&config.commands.day);
    let answers = Answers {
        model: &model,
        day_rows: &rows,
        search: Vec::new(),
        deadline: Duration::from_secs(2),
        idle: Duration::from_secs(5),
    };
    let context = Context {
        now: datetime!(2026-11-27 12:30),
        rules: hyperme_core::tasks::DayRules::default(),
        time_zone: "Europe/Madrid".to_owned(),
        app: None,
        dictionary: String::new(),
        selection: None,
    };
    let question = Question {
        text: "What do I have today?",
        earlier: &[],
        day_used: false,
        context: &context,
    };
    let mut shown = Vec::new();
    let outcome = answers
        .answer(&question, &Runner::default(), |t| shown.push(t.to_owned()))
        .await;
    assert_eq!(model.offered(), [1, 1, 0]);
    assert_eq!(shown, ["Let me look. ", "The dentist ", "at 15:00."]);
    assert!(
        matches!(&outcome, AnswerOutcome::Answered { text, day_called: true, .. }
            if text == "Let me look. The dentist at 15:00."),
        "{outcome:?}"
    );
}
