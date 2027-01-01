//! The dictation hotkey (R-1, R-6, R-8): hold Fn by default, Right Option or a chord, and Esc
//! to cancel. [`Matcher`] turns raw key events into the state machine's events; it is pure, so
//! it is tested on every OS. On macOS, [`macos::HotkeyListener`] feeds it from an event tap.
//!
//! Key codes and flag bits are macOS's (`Events.h` virtual key codes and `CGEventFlags`); a
//! Linux or Windows listener maps its own codes to these before calling the matcher.

#[cfg(target_os = "macos")]
pub mod macos;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use hyperme_core::config::{Hotkey, Modifier};
use hyperme_core::dictation::{Event, OLDEST_STAMP};
use hyperme_core::traits::{Error, ErrorKind};

/// Proof that this process may listen to keys pressed in other apps (T-1 AC-3 of the test-system
/// list): [`macos::HotkeyListener::start`] and [`macos::HeldChord::new`] take one, and its field is private, so only
/// [`ListenPermit::check`] makes it. A test copy of the app started without its keys switch gets
/// none, so no listener of its can take a press meant for the installed app.
#[derive(Debug)]
pub struct ListenPermit(());

impl ListenPermit {
    /// The installed app always listens; any other copy only with its keys switch set to `1`
    /// (`switch`, its value in the environment).
    pub fn check(installed: bool, switch: Option<&std::ffi::OsStr>) -> Option<ListenPermit> {
        (installed || switch == Some(std::ffi::OsStr::new("1"))).then_some(ListenPermit(()))
    }
}

/// Virtual key codes used by the matcher.
pub mod keycode {
    pub const ESCAPE: u16 = 0x35;
    pub const FUNCTION: u16 = 0x3F;
    pub const RIGHT_OPTION: u16 = 0x3D;
}

/// `CGEventFlags` bits used by the matcher.
pub mod flag {
    pub const SHIFT: u64 = 0x0002_0000;
    pub const CONTROL: u64 = 0x0004_0000;
    pub const OPTION: u64 = 0x0008_0000;
    pub const COMMAND: u64 = 0x0010_0000;
    pub const FUNCTION: u64 = 0x0080_0000;
    /// The device-dependent bit for the right Option key (`NX_DEVICERALTKEYMASK`).
    pub const RIGHT_OPTION_DEVICE: u64 = 0x0000_0040;
}

/// What kind of key event arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A modifier went down or up; the flags say which are down now.
    FlagsChanged,
    KeyDown,
    KeyUp,
}

/// One key event from the OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawKey {
    pub kind: Kind,
    pub keycode: u16,
    pub flags: u64,
    /// A key-down repeated because the key is held.
    pub repeat: bool,
}

/// Turns raw key events into `KeyDown`, `KeyUp` and `Esc` for the configured hotkey.
#[derive(Debug, Clone)]
pub struct Matcher {
    target: Target,
    held: bool,
}

#[derive(Debug, Clone)]
enum Target {
    Fn,
    RightOption,
    Chord {
        modifiers: u64,
        needs_fn: bool,
        keycode: u16,
    },
}

/// The modifiers a chord compares; Fn is left out because macOS sets it on arrow and
/// function keys.
const CHORD_MODIFIERS: u64 = flag::SHIFT | flag::CONTROL | flag::OPTION | flag::COMMAND;

impl Matcher {
    /// Fails when a chord names a key this build does not know.
    pub fn new(hotkey: &Hotkey) -> Result<Self, Error> {
        let target = match hotkey {
            Hotkey::Fn => Target::Fn,
            Hotkey::RightOption => Target::RightOption,
            Hotkey::Chord { modifiers, key } => {
                let keycode = keycode_named(key).ok_or_else(|| Error {
                    kind: ErrorKind::Other,
                    message: format!("dictation.hotkey: {key:?} is not a key HyperMe knows"),
                })?;
                let mut mask = 0;
                for modifier in modifiers {
                    mask |= match modifier {
                        Modifier::Cmd => flag::COMMAND,
                        Modifier::Ctrl => flag::CONTROL,
                        Modifier::Option => flag::OPTION,
                        Modifier::Shift => flag::SHIFT,
                        Modifier::Fn => 0,
                    };
                }
                Target::Chord {
                    modifiers: mask,
                    needs_fn: modifiers.contains(&Modifier::Fn),
                    keycode,
                }
            }
        };
        Ok(Matcher {
            target,
            held: false,
        })
    }

