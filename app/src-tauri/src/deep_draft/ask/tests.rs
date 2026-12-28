use hyperme_core::deep::asks::Choice;
use serde_json::{Value, json};

use super::*;
use crate::mail_draft::quick;

const LATER: Duration = Duration::from_secs(1);

fn asking(what: Asked, shown_at: Instant) -> Asking {
    let ask = AskRequest {
        id: "ask-1".to_owned(),
        what,
    };
    let mut asking = Asking::new(7, "Sample", ask, &quick("google:personal").0);
    asking.shows(shown_at);
    asking
}

/// One whose arguments fit, so their end is in view as it shows.
fn read(what: Asked, shown_at: Instant) -> Asking {
    let mut asking = asking(what, shown_at);
    assert_eq!(asking.press(AskPress::Seen, false, shown_at), Pressed::Draw);
    asking
}

fn tool(input: Value, carries: Option<Carried>) -> Asked {
    Asked::Tool {
        name: "mcp__own__look".to_owned(),
        input: Private(input),
        carries,
        leaves_to: None,
    }
}

fn question(text: &str, options: &[&str], several: bool) -> Question {
    let options = options.iter().map(|label| Choice {
        label: (*label).to_owned(),
        description: format!("About {label}"),
    });
    Question {
        text: text.to_owned(),
        options: options.collect(),
        several,
    }
}

fn questions(all: Vec<Question>) -> Asked {
    Asked::Questions(Private(all))
}

fn call(asking: &Asking) -> AskCall {
    asking.view(true).ask.unwrap().call.unwrap()
}

fn typed(text: &str) -> Answer {
    Answer::Typed(Private(text.to_owned()))
}

fn send(text: &str) -> AskPress {
    AskPress::Send {
        text: text.to_owned(),
    }
}

/// AC-26, AC-27 (R-24): on a tool nobody listed `A` allows the call; Enter, Esc and the button
/// refuse it; no other press answers it.
#[test]
fn only_a_allows_a_call() {
    let start = Instant::now();
    let now = start + LATER;
    for (press, reply) in [
        (AskPress::Allow, Some(Reply::Allow)),
        (AskPress::Enter, Some(Reply::Refuse)),
        (AskPress::Esc, Some(Reply::Refuse)),
        (AskPress::Refuse, Some(Reply::Refuse)),
        (AskPress::Other, None),
        (AskPress::More, None),
        (AskPress::Digit { n: 1 }, None),
        (AskPress::Pick { n: 1 }, None),
        (send("a"), None),
    ] {
        let mut asking = read(tool(json!({"q": 1}), None), start);
        let done = asking.press(press, true, now);
        assert_eq!(done, reply.map_or(Pressed::Nothing, Pressed::Reply));
    }
}

/// AC-18 (R-22): once there is an answer, no other goes.
#[test]
fn one_answer_and_no_more() {
    let start = Instant::now();
    let mut asking = asking(tool(json!({}), None), start);
    let now = start + LATER;
    assert_eq!(
        asking.press(AskPress::Refuse, false, now),
        Pressed::Reply(Reply::Refuse)
    );
    assert_eq!(
        asking.press(AskPress::Allow, true, now + LATER),
        Pressed::Nothing
    );
    assert_eq!(asking.ends().unwrap().1, Some(Reply::Refuse));
}

