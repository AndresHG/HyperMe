//! The words of a meeting's cards and of its red sign (specs/1293-meetings, R-5, R-18, R-20,
//! R-53, R-55). Words only: when a card shows is decided by the rules of a meeting, and how it
//! looks by the window.
//!
//! **The costly failure is a card or a message that says less than what happens to other people's
//! words, or that names another service than the one kept.** So "Transcribe?" is one value: what
//! it says, what Copy message says and what the store keeps ([`TranscribeCard::starts`]) all come
//! from the same fields, read from the settings once.
//!
//! The caller takes [`TranscribeCard::notes_by_themselves`] from this same card too, and does not
//! read the setting again. The words for a room are still to be written: these say "call".
//!
//! Only the notes are told of. When the text is cleaned too, by a service that is not that of the
//! notes, the card and the store need both names.

use std::time::Duration;

use crate::config::{Config, ProviderEntry, Task, on_this_mac};
use crate::lang::Lang;
use crate::meeting::{NOTICE_KEEPS_GOING, Side};
use crate::meeting_recorder::Hears;
use crate::meeting_store::{MeetingCleanup, NewMeeting, Service, StartedBy};

pub const TRANSCRIBE: &str = "Transcribe";
pub const CLOSE: &str = "Close";
pub const COPY_MESSAGE: &str = "Copy message";
/// On the sign, until the first sound of the other side arrives (6.5).
pub const CANNOT_HEAR_THEM: &str = "I can't hear the others yet";

/// On the sign while macOS's question about the microphone is on the screen.
pub const MACOS_ASKS: &str = "macOS is asking about the microphone";

/// What the red sign says of the sides it cannot hear (6.5, R-30); empty when all is well. Of a
/// microphone's side a person who is silent is nothing to tell, but pure zeros are. While macOS is
/// `asking` for the microphone nothing is broken: the answer is the user's.
pub fn cannot_hear(sides: &[(Side, Hears)], asking: bool) -> String {
    if asking {
        return MACOS_ASKS.to_owned();
    }
    let lines = sides.iter().filter_map(|side| match side {
        (Side::Me, Hears::Lost | Hears::OnlyZeros) => Some("I can't hear you"),
        (Side::Them, Hears::Lost) => Some("I can't hear the others"),
        (Side::Room, Hears::Lost | Hears::OnlyZeros) => Some("I can't hear the room"),
        (Side::Them, Hears::NothingYet) => Some(CANNOT_HEAR_THEM),
        _ => None,
    });
    lines.collect::<Vec<_>>().join(". ")
}

/// "Start meeting" in the menu, and whether it can be pressed. While it cannot, it says why.
pub fn start_item(dictating: bool, recording: bool) -> (&'static str, bool) {
    match (recording, dictating) {
        (true, _) => ("Start meeting (one is being recorded)", false),
        (false, true) => ("Start meeting (after this dictation)", false),
        (false, false) => ("Start meeting", true),
    }
}

/// The language the card proposes (R-18): that of the last meeting, else the Mac's, else English.
/// Both are tags such as `es-ES`; any language but the two is passed over.
pub fn proposed_language(last_meeting: Option<&str>, mac: Option<&str>) -> Lang {
    [last_meeting, mac]
        .into_iter()
        .flatten()
        .find_map(|tag| {
            let language = tag.split(['-', '_']).next()?;
            Lang::from_code(&language.to_ascii_lowercase())
        })
        .unwrap_or(Lang::En)
}

/// "Transcribe?", the same for every way to start (R-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscribeCard {
    started_by: StartedBy,
    app: Option<String>,
    language: Lang,
    cleanup: MeetingCleanup,
    reader: Option<Reader>,
    notes_setting: bool,
}

/// Who may read the text by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Reader {
    service: Service,
    /// How the card and the message call it, when it is not on this Mac.
    outside: Option<String>,
}

