use hyperme_core::deep::Private;
use hyperme_core::deep::asks::{Answer, Asked, Question, Reply};
use hyperme_core::deep::policy::Refusal;
use serde_json::json;

use super::*;
use crate::pill::CommandStep;

pub fn project() -> DeepProject {
    let text = hyperme_core::config::DEFAULT_CONFIG.replace(
        "[deep_runs]\nenabled = false",
        "[deep_runs]\nenabled = true\nprojects = [{ name = \"Sample\", folders = [\"/sample\"] }]",
    );
    let path = std::path::Path::new("config.toml");
    let config = hyperme_core::config::Config::parse(&text, path).unwrap();
    config.deep_runs.usable()[0].clone()
}

fn watched() -> Watch {
    let mut watch = Watch::new("Sample");
    watch.step(&RunStep::Tool("Read".to_owned()));
    watch.step(&RunStep::Search(Private(
        "invoice export formats".to_owned(),
    )));
    watch.step(&RunStep::Tool("mcp__mail__search_threads".to_owned()));
    watch.step(&RunStep::Fetch(Private(
        "https://docs.example.test/a".to_owned(),
    )));
    watch.step(&RunStep::Refused {
        tool: "mcp__mail__send_message".to_owned(),
        input: Private(json!({"to": "sam@example.test"})),
        why: Some(Refusal::Write),
    });
    watch.step(&RunStep::Refused {
        tool: "Bash".to_owned(),
        input: Private(json!({"command": "ls ~/work"})),
        why: None,
    });
    watch
}

/// AC-3 (R-4): the start card says where it runs, who pays, how long and what stays.
#[test]
fn the_start_card_says_what_a_run_is() {
    let view = start_view(&[project()], 0, &Ready::Yes(SignIn::Plan));
    assert_eq!(view.title, "Deep task · Sample");
    assert_eq!(
        view.lines,
        [
            "Runs in your Claude Code",
            "Counts against your Claude plan",
            "Up to 10 min, or 20 if it asks you something",
            "Keeps a thread you can open",
        ]
    );
    assert_eq!(view.main.as_deref(), Some("Start"));
    let project = DeepProject {
        keep_thread: false,
        ..project()
    };
    let view = start_view(&[project], 0, &Ready::Yes(SignIn::Key));
    assert_eq!(view.lines[1], "Stops at about $1.00 on your API key");
    assert_eq!(view.lines.len(), 3);
    let view = start_view(&[self::project()], 0, &Ready::Yes(SignIn::Unknown));
    let paid = "Counts against your Claude account; stops at about $1.00";
    assert_eq!(view.lines[1], paid);
}

/// AC-18b of spec 507-check-it (R-3a): a task that would use another account says which.
#[test]
fn another_account_is_said_by_name() {
    use SignIn::{Key, Nobody, Plan, Unknown};
    for (told, uses, words) in [
        (
            Key,
            Plan,
            "Claude Code would use your Claude plan, not your API key",
        ),
        (
            Plan,
            Key,
            "Claude Code would use your API key, not your Claude plan",
        ),
        (Unknown, Plan, "Claude Code would use your Claude plan"),
        (
            Key,
            Nobody,
            "Claude Code has no account it can use for a deep task",
        ),
        (
            Plan,
            Unknown,
            "HyperMe does not know which account Claude Code would use",
        ),
    ] {
        let line = format!("{words}. Nothing was sent to it.");
        assert_eq!(other_account(told, uses), line);
    }
}

/// AC-65 (R-4a): with several projects the card lists them with the first chosen, a digit chooses
/// another and starts nothing, and with one there is nothing to choose.
#[test]
fn the_start_card_lists_the_projects() {
    use crate::pill::{Card, CardAnswer};
    use hyperme_platform::card_keys::CardKey;
    let named = |name: &str| DeepProject {
        name: name.to_owned(),
        ..project()
    };
    let mut told = Told {
        projects: vec![named("One"), named("Two\u{202e}"), named("Three")],
        chosen: 0,
        asked: SignIn::Plan,
        sign_in: SignIn::Plan,
        servers: vec![],
    };
    let view = |told: &Told| start_view(&told.projects, told.chosen, &Ready::Yes(told.sign_in));
    let card = view(&told);
    assert_eq!(card.options, ["One", "Two", "Three"]);
    assert_eq!(
        (card.chosen, card.title.as_str()),
        (Some(1), "Deep task · One")
    );
    let card = Card::Command(card);
    // Once the user chose a project on it, ↵ is the card's at once; not when it has just come.
    let picked = told.clone().picked(2);
    assert!(crate::pill::same_choices(Some(&card), &picked));
    let other = Card::Command(stopped_view());
    assert!(
        ![None, Some(&other)]
            .map(|on| crate::pill::same_choices(on, &picked))
            .contains(&true)
    );
    assert!(!card.by_hand(None) && Card::Command(picked).by_hand(None));
    assert_eq!(card.answer(CardKey::Digit(2), 0), Some(CardAnswer::Pick(2)));
    assert_eq!(card.answer(CardKey::Digit(4), 0), None);
    assert_eq!(
        card.answer(CardKey::Return, 0),
        Some(CardAnswer::CommandMain)
    );
    told.pick(2);
    assert_eq!(told.project().name, "Two\u{202e}");
    let card = view(&told);
    assert_eq!(
        (card.chosen, card.title.as_str()),
        (Some(2), "Deep task · Two")
    );
    for none in [0, 4] {
        told.pick(none);
        assert_eq!(told.chosen, 1);
    }
    let one = start_view(&[project()], 0, &Ready::Yes(SignIn::Plan));
    assert!(one.options.is_empty() && one.chosen.is_none());
    assert_eq!(Card::Command(one).answer(CardKey::Digit(1), 0), None);
}