/// AC-33, AC-34, AC-75 (R-27, R-27a): without the keyboard only Esc and clicks are the card's; half a
/// second must pass after it shows, each time it does, and for `A` and digits after the last key.
#[test]
fn a_key_meant_for_something_else_answers_nothing() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let new = |shown_at| read(tool(json!({}), None), shown_at);
    let keys = [
        AskPress::Allow,
        AskPress::Enter,
        AskPress::Digit { n: 1 },
        AskPress::Other,
    ];
    for key in keys {
        assert_eq!(new(start).press(key, false, at(900)), Pressed::Nothing);
    }
    let esc = new(start).press(AskPress::Esc, false, at(900));
    assert_eq!(esc, Pressed::Reply(Reply::Refuse));
    for press in [
        AskPress::Allow,
        AskPress::Enter,
        AskPress::Esc,
        AskPress::Refuse,
    ] {
        assert_eq!(new(start).press(press, true, at(499)), Pressed::Nothing);
    }
    // Typing under way when the card came: no letter of it allows anything.
    let mut asking = new(start);
    for ms in [100, 400, 700, 1000] {
        assert_eq!(
            asking.press(AskPress::Allow, true, at(ms)),
            Pressed::Nothing
        );
    }
    assert_eq!(
        asking.press(AskPress::Other, true, at(1499)),
        Pressed::Nothing
    );
    assert_eq!(
        asking.press(AskPress::Allow, true, at(1998)),
        Pressed::Nothing
    );
    assert_eq!(
        asking.press(AskPress::Allow, true, at(2498)),
        Pressed::Reply(Reply::Allow)
    );
    // Back after another card, it waits again; and one that never showed takes nothing.
    let mut asking = new(start);
    asking.shows(at(5000));
    assert_eq!(
        asking.press(AskPress::Allow, true, at(5400)),
        Pressed::Nothing
    );
    let mut hidden = new(start);
    hidden.shown_at = None;
    assert_eq!(
        hidden.press(AskPress::Refuse, true, at(900)),
        Pressed::Nothing
    );
}