impl TranscribeCard {
    /// `app` is the name of the one the call is in, when it is known. Whether the notes are made
    /// when it ends comes from `[meetings] make_notes` (R-55).
    pub fn new(started_by: StartedBy, app: Option<&str>, language: Lang, config: &Config) -> Self {
        let task = config.task(Task::MeetingNotes);
        let here = on_this_mac(&task.endpoint);
        // What is said to be read on this Mac is kept so: a later press cannot send it outside.
        let cleanup = match config.meetings.cleanup {
            MeetingCleanup::Cloud if here => MeetingCleanup::ThisMac,
            setting => setting,
        };
        let reader = match cleanup {
            MeetingCleanup::Off => None,
            // The text never goes outside with this setting, so no outside service is named.
            MeetingCleanup::ThisMac if !here => None,
            MeetingCleanup::ThisMac | MeetingCleanup::Cloud => Some(Reader {
                outside: (!here).then(|| name_of(&task.provider, &task.endpoint, config)),
                service: Service {
                    provider: task.provider,
                    endpoint: task.endpoint,
                },
            }),
        };
        TranscribeCard {
            started_by,
            app: app.map(str::to_owned),
            language,
            cleanup,
            reader,
            notes_setting: config.meetings.make_notes,
        }
    }

    pub fn title(&self) -> String {
        match (&self.app, self.started_by) {
            (Some(app), _) => format!("In a call in {app}. Transcribe?"),
            (None, StartedBy::Card) => "In a call. Transcribe?".to_owned(),
            (None, StartedBy::Hand | StartedBy::Room) => "Transcribe?".to_owned(),
        }
    }

    pub fn language(&self) -> String {
        format!("Language: {}", name(self.language))
    }

    /// The button that changes the language.
    pub fn other_language(&self) -> String {
        format!("Change to {}", name(other(self.language)))
    }

    pub fn change_language(&mut self) {
        self.language = other(self.language);
    }

    /// What each key does, for a card that holds its keys (R-3).
    pub fn keys(&self) -> String {
        format!(
            "↵ {TRANSCRIBE} · ⌘K {} · esc {CLOSE}",
            self.other_language()
        )
    }

    /// What is done with the text after the call.
    pub fn who_reads(&self) -> String {
        let Some(reader) = &self.reader else {
            return match self.cleanup {
                MeetingCleanup::ThisMac => {
                    "No server on this Mac is chosen, so nobody writes the notes."
                }
                _ => "No service gets the text unless you press Make notes.",
            }
            .to_owned();
        };
        let service = reader.outside.as_deref().unwrap_or("a server on this Mac");
        if self.notes_setting {
            format!("After the call, the full text goes to {service}, which writes the notes.")
        } else {
            format!("The full text goes to {service} only if you ask for the notes.")
        }
    }

    /// What Copy message puts on the clipboard, in the meeting's language (R-20).
    pub fn message(&self) -> String {
        let outside = self.reader.as_ref().map(|r| r.outside.as_deref());
        // The message cannot be taken back. So with the notes setting off it still names who may
        // read, since the switch can be turned on until the end; and Off tells of the press.
        let (recibe, gets) = if self.notes_setting {
            ("recibe", "gets")
        } else {
            ("puede recibir", "may get")
        };
        let (hello, reads, stop) = match self.language {
            Lang::Es => (
                "Hola, estoy transcribiendo esta llamada con HyperMe para tomar notas.",
                match (outside, self.cleanup) {
                    (Some(Some(service)), _) => format!(
                        " Un servicio externo, {service}, {recibe} el texto de todo lo que decimos para escribirlas."
                    ),
                    (Some(None), _) => format!(" Un programa en mi Mac {recibe} el texto de todo lo que decimos para escribirlas."),
                    (None, MeetingCleanup::Off) => " Puede que después le pida a un servicio externo que las escriba a partir del texto.".to_owned(),
                    (None, _) => String::new(),
                },
                "Si alguien prefiere que no lo haga, que me lo diga y lo paro.",
            ),
            Lang::En => (
                "Hi, I'm transcribing this call with HyperMe to take notes.",
                match (outside, self.cleanup) {
                    (Some(Some(service)), _) => format!(
                        " An outside service, {service}, {gets} the text of everything we say to write them."
                    ),
                    (Some(None), _) => format!(" A program on my Mac {gets} the text of everything we say to write them."),
                    (None, MeetingCleanup::Off) => " I may ask an outside service later to write them from the text.".to_owned(),
                    (None, _) => String::new(),
                },
                "If anyone would rather I didn't, tell me and I'll stop.",
            ),
        };
        format!("{hello}{reads} {stop}")
    }

    /// Whether the notes are made by themselves when this meeting ends: where its switch starts.
    pub fn notes_by_themselves(&self) -> bool {
        self.notes_setting && self.reader.is_some()
    }