/// AC-8, AC-9: Enter has nothing to start without a Claude Code that passed the check.
#[test]
fn a_start_card_that_cannot_start_takes_no_enter() {
    use hyperme_platform::card_keys::CardKey;
    for (ready, words) in [
        (Ready::Missing, "Claude Code is not installed"),
        (
            Ready::Unchecked { updated: false },
            "Claude Code is not checked yet",
        ),
        (
            Ready::Unchecked { updated: true },
            "Claude Code was updated just now",
        ),
        (Ready::Checking, "Claude Code is being checked"),
        (
            Ready::Not(NotUsed::KeptShut),
            "macOS did not open Claude Code",
        ),
        (Ready::Yes(SignIn::Nobody), "Sign in to Claude Code first"),
    ] {
        let view = start_view(&[project()], 0, &ready);
        assert!(view.lines[0].starts_with(words), "{:?}", view.lines);
        assert!(view.main.is_none() && view.step == CommandStep::Notice);
        let card = crate::pill::Card::Command(view);
        assert_eq!(card.answer(CardKey::Return, 0), None);
    }
}

/// AC-9 of spec 507-check-it (R-17, R-18): the card says why it checks, can be stopped, and starts
/// nothing on Enter.
#[test]
fn the_check_before_a_task_says_why() {
    use hyperme_platform::card_keys::CardKey;
    let view = checking_view(false, true);
    assert_eq!(view.title, "Checking Claude Code first");
    assert_eq!(
        view.lines,
        [
            "HyperMe checks it once each time it opens.",
            "If macOS asks, press Open."
        ]
    );
    assert_eq!(view.working, Some(Working::Deep));
    let card = crate::pill::Card::Command(view);
    assert_eq!(card.answer(CardKey::Return, 0), None);
    assert_eq!(checking_view(true, false).lines, ["It was updated."]);
}

/// AC-44, AC-45 (R-19): time and the last tool by name alone; what went to the web and what was
/// refused in full, Claude Code's own refusals too, newest first.
#[test]
fn the_running_card_shows_what_left_and_what_was_refused() {
    let view = watched().view(Duration::from_secs(65));
    assert_eq!(view.working, Some(Working::Deep));
    assert_eq!(
        view.lines,
        [
            "1:05 · mail · search_threads",
            r#"Refused · Bash · Claude Code refused it · {"command":"ls ~/work"}"#,
            r#"Refused · mail · send_message · a deep task only reads · {"to":"sam@example.test"}"#,
            "Opened · https://docs.example.test/a",
            "Searched · invoice export formats",
        ]
    );
    // It stays until it is over or stopped, and takes no Enter.
    let card = crate::pill::Card::Command(view);
    assert!(!card.lingers());
}

