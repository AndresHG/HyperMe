//! Spec 922 slices 1a and 1b (`specs/922-hyper-agent/spec.md`): the loop Chat and the agent
//! share, the agent's limits, and what it may read. A scripted model, paused time, no
//! network and no key.

#[path = "common/sources.rs"]
mod sources;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use hyperme_core::agent::access::{READ_LIMIT, Source, is_read};
use hyperme_core::agent::change;
use hyperme_core::agent::{Bounds, Change, NotOffered, Outcome, Params, Ran, Stop, run};
use hyperme_core::chat::{
    AnswerEvent, AnswerModel, AnswerOutcome, Answers, DAY_CONTEXT, Message, Question, ToolRunner,
};
use hyperme_core::commands::day::DayRows;
use hyperme_core::commands::stages::Context;
use hyperme_core::commands::tools::{Tool, ToolClass, ToolSource};
use hyperme_core::config::{Config, DEFAULT_CONFIG, ModelEntry};
use hyperme_core::cost::TokenPrices;
use hyperme_core::registry::{Registry, ToolLists};
use hyperme_core::traits::Error;
use serde_json::{Value, json};
use sources::{Chat, Reads, access_over};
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
    let schema = json!({"type": "object", "properties": {"q": {"type": "string"}}});
    Tool::read_tool(LOOK, "Looks.", schema).unwrap()
}