    /// What the store keeps after the yes to this card. It is never read from the settings again,
    /// which may have changed while the card was up.
    pub fn starts(&self, started_ms: i64, utc_offset_min: i32) -> NewMeeting {
        NewMeeting {
            started_ms,
            utc_offset_min,
            started_by: self.started_by,
            language: tag(self.language).to_owned(),
            cleanup: self.cleanup,
            named: self.reader.as_ref().map(|r| r.service.clone()),
        }
    }
}

/// The provider's name, with the host beside it when the address is not the one HyperMe ships for
/// it: a proxy, or a provider the user wrote, whose name may say less than where the text goes.
pub fn name_of(provider: &str, endpoint: &str, config: &Config) -> String {
    let name = config.provider(provider).map_or(provider, |p| &p.name);
    let shipped = Config::default();
    let same =
        |p: &ProviderEntry| p.endpoint.trim_end_matches('/') == endpoint.trim_end_matches('/');
    if shipped.provider(provider).is_some_and(same) {
        return name.to_owned();
    }
    let url = url::Url::parse(endpoint).ok();
    match url.as_ref().and_then(|u| u.host_str()) {
        Some(host) => format!("{name} ({host})"),
        None => name.to_owned(),
    }
}

/// The language as the recognizer and the store take it.
pub fn tag(language: Lang) -> &'static str {
    match language {
        Lang::Es => "es-ES",
        Lang::En => "en-US",
    }
}

fn name(language: Lang) -> &'static str {
    match language {
        Lang::Es => "Spanish",
        Lang::En => "English",
    }
}

fn other(language: Lang) -> Lang {
    match language {
        Lang::Es => Lang::En,
        Lang::En => Lang::Es,
    }
}

/// A button of a [`Question`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    KeepGoing,
    StopNow,
}

impl Press {
    pub fn label(self) -> &'static str {
        match self {
            Press::KeepGoing => "Keep going",
            Press::StopNow => "Stop now",
        }
    }
}

/// A card shown while a meeting is recorded. It takes clicks only (R-52), so it names no key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    pub buttons: &'static [Press],
}

/// `left` is the time until the recording stops by itself, here and below.
pub fn call_ended(left: Duration) -> Question {
    Question {
        text: format!("Call ended. Stopping in {} s", up(left, 1)),
        buttons: &[Press::StopNow, Press::KeepGoing],
    }
}

pub fn still_there(left: Duration) -> Question {
    Question {
        text: format!("Still in the meeting? Stopping in {} s", up(left, 1)),
        buttons: &[Press::StopNow, Press::KeepGoing],
    }
}

/// Nobody has been heard since the start (R-53).
pub fn nobody_yet(left: Duration) -> Question {
    let minutes = up(left, 60);
    let s = if minutes == 1 { "" } else { "s" };
    Question {
        text: format!("I haven't heard anyone yet. I'll stop in {minutes} minute{s}"),
        buttons: match NOTICE_KEEPS_GOING {
            true => &[Press::StopNow, Press::KeepGoing],
            false => &[Press::StopNow],
        },
    }
}

/// `left` in units of `seconds`, rounded up and never 0: while the card is there it still records.
fn up(left: Duration, seconds: u128) -> u128 {
    left.as_millis().div_ceil(seconds * 1000).max(1)
}