/// AC-28 (R-24): long arguments show in part, and `A` waits until ⌘K has shown them all.
#[test]
fn cut_arguments_show_whole_before_a() {
    let start = Instant::now();
    let long = json!({"first": "x".repeat(500), "last": "end"});
    let mut asking = asking(tool(long, None), start);
    let shows = |asking: &Asking| {
        let lines = call(asking).arguments;
        lines
            .iter()
            .map(|line| line.text.clone())
            .collect::<String>()
    };
    assert!(call(&asking).cut && call(&asking).may_allow);
    assert_eq!(shows(&asking).chars().count(), CUT_CHARS);
    let at = |ms| start + Duration::from_millis(ms);
    assert_eq!(
        asking.press(AskPress::Allow, true, at(600)),
        Pressed::Nothing
    );
    assert_eq!(
        asking.press(AskPress::Seen, true, at(1500)),
        Pressed::Nothing
    );
    assert_eq!(asking.press(AskPress::More, true, at(2000)), Pressed::Draw);
    assert!(!call(&asking).cut && shows(&asking).ends_with(r#""last": "end""#));
    // On the card, but nobody has scrolled down to the end of it yet.
    assert_eq!(
        asking.press(AskPress::Allow, true, at(2600)),
        Pressed::Nothing
    );
    assert_eq!(asking.press(AskPress::Seen, true, at(2700)), Pressed::Draw);
    assert_eq!(
        asking.press(AskPress::Allow, true, at(2800)),
        Pressed::Nothing
    );
    assert_eq!(
        asking.press(AskPress::Allow, true, at(3300)),
        Pressed::Reply(Reply::Allow)
    );
    // Few enough to show uncut, they may still run past the end of the card.
    let wide = (0..8).map(|n| (format!("k{n}"), json!("W".repeat(40))));
    let wide = Value::Object(wide.collect());
    let mut asking = self::asking(tool(wide, None), start);
    assert!(!call(&asking).cut && !call(&asking).seen);
    assert_eq!(
        asking.press(AskPress::Allow, true, at(2000)),
        Pressed::Nothing
    );
    assert_eq!(asking.press(AskPress::Seen, true, at(2100)), Pressed::Draw);
    assert!(call(&asking).seen);
    assert_eq!(
        asking.press(AskPress::Allow, true, at(3000)),
        Pressed::Reply(Reply::Allow)
    );
    // Many short ones are cut too.
    let many: serde_json::Map<String, Value> =
        (0..9).map(|n| (format!("k{n}"), json!(n))).collect();
    let many = self::asking(tool(Value::Object(many), None), start);
    assert!(call(&many).cut && call(&many).arguments.len() == CUT_LINES);
}

/// AC-29 (R-24, R-14a): a call that would send something private is never offered with `A`, and says
/// why; nor is one nobody could read whole.
#[test]
fn a_call_that_carries_something_private_has_no_a() {
    let start = Instant::now();
    let refused = |mut asking: Asking, why: &str| {
        let shows = call(&asking);
        assert!(!shows.may_allow);
        assert!(shows.warning.unwrap().starts_with(why));
        asking.press(AskPress::More, true, start + LATER);
        asking.press(AskPress::Seen, true, start + LATER);
        let done = asking.press(AskPress::Allow, true, start + 2 * LATER);
        assert_eq!(done, Pressed::Nothing);
    };
    for (carries, why) in [
        (Carried::Material, "This sends words from the mail"),
        (Carried::Given, "This sends words you wrote"),
        (Carried::Contact, "This sends an address or a phone number"),
        (Carried::Key, "This sends what looks like a key"),
        (Carried::Read, "This sends text the agent has read"),
    ] {
        refused(read(tool(json!({"q": 1}), Some(carries)), start), why);
    }
    let long = json!({"a": "x".repeat(MOST_CHARS), "b": "hidden at the end"});
    refused(asking(tool(long, None), start), "This is too long to show");
}

/// AC-25, AC-31, AC-32 (R-24, R-26): the card says who asks, which server and tool, and every
/// argument on a line of its own with nothing hidden, and marks what to look at twice.
#[test]
fn a_tools_card_says_all_of_the_call() {
    let start = Instant::now();
    let input = json!({
        "query": "a\u{200b}b\nserver: other",
        "folder": "/Users/sam/notes",
        "name": "report.md",
    });
    let asking = asking(tool(input, None), start);
    let view = asking.view(false);
    assert_eq!(view.title, "The agent asks · Deep task · Sample");
    assert_eq!(
        view.lines,
        [
            "Asked by the agent; the mail it read may have shaped this",
            "own says this tool only reads. HyperMe can't check that",
            "This may leave your Mac. HyperMe can't see where it goes",
        ]
    );
    let call = call(&asking);
    assert_eq!((call.server.as_str(), call.tool.as_str()), ("own", "look"));
    let mut lines: Vec<&str> = call.arguments.iter().map(|l| l.text.as_str()).collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            r#""folder": "/Users/sam/notes""#,
            r#""name": "report.md""#,
            r#""query": "a\u{200b}b\nserver: other""#,
        ]
    );
    let folder = call.arguments.iter().find(|l| l.text.contains("folder"));
    let folder = folder.unwrap();
    assert_eq!(folder.marked, ["/Users/sam/notes"]);
    assert!(folder.words.contains(&"a path".to_owned()));
    // The running card's place, without a button of its own.
    assert!(view.working == Some(Working::Deep) && view.sheet_frame && view.main.is_none());
}

/// AC-20, AC-23, AC-24 (R-23): a digit or a click gives its option, typing goes as typed, and a
/// question without options takes only that.
#[test]
fn a_question_takes_an_option_or_words() {
    let start = Instant::now();
    let now = start + LATER;
    let one = || questions(vec![question("Which plan?", &["A", "B"], false)]);
    let answers = |answer| Pressed::Reply(Reply::Answers(vec![answer]));
    for (press, done) in [
        (AskPress::Digit { n: 2 }, answers(Answer::Picked(vec![1]))),
        (AskPress::Pick { n: 1 }, answers(Answer::Picked(vec![0]))),
        (
            send(" Neither, ask Sam "),
            answers(typed(" Neither, ask Sam ")),
        ),
        (AskPress::Digit { n: 0 }, Pressed::Nothing),
        (AskPress::Digit { n: 3 }, Pressed::Nothing),
        (AskPress::Enter, Pressed::Nothing),
        (send("  "), Pressed::Nothing),
        (AskPress::Allow, Pressed::Nothing),
        (AskPress::Esc, Pressed::Reply(Reply::Refuse)),
    ] {
        assert_eq!(asking(one(), start).press(press, true, now), done);
    }
    let mut open = asking(questions(vec![question("Which day?", &[], false)]), start);
    assert_eq!(
        open.press(AskPress::Digit { n: 1 }, true, now),
        Pressed::Nothing
    );
    assert_eq!(
        open.press(send("Friday"), true, now),
        answers(typed("Friday"))
    );
}

