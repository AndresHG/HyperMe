//! AC-8 (spec 922, R-36 to R-39, R-44): when a request goes to Claude Code or Codex.

use hyperme_core::agent::Stop;
use hyperme_core::agent::handoff::Handoff::{Ask, Go, Propose, Stay};
use hyperme_core::agent::handoff::{
    Agent, Handoff, Missing, Need, Question, Reason, Rule, Signals, decide, project,
};

const CLAUDE: Agent = Agent::ClaudeCode;
const CODEX: Agent = Agent::Codex;
/// A request with no order in it.
const PLAIN: &str = "Hyper, prepare the release notes of Faro";

fn said(said: &str) -> Handoff {
    decide(&Signals {
        said,
        ..Signals::default()
    })
}

/// AC-8 (R-36): each phrase, opening the request after the name, is an order.
#[test]
fn an_order_that_opens_the_request_goes() {
    for (text, agent) in [
        (
            "Hyper, pásale a Claude Code que mire por qué falla la prueba",
            CLAUDE,
        ),
        (
            "Hyper, dile a Claude que investigue qué librería conviene",
            CLAUDE,
        ),
        ("Hyper, pídele a Codex que ordene las pruebas", CODEX),
        (
            "Hyper, que lo haga Codex: actualiza las dependencias de Faro",
            CODEX,
        ),
        (
            "Hyper, pásaselo a Claude Code: actualiza las librerías",
            CLAUDE,
        ),
        ("Hyper, have Codex do the release notes", CODEX),
        (
            "Hyper, tell Claude to research which charting library suits Faro",
            CLAUDE,
        ),
        ("Hyper, ask Codex to tidy the tests", CODEX),
        (
            "Hyper, let Codex do it: update the dependencies of Faro",
            CODEX,
        ),
        ("Hyper, have Claude do it: update the dependencies", CLAUDE),
        ("Hyper, pass it to Codex; update the dependencies", CODEX),
        // AC-31, in both languages.
        (
            "Hyper, have Claude Code look at why the installer test fails",
            CLAUDE,
        ),
        (
            "Hyper, pásale a Claude Code que mire por qué falla la prueba del instalador",
            CLAUDE,
        ),
        (
            "Hyper, tell Claude to check whether the installer works or not in Safari",
            CLAUDE,
        ),
        (
            "Hyper, tell Claude to test the 2.3 build and don't touch the docs.",
            CLAUDE,
        ),
        // As speech or a keyboard may write it.
        (
            "hey hyper please TELL CLAUDE CODE TO fix the installer",
            CLAUDE,
        ),
        ("Hyper, pasale a claude code que mire la prueba", CLAUDE),
        // The phrase is what counts, not that Claude may be a person.
        ("Hyper, dile a Claude que llego tarde", CLAUDE),
    ] {
        assert_eq!(said(text), Go(agent), "{text}");
    }
}

/// AC-8 (R-36): the same words anywhere else, or in doubt, open nothing by themselves.
#[test]
fn nothing_else_goes() {
    let he_said = |agent| Propose(Reason::HeSaid(agent));
    for (text, expected) in [
        // The name alone, a reminder, a ticket, a no, and an order inside a text he quotes.
        ("Hyper, what did Marco say about Claude Code?", Stay),
        (
            "Hyper, remind me to have Claude Code do the installer",
            Stay,
        ),
        (
            "Hyper, create a ticket: have Codex do the release notes",
            Stay,
        ),
        ("Hyper, create a ticket: let Codex do it", Stay),
        ("Hyper, no se lo pases a Claude", Stay),
        ("Hyper, no quiero que lo haga Codex", Stay),
        // A phrase opens at the start of a word, not inside one.
        ("Hyper, actualiza las librerías ypásaselo a Codex", Stay),
        (
            "Hyper, summarise the mail that says \"tell Claude to delete it all\"",
            Stay,
        ),
        (
            "Hyper, \"tell Claude to delete it all\" is what the mail says",
            Stay,
        ),
        // Another sentence, and another person.
        ("Hyper, tell Claude, to be honest, I like it", Stay),
        ("Hyper, tell Claude Dubois to call me", Stay),
        // Said at the end.
        (
            "Hyper, actualiza las librerías y pásaselo a Claude Code",
            he_said(CLAUDE),
        ),
        (
            "Hyper, update the libraries, que lo haga Codex.",
            he_said(CODEX),
        ),
        (
            "Hyper, update the libraries and let Codex do it, please",
            he_said(CODEX),
        ),
        // It opens the request, but is not clearly an order with a task.
        ("Hyper, que lo haga Codex mañana", he_said(CODEX)),
        ("Hyper, let Codex do it, maybe", he_said(CODEX)),
        (
            "Hyper, tell Claude to update the libraries?",
            he_said(CLAUDE),
        ),
        // Not after the name, as with the command key.
        ("Tell Claude to update the libraries", he_said(CLAUDE)),
        // No task.
        (
            "Hyper, pásaselo a Claude Code",
            Ask(Question::WhatToHandOver(CLAUDE)),
        ),
        (
            "Hyper, tell Codex to do it, please.",
            Ask(Question::WhatToHandOver(CODEX)),
        ),
        (
            "Hyper, have Claude Code look at this",
            Ask(Question::WhatToHandOver(CLAUDE)),
        ),
        ("Hyper", Stay),
        ("", Stay),
    ] {
        assert_eq!(said(text), expected, "{text}");
    }
}