    /// The state machine's event for this key event, if any.
    pub fn on(&mut self, key: RawKey) -> Option<Event> {
        // R-6: Esc cancels. It is passed on to the app too; the state machine ignores it when
        // no dictation is running.
        if key.kind == Kind::KeyDown && key.keycode == keycode::ESCAPE && !key.repeat {
            return Some(Event::Esc);
        }
        let down = match &self.target {
            Target::Fn => match key.kind {
                Kind::FlagsChanged if key.keycode == keycode::FUNCTION => {
                    key.flags & flag::FUNCTION != 0
                }
                _ => return None,
            },
            Target::RightOption => match key.kind {
                Kind::FlagsChanged if key.keycode == keycode::RIGHT_OPTION => {
                    key.flags & flag::RIGHT_OPTION_DEVICE != 0
                }
                _ => return None,
            },
            Target::Chord {
                modifiers,
                needs_fn,
                keycode,
            } => {
                let modifiers_held = key.flags & CHORD_MODIFIERS == *modifiers
                    && (!needs_fn || key.flags & flag::FUNCTION != 0);
                match key.kind {
                    Kind::KeyDown if key.keycode == *keycode && !key.repeat && modifiers_held => {
                        true
                    }
                    Kind::KeyUp if key.keycode == *keycode => false,
                    // Letting go of a modifier ends the hold too.
                    Kind::FlagsChanged if self.held && key.flags & modifiers != *modifiers => false,
                    _ => return None,
                }
            }
        };
        match (down, self.held) {
            (true, false) => {
                self.held = true;
                Some(Event::KeyDown)
            }
            (false, true) => {
                self.held = false;
                Some(Event::KeyUp)
            }
            _ => None,
        }
    }

    /// The OS stopped delivering keys for a while (the tap was disabled, for example by secure
    /// input), so a release may have been missed. A dictation in progress is cancelled.
    pub fn reset(&mut self) -> Option<Event> {
        std::mem::take(&mut self.held).then_some(Event::Esc)
    }
}

/// The virtual key code of a chord key name: letters, digits, punctuation, space, return,
/// tab, delete and F1 to F12 on an ANSI layout.
pub fn keycode_named(name: &str) -> Option<u16> {
    const KEYS: &[(&str, u16)] = &[
        ("a", 0x00),
        ("s", 0x01),
        ("d", 0x02),
        ("f", 0x03),
        ("h", 0x04),
        ("g", 0x05),
        ("z", 0x06),
        ("x", 0x07),
        ("c", 0x08),
        ("v", 0x09),
        ("b", 0x0B),
        ("q", 0x0C),
        ("w", 0x0D),
        ("e", 0x0E),
        ("r", 0x0F),
        ("y", 0x10),
        ("t", 0x11),
        ("1", 0x12),
        ("2", 0x13),
        ("3", 0x14),
        ("4", 0x15),
        ("6", 0x16),
        ("5", 0x17),
        ("=", 0x18),
        ("9", 0x19),
        ("7", 0x1A),
        ("-", 0x1B),
        ("8", 0x1C),
        ("0", 0x1D),
        ("]", 0x1E),
        ("o", 0x1F),
        ("u", 0x20),
        ("[", 0x21),
        ("i", 0x22),
        ("p", 0x23),
        ("return", 0x24),
        ("l", 0x25),
        ("j", 0x26),
        ("'", 0x27),
        ("k", 0x28),
        (";", 0x29),
        ("\\", 0x2A),
        (",", 0x2B),
        ("/", 0x2C),
        ("n", 0x2D),
        ("m", 0x2E),
        (".", 0x2F),
        ("tab", 0x30),
        ("space", 0x31),
        ("`", 0x32),
        ("delete", 0x33),
        ("f1", 0x7A),
        ("f2", 0x78),
        ("f3", 0x63),
        ("f4", 0x76),
        ("f5", 0x60),
        ("f6", 0x61),
        ("f7", 0x62),
        ("f8", 0x64),
        ("f9", 0x65),
        ("f10", 0x6D),
        ("f11", 0x67),
        ("f12", 0x6F),
    ];
    KEYS.iter().find(|(n, _)| *n == name).map(|(_, code)| *code)
}

