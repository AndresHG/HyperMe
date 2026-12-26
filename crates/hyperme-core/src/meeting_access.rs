//! Who may read the text of a meeting to write its notes (specs/1293-meetings, R-27 to R-29): one
//! service by itself, the user's other services by a press that names them (issue #1618), or nobody.
//! It holds other people's words, so nothing sends it without asking here.
//!
//! **The costly failure is text that reaches a service the user did not choose or did not see
//! named.** So where two answers fit, the one that sends less is taken.

use crate::config::{Config, ResolvedTask, Task, on_this_mac};
use crate::meeting_store::{MeetingCleanup, NewMeeting};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MayRead {
    /// This one, with no more questions.
    ByItself(ResolvedTask),
    /// This one, once the user presses the button that names it (R-28).
    IfPressed(Button),
    /// Only a server on this Mac may, and none is chosen for the notes.
    NoServerHere,
}

/// **Make notes**, with the service and the model it names. The press is a yes for those, for one
/// run of one meeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button(ResolvedTask);

impl Button {
    pub fn names(&self) -> &ResolvedTask {
        &self.0
    }

    /// The user pressed it on the meeting that began as `start`: who reads, or nobody when the
    /// settings have changed since the page showed it. The page then shows the button of now.
    pub fn pressed(&self, start: &NewMeeting, config: &Config) -> Option<ResolvedTask> {
        buttons(start, config)
            .into_iter()
            .find(|button| button == self)
            .map(|Button(task)| task)
    }
}

/// Every button for the notes of the meeting that began as `start`, with the settings of now: the
/// service of the notes, and then the other services that the user's tasks use, each once (issue
/// #1618). None of the others ever reads by itself, and whether it has its key is not looked at.
pub fn buttons(start: &NewMeeting, config: &Config) -> Vec<Button> {
    let MayRead::IfPressed(first) = who_may_read(start, config, false) else {
        // Nobody may: the page says so, and asks for a server on this Mac.
        return vec![];
    };
    let mut buttons = vec![first];
    let mut seen = vec![config.task(Task::MeetingNotes)];
    // Chat has no model of its own here, so this is the default of every task.
    let default = config.without_its_own(Task::Chat);
    let others = [Task::Commands, Task::Chat, Task::Email].map(|task| config.task(task));
    for task in std::iter::once(default).chain(others) {
        if seen.iter().any(|s| same_service(s, &task)) {
            continue;
        }
        if !only_here(start, config) || on_this_mac(&task.endpoint) {
            buttons.push(Button(task.clone()));
        }
        seen.push(task);
    }
    buttons
}