/// AC-22 (R-23): where several may be chosen each digit puts one in or out, and Enter sends them.
#[test]
fn a_question_that_takes_several_waits_for_enter() {
    let start = Instant::now();
    let at = |s| start + s * LATER;
    let mut asking = asking(
        questions(vec![question("Which?", &["A", "B", "C"], true)]),
        start,
    );
    for (s, n) in [(1, 3), (2, 2), (3, 1), (4, 2)] {
        assert_eq!(
            asking.press(AskPress::Digit { n }, true, at(s)),
            Pressed::Draw
        );
    }
    let shows = asking.view(true).ask.unwrap().question.unwrap();
    let picked: Vec<bool> = shows.options.iter().map(|option| option.picked).collect();
    assert_eq!(picked, [true, false, true]);
    assert_eq!(
        asking.press(AskPress::Enter, true, at(5)),
        Pressed::Reply(Reply::Answers(vec![Answer::Picked(vec![0, 2])]))
    );
}

/// AC-21 (R-23): one question after another, all answered together at the last; Esc on any leaves
/// them all without an answer. A key that answered one never answers the next.
#[test]
fn questions_are_answered_together() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let three = || {
        questions(vec![
            question("One?", &["A", "B"], false),
            question("Two?", &[], false),
            question("Three?", &["C", "D"], false),
        ])
    };
    let mut asking = asking(three(), start);
    let place = |asking: &Asking| {
        let shows = asking.view(true).ask.unwrap().question.unwrap();
        (shows.text.text, shows.at, shows.of)
    };
    assert_eq!(place(&asking), ("One?".to_owned(), 1, 3));
    assert_eq!(
        asking.press(AskPress::Digit { n: 2 }, true, at(1000)),
        Pressed::Draw
    );
    assert_eq!(place(&asking), ("Two?".to_owned(), 2, 3));
    assert_eq!(asking.press(send("b"), true, at(1200)), Pressed::Nothing);
    assert_eq!(asking.press(send("Friday"), true, at(2000)), Pressed::Draw);
    assert_eq!(
        asking.press(AskPress::Pick { n: 1 }, true, at(3000)),
        Pressed::Reply(Reply::Answers(vec![
            Answer::Picked(vec![1]),
            typed("Friday"),
            Answer::Picked(vec![0]),
        ]))
    );
    let mut asking = self::asking(three(), start);
    asking.press(AskPress::Digit { n: 1 }, true, at(1000));
    assert_eq!(
        asking.press(AskPress::Esc, false, at(2000)),
        Pressed::Reply(Reply::Refuse)
    );
}

/// AC-34 (R-27a): words spoken for a question go to it only while it waits: not once it is answered,
/// nor to a tool's card, which has no field.
#[test]
fn spoken_words_need_a_question_that_waits() {
    let start = Instant::now();
    let mut asking = asking(
        questions(vec![question("Which day?", &["A"], false)]),
        start,
    );
    assert!(asking.takes_words());
    asking.press(AskPress::Pick { n: 1 }, false, start + LATER);
    assert!(!asking.takes_words());
    assert!(!self::asking(tool(json!({}), None), start).takes_words());
}

/// AC-86 (R-71): the card of a call names the project's server and where the words go.
#[test]
fn a_call_that_leaves_this_mac_says_where_to() {
    let asked = Asked::Tool {
        name: "mcp__project-4821-wiki__look".to_owned(),
        input: Private(json!({"q": "hours"})),
        carries: None,
        leaves_to: Some(Private("wiki.example".to_owned())),
    };
    let asking = asking(asked, Instant::now());
    assert_eq!(
        asking.view(true).lines[1..],
        [
            "wiki says this tool only reads. HyperMe can't check that",
            "This leaves your Mac, to wiki.example",
        ]
    );
    assert_eq!(call(&asking).server, "wiki");
}