/// The key code and modifiers macOS's `RegisterEventHotKey` takes for `hotkey` (#1493), in Carbon's
/// own modifier bits (`Events.h`). `None` for what it cannot hold: Fn, Right Option alone, a chord
/// with Fn, or a key this build does not know.
pub fn system_chord(hotkey: &Hotkey) -> Option<(u32, u32)> {
    let Hotkey::Chord { modifiers, key } = hotkey else {
        return None;
    };
    let mut mask = 0;
    for modifier in modifiers {
        mask |= match modifier {
            Modifier::Cmd => 1 << 8,
            Modifier::Shift => 1 << 9,
            Modifier::Option => 1 << 11,
            Modifier::Ctrl => 1 << 12,
            Modifier::Fn => return None,
        };
    }
    Some((keycode_named(key)?.into(), mask))
}

/// macOS's report of a press of the chord it holds back ([`macos::HeldChord`], #1493).
#[derive(Debug, Clone, Copy)]
pub struct HeldPress {
    /// When the main thread took the report. macOS does not say when the key was pressed: its
    /// event's own time is this one too, however late the main thread is (measured on 26 December
    /// 2026, macOS 26.7.3).
    pub at: Instant,
    /// Whether secure input was on then, as it is while a password field has the cursor.
    pub secure: bool,
}

/// Makes one press of a held chord count once (#1493). The listener and macOS both tell of every
/// press they see, so neither being silent makes the shortcut dead, and the second report of a
/// press is dropped. They are matched one to one, so two quick presses stay two.
///
/// The listener has a thread of its own and tells at once; macOS tells on the main thread, which
/// may be busy. So a press the listener told of waits a long time for macOS's report. It may never
/// come (Fn was held too, or another app holds the chord alone). The two limits keep such a press
/// from taking the report of a later one the listener cannot hear, except within them: that later
/// press is then lost once, and the next one counts.
#[derive(Debug, Default)]
pub struct Presses {
    /// Presses the listener told of and macOS has not, oldest first.
    heard: VecDeque<Instant>,
    /// Presses macOS told of and the listener has not, oldest first.
    held: VecDeque<Instant>,
}

impl Presses {
    /// How long after macOS's report the listener may still tell of the same press: two threads
    /// that were told at the same time.
    const LISTENER_LATE: Duration = Duration::from_millis(200);
    /// How long a press waits for macOS's report: longer than a main thread is normally
    /// busy.
    const MACOS_LATE: Duration = Duration::from_secs(60);
    /// The same when the report comes with secure input on: the listener hears nothing then, so
    /// the report is most likely of a press of its own. The one press this counts twice is made in a
    /// text field and reported over a second late, when a password field has taken the cursor.
    const MACOS_LATE_SECURE: Duration = Duration::from_secs(1);
    /// How many presses wait at most: where macOS holds nothing, none is ever matched.
    const KEPT: usize = 16;

    /// The listener told of a press now, at `at`. Whether it is the first report of it.
    pub fn heard(&mut self, at: Instant) -> bool {
        Self::first(&mut self.held, &mut self.heard, at, Self::LISTENER_LATE)
    }

    /// macOS told of a press. Whether it is the first report of it.
    pub fn held(&mut self, press: HeldPress) -> bool {
        let late = if press.secure {
            Self::MACOS_LATE_SECURE
        } else {
            Self::MACOS_LATE
        };
        Self::first(&mut self.heard, &mut self.held, press.at, late)
    }