fn same_address(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

fn same_service(a: &ResolvedTask, b: &ResolvedTask) -> bool {
    a.provider == b.provider && same_address(&a.endpoint, &b.endpoint)
}

/// Whether the card that began the meeting named this service (R-20).
pub fn was_named(start: &NewMeeting, task: &ResolvedTask) -> bool {
    start.named.as_ref().is_some_and(|service| {
        service.provider == task.provider && same_address(&service.endpoint, &task.endpoint)
    })
}

/// Whether only a server on this Mac may read it: the setting then, or the one now, says so.
pub fn only_here(start: &NewMeeting, config: &Config) -> bool {
    [start.cleanup, config.meetings.cleanup].contains(&MeetingCleanup::ThisMac)
}

/// Who may read the text of the meeting that began as `start`, with the settings of now.
/// `by_itself` is the step's own ([`crate::meeting_store::StepLine::by_itself`], R-55): without it
/// nothing is sent with no press. A page that wants the button, to make the notes or to try again,
/// asks with `false`; one that asks if the switch may be turned on, with `true`.
pub fn who_may_read(start: &NewMeeting, config: &Config, by_itself: bool) -> MayRead {
    let task = config.task(Task::MeetingNotes);
    let (then, now) = (start.cleanup, config.meetings.cleanup);
    if only_here(start, config) && !on_this_mac(&task.endpoint) {
        return MayRead::NoServerHere;
    }
    // Off, then or now, waits for the press; and so does a service the card did not name, one on
    // this Mac too, since it may send the text on.
    if by_itself && was_named(start, &task) && then.min(now) != MeetingCleanup::Off {
        MayRead::ByItself(task)
    } else {
        MayRead::IfPressed(Button(task))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::config::DEFAULT_CONFIG;
    use crate::meeting_store::{Service, StartedBy};
    use MeetingCleanup::{Cloud, Off, ThisMac};

    const LOCAL: &str = "[models.meeting_notes]\nprovider = \"local\"\nmodel = \"tiny\"\n";

    fn config(cleanup: MeetingCleanup, more: &str) -> Config {
        let word = match cleanup {
            Off => "off",
            ThisMac => "this-mac",
            Cloud => "cloud",
        };
        let text = format!("{DEFAULT_CONFIG}\n[meetings]\ncleanup = \"{word}\"\n{more}");
        Config::parse(&text, Path::new("config.toml")).unwrap()
    }

    fn start(cleanup: MeetingCleanup, provider: &str, endpoint: &str) -> NewMeeting {
        NewMeeting {
            started_ms: 0,
            utc_offset_min: 0,
            started_by: StartedBy::Card,
            language: "es-ES".into(),
            cleanup,
            named: Some(Service {
                provider: provider.into(),
                endpoint: endpoint.into(),
            }),
        }
    }

    /// `by itself`, `if pressed` or `nobody`, and the provider.
    fn told(start: &NewMeeting, config: &Config) -> (&'static str, String) {
        match who_may_read(start, config, true) {
            MayRead::ByItself(task) => ("by itself", task.provider),
            MayRead::IfPressed(button) => ("if pressed", button.names().provider.clone()),
            MayRead::NoServerHere => ("nobody", String::new()),
        }
    }

    /// AC-21: every setting of when it was recorded with every one of now, for a service outside
    /// and a server on this Mac.
    #[test]
    fn every_setting_then_and_now() {
        for (then, now, outside, here) in [
            (Off, Off, "if pressed", "if pressed"),
            (Off, ThisMac, "nobody", "if pressed"),
            (Off, Cloud, "if pressed", "if pressed"),
            (ThisMac, Off, "nobody", "if pressed"),
            (ThisMac, ThisMac, "nobody", "by itself"),
            (ThisMac, Cloud, "nobody", "by itself"),
            (Cloud, Off, "if pressed", "if pressed"),
            (Cloud, ThisMac, "nobody", "by itself"),
            (Cloud, Cloud, "by itself", "by itself"),
        ] {
            let groq = start(then, "groq", "https://api.groq.com/openai/v1/");
            assert_eq!(
                told(&groq, &config(now, "")).0,
                outside,
                "{then:?}, {now:?}"
            );
            let local = start(then, "local", "http://127.0.0.1:11434/v1");
            assert_eq!(
                told(&local, &config(now, LOCAL)),
                (here, "local".to_owned()),
                "{then:?}, {now:?}"
            );
        }
    }

    /// AC-21: a service the card did not name gets nothing by itself: another provider, the same
    /// one at another address, or any when the card named none.
    #[test]
    fn only_the_service_the_card_named() {
        let groq = start(Cloud, "groq", "https://api.groq.com/openai/v1");
        let haiku =
            "[models.meeting_notes]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n";
        let moved = "[models.meeting_notes]\nprovider = \"groq\"\nmodel = \"m\"\nendpoint = \"https://proxy.example/v1\"\n";
        let other_model = "[models.meeting_notes]\nprovider = \"groq\"\nmodel = \"another\"\n";
        assert_eq!(told(&groq, &config(Cloud, haiku)).0, "if pressed");
        assert_eq!(told(&groq, &config(Cloud, moved)).0, "if pressed");
        assert_eq!(told(&groq, &config(Cloud, other_model)).0, "by itself");
        assert_eq!(told(&groq, &config(ThisMac, LOCAL)).0, "if pressed");
        let local = start(ThisMac, "local", "http://127.0.0.1:1234/v1");
        assert_eq!(told(&local, &config(ThisMac, LOCAL)).0, "if pressed");
        let mut none = groq;
        none.named = None;
        assert_eq!(told(&none, &config(Cloud, "")).0, "if pressed");
    }

    /// AC-21: a press on a page that shows the service of before sends nothing.
    #[test]
    fn a_press_is_for_what_the_button_named() {
        let groq = start(Off, "groq", "https://api.groq.com/openai/v1");
        let MayRead::IfPressed(button) = who_may_read(&groq, &config(Off, ""), true) else {
            panic!("it waits for the press")
        };
        let pressed = |now, more| button.pressed(&groq, &config(now, more));
        assert_eq!(pressed(Off, "").as_ref(), Some(button.names()));
        assert_eq!(pressed(ThisMac, ""), None);
        assert_eq!(pressed(Off, LOCAL), None);
        let other_model = "[models.meeting_notes]\nprovider = \"groq\"\nmodel = \"another\"\n";
        assert_eq!(pressed(Off, other_model), None);
    }

    const CLAUDE: &str = "provider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n";
    const OPENAI: &str = "provider = \"openai\"\nmodel = \"gpt-6-luna\"\n";

    fn offered(start: &NewMeeting, config: &Config) -> Vec<(String, String)> {
        let of = |b: &Button| (b.names().provider.clone(), b.names().model.clone());
        buttons(start, config).iter().map(of).collect()
    }

    /// 1618 AC-1: the service of the notes first, then each other one that a task uses, once, with
    /// the model of the first task that uses it. The service of the notes with another model is no
    /// other service.
    #[test]
    fn the_services_of_the_other_tasks_are_offered_once() {
        let groq = start(Off, "groq", "https://api.groq.com/openai/v1");
        let first = |c: &Config| {
            let notes = c.task(Task::MeetingNotes);
            (notes.provider, notes.model)
        };
        let none = config(Off, "");
        assert_eq!(offered(&groq, &none), [first(&none)]);

        let same = "[models.chat]\nprovider = \"groq\"\nmodel = \"another\"\n";
        let same = config(Off, same);
        assert_eq!(offered(&groq, &same), [first(&same)]);

        let haiku = ("anthropic".to_owned(), "claude-haiku-5-5".to_owned());
        let luna = ("openai".to_owned(), "gpt-6-luna".to_owned());
        let sonnet = CLAUDE.replace("haiku", "sonnet");
        let more =
            format!("[models.commands]\n{CLAUDE}[models.chat]\n{OPENAI}[models.email]\n{sonnet}");
        let tasks = config(Off, &more);
        assert_eq!(offered(&groq, &tasks), [first(&tasks), haiku.clone(), luna]);

        let text = DEFAULT_CONFIG.replacen(
            "[models.default]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"",
            &format!("[models.default]\n{}", CLAUDE.trim_end()),
            1,
        );
        let default = Config::parse(&text, Path::new("config.toml")).unwrap();
        assert_eq!(offered(&groq, &default), [first(&default), haiku]);
    }

    /// 1618 AC-2: another service gets the text only by its own button, never by itself, and not
    /// after its model or the setting changed.
    #[test]
    fn another_service_reads_only_by_its_own_button() {
        let groq = start(Cloud, "groq", "https://api.groq.com/openai/v1");
        let claude = format!("[models.commands]\n{CLAUDE}");
        let now = config(Cloud, &claude);
        assert_eq!(told(&groq, &now), ("by itself", "groq".to_owned()));
        let all = buttons(&groq, &now);
        assert_eq!(all.len(), 2);
        for button in &all {
            assert_eq!(button.pressed(&groq, &now).as_ref(), Some(button.names()));
        }
        let sonnet = claude.replace("haiku", "sonnet");
        for changed in [
            config(Cloud, ""),
            config(Cloud, &sonnet),
            config(ThisMac, &claude),
        ] {
            assert_eq!(all[1].pressed(&groq, &changed), None);
        }
    }

    /// 1618 AC-2: when only a server on this Mac may read it, then or now, the others offered are
    /// servers on this Mac too, and with none for the notes there is no button.
    #[test]
    fn on_this_mac_offers_nothing_outside() {
        let more = format!("{LOCAL}[models.commands]\n{CLAUDE}");
        for (then, now) in [(ThisMac, Cloud), (Off, ThisMac)] {
            let groq = start(then, "groq", "https://api.groq.com/openai/v1");
            let local = ("local".to_owned(), "tiny".to_owned());
            assert_eq!(offered(&groq, &config(now, &more)), [local], "{then:?}");
            let none = LOCAL.replace("meeting_notes", "chat");
            assert_eq!(offered(&groq, &config(now, &none)), [], "{then:?}");
        }
    }

    /// AC-38: with the switch off nothing is sent by itself, whatever the settings say, and the
    /// button is there and works.
    #[test]
    fn with_the_switch_off_it_waits_for_the_press() {
        let groq = start(Cloud, "groq", "https://api.groq.com/openai/v1");
        let config = config(Cloud, "");
        let MayRead::IfPressed(button) = who_may_read(&groq, &config, false) else {
            panic!("it waits for the press")
        };
        assert_eq!(
            button.pressed(&groq, &config).as_ref(),
            Some(button.names())
        );
    }

    /// A file with no setting is Off: nothing goes out by itself until the card names who reads.
    #[test]
    fn no_setting_is_off() {
        let config = Config::parse(DEFAULT_CONFIG, Path::new("config.toml")).unwrap();
        assert_eq!(config.meetings.cleanup, Off);
    }
}