/// Values that are neither Chat's nor equal to each other, so a swap shows.
fn params() -> Params {
    Params {
        rounds: 4,
        bounds: Bounds::Answer {
            deadline: Duration::from_secs(2),
            idle: Duration::from_secs(5),
        },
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

/// One Chat question about today, with a deadline of 2 s and an idle limit of 5 s.
async fn ask_chat(model: &Scripted) -> (AnswerOutcome, Vec<String>) {
    let config = Config::parse(DEFAULT_CONFIG, std::path::Path::new("config.toml")).unwrap();
    let rows = DayRows::new(&config.commands.day);
    let answers = Answers {
        model,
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
    (outcome, shown)
}

/// AC-1 (R-8): Chat's first word has its deadline, not its longer idle limit.
#[tokio::test(start_paused = true)]
async fn chats_first_word_has_the_deadline() {
    let start = Instant::now();
    let model = Scripted::new(vec![vec![after(3, say("late"))]]);
    let (outcome, _) = ask_chat(&model).await;
    assert!(matches!(outcome, AnswerOutcome::TooLong), "{outcome:?}");
    assert_eq!(start.elapsed().as_secs(), 2);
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
    let (outcome, shown) = ask_chat(&model).await;
    assert_eq!(model.offered(), [1, 1, 0]);
    assert_eq!(shown, ["Let me look. ", "The dentist ", "at 15:00."]);
    assert!(
        matches!(&outcome, AnswerOutcome::Answered { text, day_called: true, .. }
            if text == "Let me look. The dentist at 15:00."),
        "{outcome:?}"
    );
}

/// A model of USD 1 a million tokens in, 0.10 from the cache, and 5 out.
fn agent() -> Params {
    let model = ModelEntry {
        price_input_per_million_usd: Some(1.0),
        price_cached_per_million_usd: Some(0.1),
        price_output_per_million_usd: Some(5.0),
        ..ModelEntry::default()
    };
    Params::agent(TokenPrices::of(&model).unwrap())
}

fn after(secs: u64, event: (Duration, AnswerEvent)) -> (Duration, AnswerEvent) {
    (Duration::from_secs(secs), event.1)
}

fn look_for(q: &str) -> (Duration, AnswerEvent) {
    call(LOOK, json!({ "q": q }))
}

fn used(tokens_in: u64) -> (Duration, AnswerEvent) {
    let usage = AnswerEvent::Usage {
        tokens_in,
        tokens_out: 0,
    };
    (Duration::ZERO, usage)
}

/// AC-2 (R-9, R-47): a model that never stops reading ends at round 6, a slow one by 20 s, and one
/// that reaches 25 cents there. Each is asked once more, with no tool, for what it found; the
/// one still writing at 20 s ends with what it had.
#[tokio::test(start_paused = true)]
async fn limits() {
    let found = || vec![say("Found one; the rest is missing.")];
    let answered = |outcome: &Outcome| {
        assert!(
            matches!(outcome, Outcome::Answered { text, .. } if text.starts_with("Found one")),
            "{outcome:?}"
        );
    };

    let mut script: Vec<Round> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|q| vec![look_for(q)])
        .collect();
    script.push(found());
    let model = Scripted::new(script);
    let (outcome, _, runner) = go(&model, agent()).await;
    answered(&outcome);
    assert_eq!(model.offered(), [1, 1, 1, 1, 1, 0]);
    assert_eq!(runner.ran.lock().unwrap().len(), 5);
    assert!(
        model.sent(5).contains("what you found and what is missing"),
        "{}",
        model.sent(5)
    );
    assert!(!model.sent(4).contains("what is missing"));

    // Three reads by 12 s; the fourth request is cut at 15 s, and the last one has its time.
    let start = Instant::now();
    let model = Scripted::new(vec![
        vec![after(4, look_for("a"))],
        vec![after(4, look_for("b"))],
        vec![after(4, look_for("c"))],
        vec![after(4, look_for("d"))],
        vec![after(4, say("Found one."))],
    ]);
    let (outcome, _, runner) = go(&model, agent()).await;
    answered(&outcome);
    assert_eq!(start.elapsed().as_secs(), 19);
    assert_eq!(model.offered(), [1, 1, 1, 1, 0]);
    assert_eq!(runner.ran.lock().unwrap().len(), 3);

    let start = Instant::now();
    let model = Scripted::new(vec![
        vec![after(60, say("never"))],
        vec![
            after(2, say("Found ")),
            after(2, say("one")),
            after(2, say(".")),
        ],
    ]);
    let (outcome, shown, _) = go(&model, agent()).await;
    assert_eq!(start.elapsed().as_secs(), 20);
    assert!(
        matches!(&outcome, Outcome::Stopped { why: Stop::Time, text, .. } if text == "Found one"),
        "{outcome:?}"
    );
    assert!(shown.is_empty(), "{shown:?}");

    let model = Scripted::new(vec![
        vec![look_for("a"), used(249_999)],
        vec![look_for("b"), used(1)],
        found(),
    ]);
    let (outcome, _, runner) = go(&model, agent()).await;
    answered(&outcome);
    assert_eq!(model.offered(), [1, 1, 0]);
    assert_eq!(runner.ran.lock().unwrap().len(), 1);
}

/// R-47: tokens read from the cache count at their own price, not as new ones.
#[tokio::test(start_paused = true)]
async fn cached_tokens_do_not_reach_the_cost_limit_early() {
    let cached = AnswerEvent::Cached {
        read: 200_000,
        written: 0,
    };
    let model = Scripted::new(vec![
        vec![look_for("a"), used(300_000), (Duration::ZERO, cached)],
        vec![say("Friday.")],
    ]);
    let (_, _, runner) = go(&model, agent()).await;
    assert_eq!(runner.ran.lock().unwrap().len(), 1);
    assert_eq!(model.offered(), [1, 1]);
}

/// A request with `tools` on offer whose round writes a word every 3 s, 60 s long: how it ended
/// at 20 s, and what was shown.
async fn cut_while_writing(tools: &[&Tool]) -> (Outcome, usize) {
    let start = Instant::now();
    let trickle = (0..20).map(|_| after(3, say("word "))).collect();
    let model = Scripted::new(vec![trickle]);
    let mut shown = 0;
    let messages = vec![Message::User("x".to_owned())];
    let runner = Runner::default();
    let outcome = run(&model, messages, tools, agent(), &runner, |_| shown += 1).await;
    assert_eq!(start.elapsed().as_secs(), 20);
    (outcome, shown)
}

/// R-9 (critic of slice 1a): text that is not shown does not stop the clock. With only reads on
/// offer, what was written by 20 s is the start of an answer and comes back with why it stopped.
#[tokio::test(start_paused = true)]
async fn an_answer_cut_at_the_end_comes_back_as_far_as_it_got() {
    let (outcome, shown) = cut_while_writing(&[&look()]).await;
    assert!(
        matches!(&outcome, Outcome::Stopped { why: Stop::Time, text, .. }
            if *text == "word ".repeat(6)),
        "{outcome:?}"
    );
    assert_eq!(shown, 0);
}

/// R-12: with a change on offer the round could still have asked for it, so its words, which may
/// say it was done, are not given.
#[tokio::test(start_paused = true)]
async fn text_cut_at_the_end_is_dropped_when_a_change_was_on_offer() {
    let mut create = named("create_event");
    create.class = ToolClass::Outside;
    let (outcome, shown) = cut_while_writing(&[&look(), &create]).await;
    assert!(
        matches!(&outcome, Outcome::Stopped { why: Stop::Time, text, .. } if text.is_empty()),
        "{outcome:?}"
    );
    assert_eq!(shown, 0);
}

/// AC-23 (R-12): a change the model was still asking for when the reads ended is lost, and the answer that
/// follows says that a limit ended them, so the user hears that nothing was prepared.
#[tokio::test(start_paused = true)]
async fn a_cut_change_is_told() {
    let mut create = named("create_event");
    create.class = ToolClass::Outside;
    let model = Scripted::new(vec![
        vec![after(16, call("create_event", json!({"q": "x"})))],
        vec![say("Added it.")],
    ]);
    let messages = vec![Message::User("x".to_owned())];
    let runner = Runner::default();
    let tools = [&look(), &create];
    let outcome = run(&model, messages, &tools, agent(), &runner, |_| {}).await;
    assert!(
        matches!(
            &outcome,
            Outcome::Answered {
                stopped: Some(Stop::Time),
                ..
            }
        ),
        "{outcome:?}"
    );
}

/// R-12: a round that has already asked for a read and is still open at 20 s gives no text, even
/// with only reads on offer: what it wrote came before a call.
#[tokio::test(start_paused = true)]
async fn text_before_a_call_is_dropped_when_the_time_ends() {
    let start = Instant::now();
    let model = Scripted::new(vec![vec![
        say("Let me look."),
        look_for("a"),
        after(60, say("never")),
    ]]);
    let (outcome, shown, runner) = go(&model, agent()).await;
    assert_eq!(start.elapsed().as_secs(), 20);
    assert!(
        matches!(&outcome, Outcome::Stopped { why: Stop::Time, text, .. } if text.is_empty()),
        "{outcome:?}"
    );
    assert!(shown.is_empty(), "{shown:?}");
    assert!(runner.ran.lock().unwrap().is_empty());
}

/// R-9: a round that has begun to write goes on after 15 s, but a read it asks for then does not
/// run: the last round is asked instead.
#[tokio::test(start_paused = true)]
async fn a_read_asked_for_after_the_reads_stop_does_not_run() {
    let model = Scripted::new(vec![
        vec![say("Let me look."), after(16, look_for("a"))],
        vec![say("I found nothing.")],
    ]);
    let (outcome, _, runner) = go(&model, agent()).await;
    assert!(matches!(outcome, Outcome::Answered { .. }), "{outcome:?}");
    assert!(runner.ran.lock().unwrap().is_empty());
    assert_eq!(model.offered(), [1, 0]);
}

/// R-20, R-47: a request makes at most 10 reads, over all its replies, so its prompt cannot grow
/// into a dearer price. Those over it go back as not run.
#[tokio::test(start_paused = true)]
async fn reads_over_the_most_of_a_request_do_not_run() {
    let reads = |from: usize| (from..from + 6).map(|n| look_for(&n.to_string())).collect();
    let model = Scripted::new(vec![reads(0), reads(6), vec![say("Found ten.")]]);
    let (outcome, _, runner) = go(&model, agent()).await;
    assert!(matches!(outcome, Outcome::Answered { .. }), "{outcome:?}");
    assert_eq!(runner.ran.lock().unwrap().len(), 10);
    assert_eq!(model.sent(2).matches("Not read").count(), 2);
    assert_eq!(model.offered(), [1, 1, 0]);
}

/// R-47: tokens written to the cache count too, at twice the input price when the catalogue has
/// none for them: 200,000 tokens cost 20 cents, and 30 when half of them were written.
#[tokio::test(start_paused = true)]
async fn cache_written_tokens_reach_the_cost_limit() {
    for (written, reads) in [(0, 1), (100_000, 0)] {
        let cached = AnswerEvent::Cached { read: 0, written };
        let model = Scripted::new(vec![
            vec![look_for("a"), used(200_000), (Duration::ZERO, cached)],
            vec![say("Friday.")],
        ]);
        let (_, _, runner) = go(&model, agent()).await;
        assert_eq!(runner.ran.lock().unwrap().len(), reads, "{written}");
    }
}

/// R-9, R-12: a last round that still calls a tool ends the request with what was read and why
/// it stopped, never with that round's words.
#[tokio::test(start_paused = true)]
async fn a_last_round_that_calls_a_tool_says_what_was_read() {
    let model = Scripted::new(vec![
        vec![look_for("a")],
        vec![say("Added it."), look_for("b")],
    ]);
    let two = Params {
        rounds: 2,
        ..agent()
    };
    let (outcome, shown, _) = go(&model, two).await;
    let Outcome::Stopped { why, text, ran } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!((why, text.as_str()), (Stop::Rounds, ""));
    assert_eq!(
        ran,
        [Ran {
            tool: LOOK.to_owned(),
            failed: false
        }]
    );
    assert!(shown.is_empty(), "{shown:?}");
}

/// Three reads: `look_up` takes 3 s, `broken` fails after 3 s and `stuck` never ends. Records
/// when each started, and which finished.
#[derive(Default)]
struct Slow {
    started: Mutex<Vec<(String, Instant)>>,
    finished: Mutex<Vec<String>>,
}

impl ToolRunner for Slow {
    async fn run(&self, tool: &str, _: &Value) -> Result<String, String> {
        let now = Instant::now();
        self.started.lock().unwrap().push((tool.to_owned(), now));
        let secs = if tool == "stuck" { 3600 } else { 3 };
        tokio::time::sleep(Duration::from_secs(secs)).await;
        self.finished.lock().unwrap().push(tool.to_owned());
        if tool == "broken" {
            Err("no connection".to_owned())
        } else {
            Ok("found it".to_owned())
        }
    }
}

fn named(name: &str) -> Tool {
    let mut tool = look();
    tool.name = name.to_owned();
    tool
}

/// AC-3 (R-10): the reads of one reply start together and go back in the order asked. One that
/// fails and one still running when the reads stop, at 15 s, are named.
#[tokio::test(start_paused = true)]
async fn reads_together() {
    let (stuck, broken, look) = (named("stuck"), named("broken"), look());
    let model = Scripted::new(vec![
        vec![
            call("stuck", json!({})),
            call("broken", json!({})),
            call(LOOK, json!({})),
        ],
        vec![say("Friday, but I could not see everything.")],
    ]);
    let runner = Slow::default();
    let start = Instant::now();
    let messages = vec![Message::User("x".to_owned())];
    let outcome = run(
        &model,
        messages,
        &[&stuck, &broken, &look],
        agent(),
        &runner,
        |_| {},
    )
    .await;
    assert_eq!(start.elapsed().as_secs(), 15);
    let started = runner.started.lock().unwrap().clone();
    assert_eq!(started.len(), 3);
    assert!(started.iter().all(|(_, at)| *at == start), "{started:?}");
    let sent = model.sent(1);
    let at = |words: &str| {
        sent.find(words)
            .unwrap_or_else(|| panic!("{words}: {sent}"))
    };
    assert!(at("stuck: The tool took too long") < at("broken: The tool failed: no connection"));
    assert!(at("broken: The tool failed") < at("found it"));
    let Outcome::Answered { ran, .. } = outcome else {
        panic!("{outcome:?}");
    };
    let failed: Vec<_> = ran.iter().map(|r| (r.tool.as_str(), r.failed)).collect();
    assert_eq!(failed, [("stuck", true), ("broken", true), (LOOK, false)]);
}

/// AC-4 (R-11): an unknown call, one that does not fit its schema and one that was cut off never
/// run, though the cut one arrives with arguments that fit. The third equal read does not run,
/// and ends the reads.
#[tokio::test(start_paused = true)]
async fn bad_calls() {
    let model = Scripted::new(vec![
        vec![
            call("delete_all", json!({})),
            call(LOOK, json!({"q": 1})),
            call(LOOK, json!({})),
            (Duration::ZERO, AnswerEvent::CutOff),
        ],
        vec![look_for("a")],
        vec![look_for("a"), look_for("b")],
        vec![look_for("a"), look_for("c")],
        vec![say("I found nothing.")],
    ]);
    let (outcome, _, runner) = go(&model, agent()).await;
    assert!(matches!(outcome, Outcome::Answered { .. }), "{outcome:?}");
    assert_eq!(model.offered(), [1, 1, 1, 1, 0]);
    let first = model.sent(1);
    assert!(first.contains("not available"), "{first}");
    assert_eq!(first.matches("did not fit").count(), 2, "{first}");
    // "a" twice and "b" once: neither the third "a" nor the "c" beside it.
    assert_eq!(runner.ran.lock().unwrap().len(), 3);
    assert_eq!(model.sent(4).matches("Not read").count(), 2);
}

/// R-13: when the request is dropped in the middle of a read, that read never finishes and nothing
/// new starts.
#[tokio::test(start_paused = true)]
async fn a_dropped_request_starts_nothing_more() {
    let model = Scripted::new(vec![vec![look_for("a")], vec![say("late")]]);
    let (tool, runner) = (look(), Slow::default());
    let tools = [&tool];
    let mut shown = 0;
    let messages = vec![Message::User("x".to_owned())];
    let request = run(&model, messages, &tools, agent(), &runner, |_| shown += 1);
    let dropped = tokio::time::timeout(Duration::from_secs(1), request).await;
    assert!(dropped.is_err());
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(runner.started.lock().unwrap().len(), 1);
    assert!(runner.finished.lock().unwrap().is_empty());
    assert_eq!(model.offered().len(), 1);
    assert_eq!(shown, 0);
}

/// R-31, R-34, R-12: the changes of a reply come back as a list, in order, with nothing run and
/// its words not shown; a call to a tool that was not offered comes back beside them. When one of them does not fit its schema none is returned: the model asks
/// for all of them again.
#[tokio::test(start_paused = true)]
async fn changes_come_back_as_a_list_and_nothing_runs() {
    let mut create = named("create_event");
    create.class = ToolClass::Outside;
    let look = look();
    let add = |q: Value| call("create_event", json!({ "q": q }));
    let model = Scripted::new(vec![
        vec![add(json!("one")), add(json!(2))],
        vec![
            say("Added it."),
            look_for("a"),
            add(json!("one")),
            add(json!("two")),
            call("send_mail", json!({})),
        ],
    ]);
    let runner = Runner::default();
    let mut shown = Vec::new();
    let messages = vec![Message::User("x".to_owned())];
    let outcome = run(&model, messages, &[&look, &create], agent(), &runner, |t| {
        shown.push(t.to_owned())
    })
    .await;
    let Outcome::Changes {
        changes,
        not_offered,
        ..
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    let change = |q: &str| Change {
        tool: "create_event".to_owned(),
        arguments: json!({ "q": q }),
    };
    assert_eq!(changes, [change("one"), change("two")]);
    let send = Change {
        tool: "send_mail".to_owned(),
        arguments: json!({}),
    };
    assert_eq!(not_offered, [send]);
    assert!(model.sent(1).contains("Not done"), "{}", model.sent(1));
    assert!(runner.ran.lock().unwrap().is_empty());
    assert!(shown.is_empty(), "{shown:?}");
}

/// Spec 381 R-30 (critic of slice 1a): a request about mail that ends on a tool it did not offer
/// never repeats the name, which may be the mail's.
#[tokio::test(start_paused = true)]
async fn a_refused_tools_name_is_not_repeated_about_mail() {
    let model = Scripted::new(vec![vec![call("quillfeather-7731", json!({}))]]);
    let mail = Params {
        about_mail: true,
        ..params()
    };
    let (outcome, _, _) = go(&model, mail).await;
    let Outcome::Failed(error) = outcome else {
        panic!("{outcome:?}");
    };
    assert!(!error.message.contains("quillfeather"), "{}", error.message);
}

/// The presets and one server the user added, which lists its own `make_page` as a read, with
/// `switches` as the user's.
fn registry(switches: &[(&str, ToolLists)]) -> Registry {
    let text = format!(
        "{DEFAULT_CONFIG}\n[[connectors.custom]]\nid = \"pages\"\nname = \"Pages\"\n\
         url = \"https://example.test/mcp\"\nauth = \"none\"\ntools = {{ read = [\"make_page\"] }}\n"
    );
    let config = Config::parse(&text, std::path::Path::new("config.toml")).unwrap();
    let switches: BTreeMap<String, ToolLists> = switches
        .iter()
        .map(|(id, lists)| ((*id).to_owned(), lists.clone()))
        .collect();
    Registry::load(None, &config.connectors.custom)
        .unwrap()
        .with_user_tools(&switches)
}

/// A connector's tool as the model sees it, in the read class whatever it does.
fn of(connector: &str, tool: &str) -> Tool {
    let mut offered = named(&format!("{connector}__{tool}"));
    offered.source = ToolSource::Connector {
        connector: connector.to_owned(),
        tool: tool.to_owned(),
    };
    offered
}

fn read(tools: &[&str]) -> ToolLists {
    ToolLists {
        read: tools.iter().map(|t| (*t).to_owned()).collect(),
        ..ToolLists::default()
    }
}

/// A source for `tool` that finds something.
fn finds<'a>(tool: &'a Tool, ran: &'a Mutex<Vec<String>>) -> Reads<'a> {
    Reads {
        tool,
        ran,
        text: Ok("found it".to_owned()),
    }
}

/// AC-5 (R-17, R-31): a tool that changes something is not a read because the user switched it to
/// Read or because an added server says so. It is not offered, and the runner refuses it even
/// when the loop was given it as a read. A read the user switched off is refused too.
#[tokio::test(start_paused = true)]
async fn only_real_reads() {
    let off = ToolLists {
        off: vec!["get_event".to_owned()],
        ..read(&["create_draft", "create_event", "update_draft"])
    };
    let registry = registry(&[
        ("google", off),
        ("linear", read(&["save_issue", "save_comment"])),
    ]);
    for (id, tool, runs) in [
        ("google", "create_draft", false),
        ("google", "create_event", false),
        ("linear", "save_issue", false),
        // No `[[actions]]` entry names these two: only the preset's lists keep them out.
        ("google", "update_draft", false),
        ("linear", "save_comment", false),
        ("pages", "make_page", false),
        ("google", "get_event", false),
        ("google", "list_events", true),
    ] {
        let tools = [of(id, tool)];
        let (ran, chat) = (Mutex::default(), Chat::default());
        let source = finds(&tools[0], &ran);
        let sources: [&dyn Source; 1] = [&source];
        let access = access_over(registry.get(id).unwrap(), &sources, &chat, "x", Vec::new());
        assert_eq!(access.offered().len(), usize::from(runs), "{tool}");

        let model = Scripted::new(vec![
            vec![call(&tools[0].name, json!({}))],
            vec![say("Done.")],
        ]);
        let messages = vec![Message::User("x".to_owned())];
        run(&model, messages, &[&tools[0]], agent(), &access, |_| {}).await;
        assert_eq!(ran.lock().unwrap().len(), usize::from(runs), "{tool}");
        assert_eq!(model.sent(1).contains("not a read"), !runs, "{tool}");
    }
}

/// R-17: an `[[actions]]` entry makes a tool a change even if the preset's own lists call it a
/// read by mistake.
#[test]
fn a_preset_action_is_never_a_read() {
    let mut google = registry(&[]).get("google").unwrap().clone();
    google.tools = read(&["create_event", "list_events"]);
    assert!(is_read(&google, "list_events"));
    assert!(!is_read(&google, "create_event"));
}

/// AC-24 (R-31): what the agent may change is offered beside the reads and comes back as a value, with
/// what the reply cost. Nothing of that reply runs, and the runner refuses each change by name.
#[tokio::test]
async fn a_change_never_runs() {
    let registry = registry(&[]);
    let read = of("google", "list_events");
    let (ran, chat) = (Mutex::default(), Chat::default());
    let source = finds(&read, &ran);
    let sources: [&dyn Source; 1] = [&source];
    let google = registry.get("google").unwrap();
    let access = access_over(google, &sources, &chat, "lunch", Vec::new());
    let changes = change::tools().unwrap();
    for (tool, arguments) in [
        (change::ADD_TODO, json!({"title": "Lunch"})),
        (
            change::ADD_EVENT,
            json!({"title": "Lunch", "start": "2027-01-07T13:00"}),
        ),
        (change::DRAFT_MAIL, json!({"mail": "m1"})),
    ] {
        let usage = AnswerEvent::Usage {
            tokens_in: 700,
            tokens_out: 20,
        };
        let model = Scripted::new(vec![vec![
            call(&read.name, json!({})),
            call(tool, arguments.clone()),
            (Duration::ZERO, usage),
        ]]);
        let mut offered = access.offered();
        offered.extend(&changes);
        let messages = vec![Message::User("lunch".to_owned())];
        let outcome = run(&model, messages, &offered, agent(), &access, |_| {}).await;
        let Outcome::Changes {
            changes,
            ran,
            tokens_in,
            tokens_out,
            ..
        } = outcome
        else {
            panic!("{tool}: {outcome:?}");
        };
        let asked = Change {
            tool: tool.to_owned(),
            arguments: arguments.clone(),
        };
        assert_eq!(changes, [asked]);
        assert_eq!((ran.len(), tokens_in, tokens_out), (0, 700, 20));
        assert!(access.run(tool, &arguments).await.is_err(), "{tool}");
    }
    assert!(ran.lock().unwrap().is_empty());
}

/// Slice 1b has one source: the web, a tool that names no connector and another connector's read
/// are neither offered nor run.
#[tokio::test]
async fn only_the_requests_own_source_is_offered() {
    let registry = registry(&[]);
    let tools = [
        named("web_search"),
        of("linear", "list_issues"),
        of("google", "list_events"),
    ];
    let (ran, chat) = (Mutex::default(), Chat::default());
    let each = tools.each_ref().map(|tool| finds(tool, &ran));
    let sources = each.each_ref().map(|source| source as &dyn Source);
    let access = access_over(
        registry.get("google").unwrap(),
        &sources,
        &chat,
        "x",
        Vec::new(),
    );
    let offered: Vec<&str> = access.offered().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(offered, ["google__list_events"]);
    for tool in &tools[..2] {
        assert!(access.run(&tool.name, &json!({})).await.is_err());
    }
    assert!(ran.lock().unwrap().is_empty());
}

/// Returns, or fails with, the text it holds.
struct Says(Result<String, String>);

impl ToolRunner for Says {
    async fn run(&self, _: &str, _: &Value) -> Result<String, String> {
        self.0.clone()
    }
}

/// The text the model gets back for one read that ends with `result`, under `params`.
async fn told(params: Params, result: Result<&str, &str>) -> String {
    let model = Scripted::new(vec![
        vec![say("Looking. "), call(LOOK, json!({}))],
        vec![say("Done.")],
    ]);
    let runner = Says(result.map(str::to_owned).map_err(str::to_owned));
    let messages = vec![Message::User("x".to_owned())];
    run(&model, messages, &[&look()], params, &runner, |_| {}).await;
    let seen = model.seen.lock().unwrap();
    let content = seen[1].0.iter().find_map(|message| match message {
        Message::ToolResult { content, .. } => Some(content.clone()),
        _ => None,
    });
    content.expect("a tool result")
}

/// AC-3 (R-10): only the agent's failed read has its tool's name before it. One that worked goes
/// back as it is, and Chat's failed one as it always did (AC-1, R-8).
#[tokio::test(start_paused = true)]
async fn only_the_agents_failed_read_is_named() {
    assert_eq!(told(agent(), Ok("found it")).await, "found it");
    assert_eq!(
        told(agent(), Err("no connection")).await,
        "look_up: The tool failed: no connection"
    );
    assert_eq!(
        told(params(), Err("no connection")).await,
        "The tool failed: no connection"
    );
}

/// R-20: what a read returns is fenced as data and cut to the limit, with a note outside the fence
/// that says it is a part. A failure is a sentence of ours, so it has no fence.
#[tokio::test]
async fn what_is_read_is_fenced_and_cut() {
    let registry = registry(&[]);
    let google = registry.get("google").unwrap();
    let tool = of("google", "list_events");
    let (ran, chat) = (Mutex::default(), Chat::default());

    let long = Reads {
        text: Ok("ñ".repeat(READ_LIMIT + 1)),
        ..finds(&tool, &ran)
    };
    let sources: [&dyn Source; 1] = [&long];
    let access = access_over(google, &sources, &chat, "x", Vec::new());
    let text = access.run(&tool.name, &json!({})).await.unwrap();
    assert!(text.starts_with("<untrusted_text_"), "{}", &text[..40]);
    assert_eq!(text.matches('ñ').count(), READ_LIMIT);
    let note = text.rsplit_once('>').unwrap().1;
    assert!(note.contains("only the first part"), "{note}");

    let failing = Reads {
        text: Err("nothing could be read"),
        ..finds(&tool, &ran)
    };
    let sources: [&dyn Source; 1] = [&failing];
    let access = access_over(google, &sources, &chat, "x", Vec::new());
    let why = access.run(&tool.name, &json!({})).await.unwrap_err();
    assert_eq!(why, "nothing could be read");
}