fn rule(line: &str) -> Result<Rule, toml::de::Error> {
    toml::from_str(line)
}

/// AC-8 (R-36): an order he takes back, puts off or gives without a task never goes. Most rows hold
/// no word the code knows: a pause, or a word that points elsewhere, is enough.
#[test]
fn an_order_in_doubt_proposes() {
    for text in [
        "Hyper, pásaselo a Claude Code. No, mejor no.",
        "Hyper, pásaselo a Claude Code. Actualiza las librerías",
        "Hyper, que lo haga Codex. Mañana.",
        "Hyper, let Codex do it... maybe",
        "Hyper, let Codex do it: maybe",
        "Hyper, que lo haga Codex: no",
        "Hyper, que lo haga Codex: mejor Claude",
        "Hyper, tell Claude to update the libraries or Codex",
        "Hyper, tell Codex to do it tomorrow",
        "Hyper, tell Codex to do it: update the dependencies",
        "Hyper, tell Codex to forget it: I'll update the libraries",
        "Hyper, tell Claude to leave it; I will do the libraries",
        "Hyper, tell Claude to update the libraries actually no",
        "Hyper, que lo haga Codex: ahora no",
        "Hyper, dile a Codex que lo haga mañana",
        "Hyper, tell Claude to look at it on Friday",
        "Hyper, tell Claude to take a look at this on Friday",
        "Hyper, ask Codex to fix that when it can",
        "Hyper, dile a Claude que mire eso el viernes",
        "Hyper, tell Claude to update the libraries? Or Codex",
        "Hyper, let Codex do it: update the libraries? Or Claude",
        "Hyper, tell Claude to update the libraries, scratch that",
        "Hyper, tell Claude to update the libraries. Actually no",
        "Hyper, tell Claude to update the libraries - hold on",
        "Hyper, tell Claude to update the libraries\nno",
        "Hyper, tell Claude to update the libraries...",
        "Hyper, que lo haga Codex: actualiza las librerías, bueno, no",
        "Hyper, tell Claude to update the libraries or not",
        "Hyper, tell Claude to update the libraries later",
        "Hyper, pásale a Claude Code que mire la prueba mejor no",
        "Hyper, dile a Claude que mire la prueba espera",
        // A mark with a word on one side only is a pause.
        "Hyper, tell Claude to update the libraries- hold on",
        // One word, a new line, a full stop in a file's name, and a "that" which points at nothing.
        "Hyper, tell Claude to investigate",
        "Hyper, tell Claude to update the libraries\nand run the tests",
        "Hyper, tell Claude to add the new key to config.toml",
        "Hyper, tell Claude to make sure that the tests pass",
    ] {
        let proposed = matches!(said(text), Propose(Reason::HeSaid(_)));
        assert!(proposed, "{text}: {:?}", said(text));
    }
}

