//! Who may read the text of a meeting to write its notes (specs/1293-meetings, R-27 to R-29): one
//! service, or nobody. It holds other people's words, so nothing sends it without asking here.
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
/// run: the page keeps the button it showed, and never asks for another one at the press.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct Button(ResolvedTask);

impl Button {
    pub fn names(&self) -> &ResolvedTask {
        &self.0
    }

    pub fn pressed(self) -> ResolvedTask {
        self.0
    }
}

/// Who may read the text of the meeting that began as `start`, with the settings of now.
pub fn who_may_read(start: &NewMeeting, config: &Config) -> MayRead {
    let task = config.task(Task::MeetingNotes);
    let (then, now) = (start.cleanup, config.meetings.cleanup);
    if [then, now].contains(&MeetingCleanup::ThisMac) && !on_this_mac(&task.endpoint) {
        return MayRead::NoServerHere;
    }
    let address = |endpoint: &str| endpoint.trim_end_matches('/').to_owned();
    let named = start.named.as_ref().is_some_and(|service| {
        service.provider == task.provider && address(&service.endpoint) == address(&task.endpoint)
    });
    // The stricter of the two settings counts.
    match then.min(now) {
        MeetingCleanup::ThisMac => MayRead::ByItself(task),
        MeetingCleanup::Cloud if named => MayRead::ByItself(task),
        MeetingCleanup::Cloud | MeetingCleanup::Off => MayRead::IfPressed(Button(task)),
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
        match who_may_read(start, config) {
            MayRead::ByItself(task) => ("by itself", task.provider),
            MayRead::IfPressed(button) => ("if pressed", button.pressed().provider),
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
        let mut none = groq;
        none.named = None;
        assert_eq!(told(&none, &config(Cloud, "")).0, "if pressed");
    }

    /// A file with no setting is Off: nothing goes out by itself until the card names who reads.
    #[test]
    fn no_setting_is_off() {
        let config = Config::parse(DEFAULT_CONFIG, Path::new("config.toml")).unwrap();
        assert_eq!(config.meetings.cleanup, Off);
    }
}
