use serde_json::json;

use super::super::asks::{Asked, CARD_LIMIT};
use super::*;

/// An agent of one-word lines: `ask <id>`, `back <id>`, `go`, `done`, `bad`.
struct Script {
    guards: Guards,
    refused: Vec<String>,
    woken: u32,
}

const ALL: Guards = Guards {
    every_call: true,
    web_seen: true,
    blocks_on_failure: true,
    questions: true,
};

impl AgentAdapter for Script {
    fn guards(&self) -> Guards {
        self.guards
    }

    fn needs(&self) -> Guards {
        ALL
    }

    fn open(&self) -> (Command, Vec<String>) {
        let command = Command {
            program: PathBuf::from("/bin/agent"),
            args: Vec::new(),
            env: BTreeMap::new(),
            folder: PathBuf::from("/work"),
        };
        (command, vec!["hello".to_owned()])
    }

    fn on_line(&mut self, line: &str, _: Resolve<'_>) -> Vec<Effect> {
        match line.split_once(' ') {
            Some(("ask", id)) => vec![Effect::Ask(ask(id))],
            Some(("back", id)) => vec![Effect::Withdrawn(id.to_owned())],
            _ => vec![match line {
                "go" => Effect::Started,
                "wake" => Effect::Wake(Duration::from_secs(60)),
                "ready" => Effect::Ready,
                "done" => Effect::Done(Private(json!(1))),
                _ => Effect::Failed(Failure::Garbled),
            }],
        }
    }

    fn answer(&mut self, id: &str, reply: &Reply) -> Vec<String> {
        if *reply == Reply::Refuse {
            self.refused.push(id.to_owned());
        }
        vec![format!("{id} {reply:?}")]
    }

    fn woken(&mut self) -> Vec<Effect> {
        self.woken += 1;
        vec![Effect::Send(Private(format!("woken {}", self.woken)))]
    }
}

fn ask(id: &str) -> AskRequest {
    AskRequest {
        id: id.to_owned(),
        what: Asked::Questions(Private(Vec::new())),
    }
}

fn at(minutes: u64) -> Duration {
    Duration::from_secs(minutes * 60)
}

/// A run of ten minutes that has started.
fn started() -> Run<Script> {
    let script = Script {
        guards: ALL,
        refused: Vec::new(),
        woken: 0,
    };
    let (mut run, _, lines) = Run::start(script, at(10)).ok().unwrap();
    assert_eq!(lines, ["hello"]);
    assert_eq!(run.state(), State::Starting);
    assert_eq!(line(&mut run, 0, "go"), []);
    assert_eq!(run.state(), State::Running);
    run
}

fn line(run: &mut Run<Script>, minutes: u64, line: &str) -> Vec<Action> {
    run.on_line(at(minutes), line, &|_| None)
}

fn wrote(line: &str) -> Action {
    Action::Write(Private(line.to_owned()))
}

/// AC-66: a run whose adapter lacks a guard is refused, with no command to start.
#[test]
fn a_missing_guard_refuses_the_run() {
    for guards in [
        Guards {
            every_call: false,
            ..ALL
        },
        Guards {
            web_seen: false,
            ..ALL
        },
        Guards {
            blocks_on_failure: false,
            ..ALL
        },
        Guards {
            questions: false,
            ..ALL
        },
    ] {
        let script = Script {
            guards,
            refused: Vec::new(),
            woken: 0,
        };
        assert!(Run::start(script, at(10)).is_err(), "{guards:?}");
    }
}

/// AC-35: one ask at a time, in order, and only the one on the card can be answered.
#[test]
fn asks_show_one_after_another() {
    let mut run = started();
    assert_eq!(line(&mut run, 0, "ask a"), [Action::Show(ask("a"))]);
    assert_eq!(run.state(), State::Waiting);
    assert_eq!(line(&mut run, 0, "ask b"), []);
    assert_eq!(run.answer(at(0), "b", &Reply::Allow), []);
    assert_eq!(
        run.answer(at(0), "a", &Reply::Allow),
        [wrote("a Allow"), Action::Hide, Action::Show(ask("b"))]
    );
    assert_eq!(run.answer(at(0), "a", &Reply::Allow), []);
    assert_eq!(
        run.answer(at(0), "b", &Reply::Refuse),
        [wrote("b Refuse"), Action::Hide]
    );
    assert_eq!(run.state(), State::Running);
}

/// AC-70: a withdrawn ask leaves the card or the queue, and nothing is written for it.
#[test]
fn a_withdrawn_ask_makes_room() {
    let mut run = started();
    for id in ["a", "b", "c"] {
        line(&mut run, 0, &format!("ask {id}"));
    }
    assert_eq!(line(&mut run, 0, "back b"), []);
    assert_eq!(
        line(&mut run, 0, "back a"),
        [Action::Hide, Action::Show(ask("c"))]
    );
    assert_eq!(run.answer(at(0), "a", &Reply::Allow), []);
}