    /// Takes the press reported at `at` from those the `other` reporter told of up to `late`
    /// before, or adds it to `own`. The newest is taken, so one that will never be matched is left
    /// to grow old.
    fn first(
        other: &mut VecDeque<Instant>,
        own: &mut VecDeque<Instant>,
        at: Instant,
        late: Duration,
    ) -> bool {
        other.retain(|&told| at.saturating_duration_since(told) <= late);
        if other.pop_back().is_some() {
            return false;
        }
        if own.len() == Self::KEPT {
            own.pop_front();
        }
        own.push_back(at);
        true
    }
}

/// Sends `event`, and after a key-down, when its key was pressed (#1224 AC-10): `stamped`, the
/// event's own time, read only once the key-down is on its way, so it adds nothing before the
/// microphone starts. A key-up goes with its own time (spec 25, R-5), or now without one to believe,
/// in the same event, so that neither can be lost without the other.
pub fn deliver(
    event: Event,
    stamped: impl FnOnce() -> Option<Instant>,
    mut send: impl FnMut(Event),
) {
    match event {
        Event::KeyDown => {
            send(event);
            if let Some(at) = stamped() {
                send(Event::PressedAt(at));
            }
        }
        Event::KeyUp => {
            let at = stamped().filter(|at| at.elapsed() < OLDEST_STAMP);
            send(Event::KeyUpAt(at.unwrap_or_else(Instant::now)));
        }
        other => send(other),
    }
}

/// The moment of an event the system stamped `stamp`, in nanoseconds on the clock that reads
/// `now_ns` at `now`. `None` without a stamp (0) or for one still to come: no time rather than a
/// wrong one.
pub fn pressed_at(stamp: u64, now_ns: u64, now: Instant) -> Option<Instant> {
    if stamp == 0 {
        return None;
    }
    now.checked_sub(Duration::from_nanos(now_ns.checked_sub(stamp)?))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// #1224 AC-10: the key-down is sent before the press time is even read; a press
    /// with no stamp sends nothing more.
    #[test]
    fn the_key_down_never_waits_for_its_press_time() {
        let at = Instant::now();
        let sent = RefCell::new(Vec::new());
        let read = || {
            assert_eq!(*sent.borrow(), [Event::KeyDown], "read before the key-down");
            Some(at)
        };
        deliver(Event::KeyDown, read, |e| sent.borrow_mut().push(e));
        assert_eq!(*sent.borrow(), [Event::KeyDown, Event::PressedAt(at)]);

        sent.borrow_mut().clear();
        deliver(Event::KeyDown, || None, |e| sent.borrow_mut().push(e));
        assert_eq!(*sent.borrow(), [Event::KeyDown]);
    }

    /// Spec 25, R-5: a key-up carries its own stamp, however late it is read; one with no stamp, or
    /// with one on another clock, carries when it was read, which can only make the hold longer.
    #[test]
    fn a_key_up_carries_when_the_key_went_up() {
        let read = Instant::now();
        let ago = |ms| read.checked_sub(Duration::from_millis(ms)).unwrap();
        for (stamp, believed) in [
            (Some(ago(400)), true),
            (Some(ago(6_000)), false),
            (None, false),
        ] {
            let mut sent = Vec::new();
            deliver(Event::KeyUp, || stamp, |e| sent.push(e));
            let [Event::KeyUpAt(up)] = sent[..] else {
                panic!("{sent:?}");
            };
            assert_eq!(Some(up) == stamp, believed, "{stamp:?}");
            assert!(believed || up >= read, "{stamp:?}");
        }
    }

    /// #1224 AC-10: a stamp 43 ms old is 43 ms before now; no stamp or a later one is no time.
    #[test]
    fn a_press_is_placed_by_its_stamp() {
        let now = Instant::now();
        let at = pressed_at(957_000_000, 1_000_000_000, now).unwrap();
        assert_eq!(now - at, Duration::from_millis(43));
        assert_eq!(pressed_at(0, 1_000_000_000, now), None);
        assert_eq!(pressed_at(1_000_000_001, 1_000_000_000, now), None);
    }
}