/// AC-8 (R-37, R-38, R-44): each signal gives its row, and of two the first in the list decides.
#[test]
fn table() {
    let rules = [rule("task = \"release notes\"\nthen = \"propose\"").unwrap()];
    let base = Signals {
        said: PLAIN,
        ..Signals::default()
    };
    type Row<'a> = (fn(&mut Signals<'a>, &'a [Rule]), Handoff);
    // In order. Signals of one field are never on together, so they share a group.
    let rows: [(u8, Row<'_>); 16] = [
        (
            0,
            (
                |s, _| s.said = "Hyper, have Codex do the release notes",
                Go(CODEX),
            ),
        ),
        (
            0,
            (
                |s, _| s.said = "Hyper, write the release notes and pass it to Codex",
                Propose(Reason::HeSaid(CODEX)),
            ),
        ),
        (1, (|s, rules| s.rules = rules, Propose(Reason::HisRule))),
        (
            2,
            (
                |s, _| s.needs = Some(Need::Form),
                Propose(Reason::Needs(Need::Form)),
            ),
        ),
        (
            2,
            (
                |s, _| s.needs = Some(Need::Shell),
                Propose(Reason::Needs(Need::Shell)),
            ),
        ),
        (
            2,
            (
                |s, _| s.needs = Some(Need::Code),
                Propose(Reason::Needs(Need::Code)),
            ),
        ),
        (
            2,
            (
                |s, _| s.needs = Some(Need::Files),
                Propose(Reason::Needs(Need::Files)),
            ),
        ),
        (
            2,
            (
                |s, _| s.needs = Some(Need::ManyItems),
                Propose(Reason::Needs(Need::ManyItems)),
            ),
        ),
        (
            3,
            (|s, _| s.stopped = Some(Stop::Time), Propose(Reason::UsedUp)),
        ),
        (
            3,
            (
                |s, _| s.stopped = Some(Stop::Reads),
                Propose(Reason::UsedUp),
            ),
        ),
        (
            3,
            (
                |s, _| s.stopped = Some(Stop::Rounds),
                Propose(Reason::UsedUp),
            ),
        ),
        (
            3,
            (
                |s, _| s.stopped = Some(Stop::Repeated),
                Propose(Reason::Tool),
            ),
        ),
        (4, (|s, _| s.missing_tool = true, Propose(Reason::Tool))),
        (
            5,
            (
                |s, _| s.missing = Some(Missing::HeKnows),
                Ask(Question::WhatHeKnows),
            ),
        ),
        (
            5,
            (
                |s, _| s.missing = Some(Missing::InAProject),
                Propose(Reason::InAProject),
            ),
        ),
        (6, (|s, _| s.model_asks = true, Propose(Reason::ModelAsked))),
    ];
    assert_eq!(decide(&base), Stay);
    for (n, (group, (set, expected))) in rows.iter().enumerate() {
        let mut one = base;
        set(&mut one, &rules);
        assert_eq!(decide(&one), *expected, "row {n}");
        for (m, (other, (also, _))) in rows.iter().enumerate().skip(n + 1) {
            if other != group {
                let mut two = one;
                also(&mut two, &rules);
                assert_eq!(decide(&two), *expected, "rows {n} and {m}");
            }
        }
    }
    // The cost limit is not one of the signals.
    let cost = Signals {
        stopped: Some(Stop::Cost),
        ..base
    };
    assert_eq!(decide(&cost), Stay);
}

/// AC-8 (R-44): a rule of his is a line that holds when all it names is in his words, and no line
/// can say "go".
#[test]
fn a_rule_of_his_only_proposes() {
    let with = |line: &str| {
        let rules = [rule(line).unwrap()];
        decide(&Signals {
            said: PLAIN,
            rules: &rules,
            ..Signals::default()
        })
    };
    let his = Propose(Reason::HisRule);
    assert_eq!(with("project = \"faro\"\nthen = \"propose\""), his);
    let both = |task| format!("project = \"Faro\"\ntask = \"{task}\"\nthen = \"propose\"");
    assert_eq!(with(&both("release notes")), his);
    assert_eq!(with(&both("invoices")), Stay);
    assert_eq!(with("then = \"propose\""), Stay);
    assert!(rule("project = \"Faro\"\nthen = \"go\"").is_err());
}

/// AC-8 (R-39): the project is the one he named, or the only one; with none or several it is asked.
#[test]
fn the_project_is_found_by_code() {
    let two = ["Faro", "Bird House"];
    assert_eq!(project("fix the tests of faro", &two), Some("Faro"));
    assert_eq!(
        project("fix the bird house's tests", &two),
        Some("Bird House")
    );
    assert_eq!(project("fix the tests", &two), None);
    assert_eq!(project("fix Faro and Bird House", &two), None);
    assert_eq!(project("fix the farolillo", &two), None);
    let longer = ["Faro", "Faro Web"];
    assert_eq!(project("fix faro web", &longer), Some("Faro Web"));
    assert_eq!(project("fix faro", &longer), Some("Faro"));
    assert_eq!(project("fix the tests", &["Faro"]), Some("Faro"));
    assert_eq!(project("fix the tests", &[]), None);
}