/// AC-37: the time limit does not run while a card is open.
#[test]
fn an_open_card_stops_the_clock() {
    let mut run = started();
    line(&mut run, 4, "ask a");
    run.answer(at(9), "a", &Reply::Allow);
    // Four minutes before the card and five after it.
    assert_eq!(run.tick(at(14)), []);
    assert_eq!(run.next_tick(), Some(at(15)));
    assert_eq!(
        run.tick(at(15)),
        [Action::Kill, Action::Failed(Failure::Time)]
    );
    assert_eq!(run.state(), State::Failed);
    assert_eq!(run.next_tick(), None);
}

/// AC-38: a run that keeps cards open ends at twice its limit.
#[test]
fn cards_do_not_hold_a_run_open_for_ever() {
    let mut run = started();
    for (minute, id) in [(1, "a"), (9, "b"), (17, "c")] {
        line(&mut run, minute, &format!("ask {id}"));
        if id != "c" {
            run.answer(at(minute + 8), id, &Reply::Refuse);
        }
    }
    assert_eq!(run.next_tick(), Some(at(20)));
    assert_eq!(run.tick(at(19)), []);
    assert_eq!(
        run.tick(at(20)),
        [
            wrote("c Refuse"),
            Action::Hide,
            Action::Kill,
            Action::Failed(Failure::Time)
        ]
    );
}

/// AC-39: a card left ten minutes is refused, and the next one gets its own ten.
#[test]
fn a_card_left_alone_is_refused() {
    let mut run = started();
    run.limit = at(60);
    line(&mut run, 1, "ask a");
    line(&mut run, 2, "ask b");
    assert_eq!(run.next_tick(), Some(at(1) + CARD_LIMIT));
    assert_eq!(run.tick(at(10)), []);
    assert_eq!(
        run.tick(at(11)),
        [wrote("a Refuse"), Action::Hide, Action::Show(ask("b"))]
    );
    assert_eq!(run.next_tick(), Some(at(21)));
}

/// R-22: however a run ends, each open ask is refused once, and nothing follows.
#[test]
fn every_ask_is_answered_when_the_run_ends() {
    type End = fn(&mut Run<Script>) -> Vec<Action>;
    let ends: [(End, State, Action, Action); 4] = [
        (Run::stop, State::Stopped, Action::Kill, Action::Stopped),
        (
            Run::exited,
            State::Failed,
            Action::Kill,
            Action::Failed(Failure::Agent),
        ),
        (
            |run| line(run, 1, "bad"),
            State::Failed,
            Action::Kill,
            Action::Failed(Failure::Garbled),
        ),
        (
            |run| line(run, 1, "done"),
            State::Done,
            Action::Close,
            Action::Done(Private(json!(1))),
        ),
    ];
    for (end, state, process, last) in ends {
        let mut run = started();
        line(&mut run, 0, "ask a");
        line(&mut run, 0, "ask b");
        assert_eq!(
            end(&mut run),
            [
                wrote("a Refuse"),
                wrote("b Refuse"),
                Action::Hide,
                process,
                last
            ]
        );
        assert_eq!(run.state(), state);
        assert_eq!(run.agent.refused, ["a", "b"]);
        assert_eq!(line(&mut run, 1, "ask c"), []);
        assert_eq!(run.answer(at(1), "a", &Reply::Allow), []);
        assert_eq!(run.stop(), []);
        assert_eq!(run.exited(), []);
        assert_eq!(run.tick(at(99)), []);
    }
}

/// R-69: the agent is woken once, at the time it asked for, and not after the end. What it says is
/// done with its files passes on.
#[test]
fn an_agent_is_woken_when_it_asked() {
    let mut run = started();
    assert_eq!(line(&mut run, 1, "ready"), [Action::Ready]);
    assert_eq!(line(&mut run, 1, "wake"), []);
    assert_eq!(run.next_tick(), Some(at(2)));
    assert_eq!(run.tick(at(1)), []);
    assert_eq!(run.tick(at(2)), [wrote("woken 1")]);
    assert_eq!(run.next_tick(), Some(at(10)));
    assert_eq!(run.tick(at(3)), []);
    line(&mut run, 3, "wake");
    run.stop();
    assert_eq!((run.next_tick(), run.tick(at(4))), (None, Vec::new()));
}

/// R-69: a line that comes when the agent is due to be woken is read first, and may end the run.
#[test]
fn a_line_is_read_before_the_agent_is_woken() {
    let mut run = started();
    line(&mut run, 1, "wake");
    assert_eq!(line(&mut run, 3, "ready"), [Action::Ready]);
    assert_eq!(run.tick(at(3)), [wrote("woken 1")]);
    line(&mut run, 3, "wake");
    let ended = line(&mut run, 5, "bad");
    assert!(!ended.contains(&wrote("woken 2")), "{ended:?}");
    assert_eq!(run.tick(at(5)), []);
}