/// AC-18, AC-27: the running card says how each ask ended, and the result keeps what was allowed,
/// which left for the tool, apart from what was not.
#[test]
fn an_ask_shows_how_it_ended() {
    let mut watch = Watch::new("Sample");
    let question = Asked::Questions(Private(vec![Question {
        text: "Which plan?\u{202e}".to_owned(),
        options: Vec::new(),
        several: false,
    }]));
    let tool = Asked::Tool {
        name: "mcp__own__look".to_owned(),
        input: Private(json!({"q": 1})),
        carries: None,
        leaves_to: None,
    };
    let answers = Reply::Answers(vec![Answer::Typed(Private("the private one".to_owned()))]);
    watch.asked(&question, None);
    watch.asked(&question, Some(&answers));
    watch.asked(&tool, Some(&Reply::Refuse));
    watch.asked(&tool, Some(&Reply::Allow));
    assert_eq!(
        watch.view(Duration::ZERO).lines[1..],
        [
            r#"You allowed · own · look · {"q":1}"#,
            r#"Refused · own · look · you did not allow it · {"q":1}"#,
            "You answered · Which plan?",
            "A question, not answered · Which plan?",
        ]
    );
    let reply = DeepReply {
        body: "Hi".to_owned(),
        sources: Vec::new(),
        questions: Vec::new(),
    };
    let views = watch.notes(&reply).views(&[], &[]);
    let titles: Vec<&str> = views.iter().map(|list| list.title.as_str()).collect();
    assert_eq!(titles, ["You allowed", "Refused"]);
    assert_eq!(views[0].lines[0].text, r#"own · look · {"q":1}"#);
}

/// AC-44, AC-45 (R-32): the result keeps the lists, with what to look at twice. The agent's own
/// sources are apart from what HyperMe saw leave, which they could look like.
#[test]
fn the_result_keeps_its_lists_with_marks() {
    let reply = DeepReply {
        body: "Hi".to_owned(),
        sources: vec!["src/plan.md · the date".to_owned()],
        questions: Vec::new(),
    };
    let notes = watched().notes(&reply);
    assert_eq!(notes.title(), "Deep task · Sample");
    let views = notes.views(&[], &[]);
    let titles: Vec<&str> = views.iter().map(|list| list.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Sources", "On the web", "Refused"],
        "an empty list does not show"
    );
    let lines =
        |list: usize| -> Vec<&str> { views[list].lines.iter().map(|l| l.text.as_str()).collect() };
    assert_eq!(lines(0), ["src/plan.md · the date"]);
    assert_eq!(
        lines(1),
        [
            "Searched · invoice export formats",
            "Opened · https://docs.example.test/a",
        ]
    );
    assert_eq!(
        lines(2)[1],
        r#"Bash · Claude Code refused it · {"command":"ls ~/work"}"#
    );
    assert_eq!(views[0].lines[0].marked, ["src/plan.md"]);
    assert_eq!(views[0].lines[0].words, ["a path"]);
}

/// AC-41: no object that fits says so, with Retry.
#[test]
fn no_draft_offers_retry() {
    let view = failure_view(Failure::NoResult, &project());
    assert_eq!(view.title, "The agent did not return a draft");
    assert_eq!(view.main.as_deref(), Some("Retry"));
}

/// AC-46, AC-47 (R-20, R-36): each end says what stopped it and that nothing was saved, and only
/// a failure offers Retry.
#[test]
fn an_end_with_nothing_says_why() {
    let view = stopped_view();
    assert_eq!(view.title, "Stopped. Nothing was saved.");
    assert!(view.lines.is_empty() && view.main.is_none());
    for (failure, words) in [
        (Failure::Time, "Stopped at its time limit."),
        (Failure::Turns, "Stopped after 40 steps."),
        (Failure::Budget, "Stopped at the $1.00 limit."),
        (Failure::Agent, "Claude Code ended before it had a draft."),
        (
            Failure::Garbled,
            "Claude Code wrote something HyperMe can't read.",
        ),
        (
            Failure::NeverAllowed,
            "Claude Code made a call HyperMe had not allowed.",
        ),
        (
            Failure::SecretShown,
            "A search showed a file that may hold secrets. What it showed may already have gone to Anthropic.",
        ),
    ] {
        let view = failure_view(failure, &project());
        assert_eq!(view.lines, [format!("{words} Nothing was saved.")]);
        assert_eq!(view.main.as_deref(), Some("Retry"));
    }
}

/// AC-56 (R-12a): the words say whether the mail was given.
#[test]
fn a_wrong_start_says_whether_the_mail_was_given() {
    let line = |given| failure_view(Failure::Start { given }, &project()).lines[0].clone();
    assert!(line(false).ends_with("Nothing was sent to it."));
    assert!(line(true).ends_with("already been given the mail."));
}

/// AC-81 (R-63, R-69): a project's server shows by the name the project gave it, and one that did
/// not start is named, on the running card and in what the result keeps.
#[test]
fn a_projects_server_shows_by_its_own_name() {
    let mut watch = Watch::new("Sample");
    watch.step(&RunStep::NotReady("project-4821-notes".to_owned()));
    let line = "notes did not start, so its tools aren't used";
    assert_eq!(watch.view(Duration::ZERO).lines[1..], [line]);
    watch.step(&RunStep::Tool("mcp__project-4821-notes__look".to_owned()));
    assert_eq!(watch.view(Duration::ZERO).lines[0], "0:00 · notes · look");
}