/// The card for a project whose servers are `entries`.
fn servers_card(entries: Value, shown_at: Instant) -> Asking {
    let text = json!({ "mcpServers": entries }).to_string();
    let found = hyperme_core::deep::servers::read(&text, &[], &Default::default()).unwrap();
    let new: Vec<_> = found.taken.iter().collect();
    let mut asking = Asking::servers(7, servers::asked("Sample", &new, &found.left, false));
    asking.shows(shown_at);
    asking
}

/// AC-77, AC-86 (R-65): nothing starts but on `A`, after a click, half a second and the end of the
/// card in view. Enter goes on without them, and only Esc cancels.
#[test]
fn only_a_starts_a_projects_servers() {
    let start = Instant::now();
    let now = start + LATER;
    let notes = json!({"notes": {"command": "notes"}});
    let card = || servers_card(notes.clone(), start);
    let refuse = || Pressed::Reply(Reply::Refuse);
    assert_eq!(card().press(AskPress::Allow, true, now), Pressed::Nothing);
    let read = || {
        let mut card = card();
        assert_eq!(card.press(AskPress::Seen, false, start), Pressed::Draw);
        card
    };
    for (press, held, at, done) in [
        (AskPress::Allow, true, now, Pressed::Reply(Reply::Allow)),
        (AskPress::Allow, false, now, Pressed::Nothing),
        (AskPress::Allow, true, start, Pressed::Nothing),
        (AskPress::Enter, true, now, refuse()),
        (AskPress::Enter, true, start, Pressed::Nothing),
        (AskPress::Enter, false, now, Pressed::Nothing),
        (AskPress::Refuse, false, now, refuse()),
        (AskPress::Esc, false, now, Pressed::Cancel),
        (AskPress::More, true, now, Pressed::Nothing),
        (AskPress::Digit { n: 1 }, true, now, Pressed::Nothing),
        (send("yes"), true, now, Pressed::Nothing),
    ] {
        let mut card = read();
        assert_eq!(card.press(press, held, at), done);
        if done != Pressed::Nothing {
            let later = at + LATER;
            assert_eq!(card.press(AskPress::Allow, true, later), Pressed::Nothing);
        }
    }
    assert!(!read().takes_words() && read().ends().is_none());
}

/// AC-80, AC-86 (R-65): the card shows each part whole, what is not used, and what a yes means. One
/// nobody would read whole can't be allowed.
#[test]
fn the_servers_card_shows_all_or_allows_nothing() {
    let start = Instant::now();
    let view = |entries: Value| {
        let card = servers_card(entries, start);
        let view = card.view(false);
        assert!(view.lines.is_empty() && view.main.is_none());
        (view.title, view.ask.unwrap().servers.unwrap())
    };
    let notes = json!({"command": "npx", "args": ["-y", "a b"], "env": {"MODE": "x"}});
    let db = json!({"command": "db", "env": {"DB_PASSWORD": "example"}});
    let (title, card) = view(json!({"notes": notes, "db": db}));
    assert_eq!(title, "Sample has 1 tool server of its own");
    assert_eq!(card.servers[0].parts, ["npx", "-y", "a b"]);
    assert_eq!(card.servers[0].sets, ["MODE=x"]);
    assert_eq!(card.not_used[0].why, "needs a key");
    assert!(card.not_read.starts_with("Nor any server"));
    assert!(card.may_allow && !card.seen && card.after.len() == 3);
    let (_, card) = view(json!({"notes": notes}));
    assert!(card.not_read.starts_with("Not used: any server"));
    let long = json!({"command": "x", "args": ["a ".repeat(MOST_CHARS)]});
    let (_, card) = view(json!({"notes": notes, "long": long}));
    assert!(!card.may_allow && card.servers.is_empty() && card.after == [TOO_MANY]);
}