/// The time on the red sign.
pub fn elapsed(since_the_yes: Duration) -> String {
    let seconds = since_the_yes.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::config::DEFAULT_CONFIG;
    use crate::meeting_access::{MayRead, who_may_read};
    use MeetingCleanup::{Cloud, Off, ThisMac};

    const LOCAL: &str = "[models.meeting_notes]\nprovider = \"local\"\nmodel = \"tiny\"\n";
    const HAIKU: &str =
        "[models.meeting_notes]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n";

    fn config(cleanup: MeetingCleanup, more: &str) -> Config {
        let word = match cleanup {
            Off => "off",
            ThisMac => "this-mac",
            Cloud => "cloud",
        };
        let text = format!("{DEFAULT_CONFIG}\n[meetings]\ncleanup = \"{word}\"\n{more}");
        Config::parse(&text, Path::new("config.toml")).unwrap()
    }

    fn card(language: Lang, notes_setting: bool, config: &Config) -> TranscribeCard {
        let app = Some("Google Chrome");
        let mut config = config.clone();
        config.meetings.make_notes = notes_setting;
        TranscribeCard::new(StartedBy::Card, app, language, &config)
    }

    /// AC-11 (R-5): "Start meeting" cannot be pressed beside a dictation nor a recording, and says why.
    #[test]
    fn the_item_says_why_it_waits() {
        assert_eq!(start_item(false, false), ("Start meeting", true));
        for (dictating, recording, why) in [
            (true, false, "after this dictation"),
            (false, true, "one is being recorded"),
            (true, true, "one is being recorded"),
        ] {
            let (text, on) = start_item(dictating, recording);
            assert!(!on && text.contains(why), "{text}");
        }
    }

    /// AC-36: the sign says which side it cannot hear, and nothing when all is well.
    #[test]
    fn the_sign_says_which_side() {
        use Hears::{Lost, NothingYet, OnlyZeros, Sound};
        for (me, them, says) in [
            (Sound, Sound, ""),
            (NothingYet, NothingYet, CANNOT_HEAR_THEM),
            (Lost, Sound, "I can't hear you"),
            (OnlyZeros, Sound, "I can't hear you"),
            (Lost, Lost, "I can't hear you. I can't hear the others"),
        ] {
            let sides = [(Side::Me, me), (Side::Them, them)];
            assert_eq!(cannot_hear(&sides, false), says);
            // Its question is still open: no side is called broken.
            assert_eq!(cannot_hear(&sides, true), MACOS_ASKS);
        }
        let room = |hears| cannot_hear(&[(Side::Room, hears)], false);
        assert_eq!(room(NothingYet), "");
        assert_eq!(room(OnlyZeros), "I can't hear the room");
    }

    /// AC-21: for every setting, the card says who gets the text.
    #[test]
    fn the_card_says_who_reads() {
        for (cleanup, models, notes_setting, says) in [
            (
                Cloud,
                "",
                true,
                "After the call, the full text goes to Groq, which writes the notes.",
            ),
            (
                Cloud,
                "",
                false,
                "The full text goes to Groq only if you ask for the notes.",
            ),
            (
                Cloud,
                HAIKU,
                true,
                "After the call, the full text goes to Anthropic, which writes the notes.",
            ),
            (
                Cloud,
                LOCAL,
                true,
                "After the call, the full text goes to a server on this Mac, which writes the notes.",
            ),
            (
                ThisMac,
                LOCAL,
                true,
                "After the call, the full text goes to a server on this Mac, which writes the notes.",
            ),
            (
                ThisMac,
                LOCAL,
                false,
                "The full text goes to a server on this Mac only if you ask for the notes.",
            ),
            (
                ThisMac,
                "",
                true,
                "No server on this Mac is chosen, so nobody writes the notes.",
            ),
            (
                Off,
                "",
                true,
                "No service gets the text unless you press Make notes.",
            ),
        ] {
            let card = card(Lang::En, notes_setting, &config(cleanup, models));
            assert_eq!(card.who_reads(), says, "{cleanup:?} {models}");
        }
    }

    /// AC-21: the rule of who may read, asked with what the store keeps, sends by itself to the
    /// service that the card and the message name, and to nobody when they name none.
    #[test]
    fn what_is_kept_is_what_was_said() {
        for cleanup in [Off, ThisMac, Cloud] {
            for (models, name) in [("", "Groq"), (HAIKU, "Anthropic"), (LOCAL, "on this Mac")] {
                for language in [Lang::Es, Lang::En] {
                    let config = config(cleanup, models);
                    let card = card(language, true, &config);
                    let start = card.starts(0, 0);
                    let at = format!("{cleanup:?} {models} {language:?}");
                    let reads = card.who_reads().contains(name)
                        && !card.who_reads().starts_with("No server");
                    let sent = who_may_read(&start, &config, card.notes_by_themselves());
                    assert_eq!(matches!(sent, MayRead::ByItself(_)), reads, "{at}");
                    assert_eq!(start.named.is_some(), reads, "{at}");
                    // A server on this Mac is kept as that, also when the setting is Cloud.
                    let kept = if reads && models == LOCAL {
                        ThisMac
                    } else {
                        cleanup
                    };
                    assert_eq!(start.cleanup, kept, "{at}");

                    let outside = reads && models != LOCAL;
                    assert_eq!(card.message().contains(name), outside, "{at}");
                }
            }
        }
    }

    /// AC-21, AC-38: with the notes setting off the service is still named and kept, so that the
    /// switch of the meeting can be turned on, but nothing goes to it by itself.
    #[test]
    fn with_the_notes_setting_off_the_service_is_still_named() {
        let config = config(Cloud, "");
        let card = card(Lang::En, false, &config);
        assert!(!card.notes_by_themselves());
        assert!(card.message().contains("An outside service, Groq,"));
        let start = card.starts(0, 0);
        assert!(matches!(
            who_may_read(&start, &config, false),
            MayRead::IfPressed(_)
        ));
        let MayRead::ByItself(task) = who_may_read(&start, &config, true) else {
            panic!("the switch can be turned on")
        };
        assert_eq!(task.provider, "groq");
    }

    /// AC-21: a meeting whose card said that a server on this Mac reads never goes outside, not
    /// even with a press after the notes are moved to an outside service.
    #[test]
    fn said_to_stay_on_this_mac_never_goes_outside() {
        let local = config(Cloud, LOCAL);
        let start = card(Lang::En, true, &local).starts(0, 0);
        assert!(matches!(
            who_may_read(&start, &local, true),
            MayRead::ByItself(_)
        ));
        for by_itself in [true, false] {
            assert_eq!(
                who_may_read(&start, &config(Cloud, ""), by_itself),
                MayRead::NoServerHere
            );
        }
    }

    /// AC-21, AC-38: with the notes setting off the text may never go, and the message says so.
    #[test]
    fn with_the_notes_setting_off_the_message_says_may() {
        for (models, es, en) in [
            (
                "",
                "Un servicio externo, Groq, puede recibir el texto de todo lo que decimos para escribirlas.",
                "An outside service, Groq, may get the text of everything we say to write them.",
            ),
            (
                LOCAL,
                "Un programa en mi Mac puede recibir el texto de todo lo que decimos para escribirlas.",
                "A program on my Mac may get the text of everything we say to write them.",
            ),
        ] {
            let config = config(Cloud, models);
            for (language, says) in [(Lang::Es, es), (Lang::En, en)] {
                let message = card(language, false, &config).message();
                assert!(message.contains(says), "{message}");
            }
        }
    }

    /// AC-21: a service at an address that is not its maker's shows where the text really goes.
    #[test]
    fn another_address_is_shown() {
        let proxy = "[models.meeting_notes]\nprovider = \"groq\"\nmodel = \"m\"\nendpoint = \"https://proxy.example/v1\"\n";
        let not_here = "[models.meeting_notes]\nprovider = \"local\"\nmodel = \"m\"\nendpoint = \"http://localhost:x@far.example/v1\"\n";
        let own = "[models.meeting_notes]\nprovider = \"mine\"\nmodel = \"m\"\n[providers.mine]\nname = \"Local server\"\nprotocol = \"openai-chat\"\nendpoint = \"https://mine.example/v1\"\nroles = [\"cleanup\"]\n";
        for (models, shown) in [
            (proxy, "Groq (proxy.example)"),
            (not_here, "Local server (far.example)"),
            (own, "Local server (mine.example)"),
        ] {
            let card = card(Lang::En, true, &config(Cloud, models));
            assert!(card.who_reads().contains(shown), "{}", card.who_reads());
            assert!(card.message().contains(shown), "{}", card.message());
        }
    }

    /// AC-11: the message in each language, for each of the four things that can happen.
    #[test]
    fn the_message_in_each_language() {
        for (cleanup, models, es, en) in [
            (
                Cloud,
                "",
                "Hola, estoy transcribiendo esta llamada con HyperMe para tomar notas. Un servicio externo, Groq, recibe el texto de todo lo que decimos para escribirlas. Si alguien prefiere que no lo haga, que me lo diga y lo paro.",
                "Hi, I'm transcribing this call with HyperMe to take notes. An outside service, Groq, gets the text of everything we say to write them. If anyone would rather I didn't, tell me and I'll stop.",
            ),
            (
                ThisMac,
                LOCAL,
                "Hola, estoy transcribiendo esta llamada con HyperMe para tomar notas. Un programa en mi Mac recibe el texto de todo lo que decimos para escribirlas. Si alguien prefiere que no lo haga, que me lo diga y lo paro.",
                "Hi, I'm transcribing this call with HyperMe to take notes. A program on my Mac gets the text of everything we say to write them. If anyone would rather I didn't, tell me and I'll stop.",
            ),
            (
                ThisMac,
                "",
                "Hola, estoy transcribiendo esta llamada con HyperMe para tomar notas. Si alguien prefiere que no lo haga, que me lo diga y lo paro.",
                "Hi, I'm transcribing this call with HyperMe to take notes. If anyone would rather I didn't, tell me and I'll stop.",
            ),
            (
                Off,
                "",
                "Hola, estoy transcribiendo esta llamada con HyperMe para tomar notas. Puede que después le pida a un servicio externo que las escriba a partir del texto. Si alguien prefiere que no lo haga, que me lo diga y lo paro.",
                "Hi, I'm transcribing this call with HyperMe to take notes. I may ask an outside service later to write them from the text. If anyone would rather I didn't, tell me and I'll stop.",
            ),
        ] {
            let config = config(cleanup, models);
            assert_eq!(card(Lang::Es, true, &config).message(), es);
            assert_eq!(card(Lang::En, true, &config).message(), en);
        }
    }

    /// AC-11: the card shows the language, and one key changes it, for the message and the
    /// recording too, and nothing else.
    #[test]
    fn the_language_changes_with_one_key() {
        let config = config(Cloud, "");
        let mut card = card(Lang::Es, true, &config);
        assert_eq!(card.language(), "Language: Spanish");
        assert_eq!(card.other_language(), "Change to English");
        assert_eq!(
            card.keys(),
            "↵ Transcribe · ⌘K Change to English · esc Close"
        );
        let before = card.starts(5, 60);
        assert_eq!(before.language, "es-ES");

        card.change_language();
        assert_eq!(card.language(), "Language: English");
        assert_eq!(card.other_language(), "Change to Spanish");
        assert!(card.message().starts_with("Hi, "));
        let after = card.starts(5, 60);
        assert_eq!(after.language, "en-US");
        let language = before.language.clone();
        assert_eq!(NewMeeting { language, ..after }, before);
    }

    /// AC-11 (R-18): the last meeting's language, else the Mac's, else English.
    #[test]
    fn the_language_proposed() {
        for (last, mac, proposed) in [
            (Some("es-ES"), Some("en-GB"), Lang::Es),
            (Some("en-US"), Some("es-ES"), Lang::En),
            (None, Some("es-419"), Lang::Es),
            (None, Some("es_MX"), Lang::Es),
            (None, Some("fr-FR"), Lang::En),
            (Some("fr-FR"), Some("es-ES"), Lang::Es),
            (None, None, Lang::En),
        ] {
            assert_eq!(proposed_language(last, mac), proposed, "{last:?} {mac:?}");
        }
    }

    /// AC-11: the title names the app when it is known, and no call when the user starts by hand.
    #[test]
    fn the_title_names_the_app() {
        let config = config(Off, "");
        let title = |by, app| TranscribeCard::new(by, app, Lang::En, &config).title();
        assert_eq!(
            title(StartedBy::Card, Some("Google Chrome")),
            "In a call in Google Chrome. Transcribe?"
        );
        assert_eq!(title(StartedBy::Card, None), "In a call. Transcribe?");
        assert_eq!(title(StartedBy::Hand, None), "Transcribe?");
    }

    /// AC-6, AC-37: the cards that end a recording say how long is left, never that it is over
    /// while it goes on, and each can be answered with "Keep going" (the notice too: OPEN 3).
    #[test]
    fn the_cards_that_stop_a_recording() {
        let seconds = Duration::from_secs;
        assert_eq!(call_ended(seconds(30)).text, "Call ended. Stopping in 30 s");
        assert_eq!(
            call_ended(Duration::from_millis(200)).text,
            "Call ended. Stopping in 1 s"
        );
        assert_eq!(
            still_there(seconds(30)).text,
            "Still in the meeting? Stopping in 30 s"
        );
        assert_eq!(
            nobody_yet(seconds(180)).text,
            "I haven't heard anyone yet. I'll stop in 3 minutes"
        );
        assert_eq!(
            nobody_yet(seconds(0)).text,
            "I haven't heard anyone yet. I'll stop in 1 minute"
        );
        let both = [Press::StopNow, Press::KeepGoing];
        assert_eq!(call_ended(seconds(30)).buttons, both);
        assert_eq!(still_there(seconds(30)).buttons, both);
        assert_eq!(nobody_yet(seconds(180)).buttons, both);
    }

    /// AC-5: the time on the sign.
    #[test]
    fn the_time_on_the_sign() {
        for (seconds, shown) in [
            (0, "0:00"),
            (67, "1:07"),
            (3599, "59:59"),
            (3723, "1:02:03"),
        ] {
            assert_eq!(elapsed(Duration::from_secs(seconds)), shown);
        }
    }
}
