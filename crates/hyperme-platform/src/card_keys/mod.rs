//! Card keys: a card from the pill takes ↵, Esc and its shortcuts while it appears, without ever
//! taking focus (docs/UX.md, rule 2). Decided by the owner on 29 November 2026, "Keys until you
//! type": the card holds its keys when it appears; the moment the user types anything else in
//! their app, it lets go of them and is confirmed by click, so a stray ↵ mid-typing cannot fire a
//! card.
//!
//! [`KeyGate`] is the rule, tested here on every platform. [`CardKeyTap`] is what holds the keys:
//! on macOS an active Quartz event tap that exists only while a card holds its keys (no tap at
//! idle, so no cost), swallows only the card's declared keys and passes everything else. Linux
//! and Windows follow behind the same trait. [`CardKeys`] decides when to hold: never while
//! secure input is on, never for a card that takes no keys, and click-only when the tap cannot
//! be made.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "macos")]
pub mod macos;

/// A card that appears this soon after the user's last key-down starts already released: they
/// are typing, so the card must not catch their next ↵. Half a second is longer than the gap
/// between keys of a typist at 30 words a minute, and shorter than the pause before reading a
/// card that just rose.
pub const TYPING_GRACE: Duration = Duration::from_millis(500);

/// When the user last pressed a key anywhere, in Unix ms; 0 for never. The hotkey listener,
/// which sees every key-down, writes it.
static LAST_KEY_DOWN_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The key `code` went down somewhere: the hotkey listener calls this for every key-down. The
/// repeats of a held digit are no typing: a digit answers a card, and the next one may rise with it
/// still down (spec 1291, review of slice 4).
pub fn note_key_down(code: u16, repeat: bool) {
    if repeat && (code == code::ZERO || code::DIGITS.contains(&code)) {
        return;
    }
    LAST_KEY_DOWN_MS.store(now_ms(), Ordering::Relaxed);
}

/// The last key-down went to HyperMe's own panel (the quick sheet's ask box, spec 391), not to
/// the app in front: it is no reason for keys to start released (review of PR 461).
pub fn forget_typing() {
    LAST_KEY_DOWN_MS.store(0, Ordering::Relaxed);
}

/// The user pressed a key within [`TYPING_GRACE`]: a card that appears now starts released.
pub fn typing_now() -> bool {
    typing_at(LAST_KEY_DOWN_MS.load(Ordering::Relaxed), now_ms())
}

fn typing_at(last_ms: u64, now_ms: u64) -> bool {
    last_ms != 0 && now_ms.saturating_sub(last_ms) < TYPING_GRACE.as_millis() as u64
}

/// The value HyperMe puts in the source user data of every key event it posts itself (the
/// paste's ⌘V, the copy's ⌘C): "HyperMe" in ASCII. The taps pass such an event untouched; it is
/// never the user typing (spec 1049, 5.4).
pub const OWN_KEY_TAG: i64 = 0x0048_7970_6572_4D65;

/// An event's source user data says HyperMe posted it.
pub fn is_ours(user_data: i64) -> bool {
    user_data == OWN_KEY_TAG
}

/// A key a card can declare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardKey {
    /// ↵ (or the keypad's Enter): the main action.
    Return,
    /// ⌘↵: the second action.
    CmdReturn,
    /// ⇧↵: a row's ⋯ menu in the native quick panel (spec 1049, 5.6).
    ShiftReturn,
    /// Esc: close.
    Escape,
    /// ⌘K: more actions.
    CmdK,
    /// ⌘O: open in Home.
    CmdO,
    /// ⌘R: regenerate.
    CmdR,
    /// ⌘Z: undo.
    CmdZ,
    /// 0 to 9: pick a choice.
    Digit(u8),
    /// ↑ and ↓: the quick sheet's rows (spec 391, R-25).
    Up,
    Down,
    /// ⌘↑: open the quick sheet's place in HyperMe.
    CmdUp,
    /// ⌘1 to ⌘9: the quick sheet's tabs (it declares ⌘1 to ⌘4).
    CmdDigit(u8),
    /// No key: a mouse button went down, on the card or anywhere else. The card is told and the
    /// click goes where it was going (specs/1291-alerts, R-24).
    Click,
}

impl CardKey {
    /// ↑ and ↓ move on with each auto-repeat while held; every other key acts once per press.
    fn repeats(self) -> bool {
        matches!(self, CardKey::Up | CardKey::Down)
    }
}

/// macOS virtual key codes (HIToolbox `Events.h`), the codes the taps report on every layout
/// for these physical keys.
mod code {
    pub const RETURN: u16 = 36;
    pub const KEYPAD_ENTER: u16 = 76;
    pub const ESCAPE: u16 = 53;
    pub const K: u16 = 40;
    pub const O: u16 = 31;
    pub const R: u16 = 15;
    pub const Z: u16 = 6;
    pub const UP: u16 = 126;
    pub const DOWN: u16 = 125;
    pub const ZERO: u16 = 29;
    /// 1 to 9 on the main row, in order.
    pub const DIGITS: [u16; 9] = [18, 19, 20, 21, 23, 22, 26, 28, 25];
}

/// The modifiers held with a key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub command: bool,
    /// Shift: only ⇧↵ is a declared key with it; any other key with Shift is typing.
    pub shift: bool,
    /// Option or Control: none of the declared keys uses them, so a key with one is typing.
    pub other: bool,
}

/// One keyboard event as the tap sees it. Modifier changes alone are not events here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyIn {
    Down {
        code: u16,
        modifiers: Modifiers,
        /// An auto-repeat of a key held down.
        repeat: bool,
    },
    Up {
        code: u16,
    },
    /// A key HyperMe posted itself ([`OWN_KEY_TAG`]): it passes and never lets go.
    Ours,
    /// A mouse button went down: seen only while the card declares [`CardKey::Click`].
    Click,
}

/// What to do with one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Swallow it and run the card's action for this key.
    Take(CardKey),
    /// Let it through, and run the card's action for it: a click.
    Tell(CardKey),
    /// Swallow it, no action: the repeat or release of a key the card took.
    Swallow,
    /// Let it through to the app in front.
    Pass,
    /// Let it through, and let go of the keys: the user is typing (the card says to click).
    Release,
}

/// Which declared key `code` with `modifiers` is, if any.
fn card_key(code: u16, modifiers: Modifiers) -> Option<CardKey> {
    if modifiers.other {
        return None;
    }
    if modifiers.shift {
        return matches!(
            (code, modifiers.command),
            (code::RETURN | code::KEYPAD_ENTER, false)
        )
        .then_some(CardKey::ShiftReturn);
    }
    let key = match (code, modifiers.command) {
        (code::RETURN | code::KEYPAD_ENTER, false) => CardKey::Return,
        (code::RETURN | code::KEYPAD_ENTER, true) => CardKey::CmdReturn,
        (code::ESCAPE, false) => CardKey::Escape,
        (code::K, true) => CardKey::CmdK,
        (code::O, true) => CardKey::CmdO,
        (code::R, true) => CardKey::CmdR,
        (code::Z, true) => CardKey::CmdZ,
        (code::UP, false) => CardKey::Up,
        (code::DOWN, false) => CardKey::Down,
        (code::UP, true) => CardKey::CmdUp,
        (code::ZERO, false) => CardKey::Digit(0),
        (code, command) => {
            let n = code::DIGITS.iter().position(|&d| d == code)? as u8 + 1;
            if command {
                CardKey::CmdDigit(n)
            } else {
                CardKey::Digit(n)
            }
        }
    };
    Some(key)
}

/// The rule for one card, from the moment it appears.
#[derive(Debug, Clone)]
pub struct KeyGate {
    keys: Vec<CardKey>,
    /// A declared key taken only while its flag is set, read at each key-down (the native
    /// panel's ⇧↵, only with a mail row selected). Unset, it is typing like any other key.
    only_while: Option<(CardKey, &'static AtomicBool)>,
    /// Keys pressed since the card appeared: a key already down before (an Enter still
    /// repeating) never counts.
    down: HashSet<u16>,
    released: bool,
}

impl KeyGate {
    /// A gate for a card that declares `keys`. `typing` is a key-down within [`TYPING_GRACE`]
    /// before the card appeared: then it starts released.
    pub fn new(keys: &[CardKey], typing: bool) -> KeyGate {
        KeyGate {
            keys: keys.to_vec(),
            only_while: None,
            down: HashSet::new(),
            released: typing || keys.is_empty(),
        }
    }

    /// Takes `key` only while `flag` is set, read when the key goes down; with the flag unset
    /// the key reaches the app in front as typed and, as any key the card does not take, lets
    /// go of the keys (the typing rule).
    pub fn only_while(mut self, key: CardKey, flag: &'static AtomicBool) -> KeyGate {
        self.only_while = Some((key, flag));
        self
    }

    fn wanted(&self, key: CardKey) -> bool {
        self.keys.contains(&key)
            && self
                .only_while
                .is_none_or(|(k, flag)| k != key || flag.load(Ordering::SeqCst))
    }

    /// The card wants to hear of clicks, so the tap must see them.
    pub fn hears_clicks(&self) -> bool {
        self.keys.contains(&CardKey::Click)
    }

    pub fn released(&self) -> bool {
        self.released
    }

    /// Lets go of the keys: the card closed, the user switched apps, or secure input came on.
    /// The releases of keys already taken are still swallowed (see [`pending_ups`]).
    ///
    /// [`pending_ups`]: KeyGate::pending_ups
    pub fn release(&mut self) {
        self.released = true;
    }

    /// A key the gate counted as taken that the card did not take after all: its release is
    /// the app's.
    pub fn forget(&mut self, code: u16) {
        self.down.remove(&code);
    }

    /// Keys the card took whose release has not come yet: the tap stays (briefly) to swallow
    /// them, so the app in front never sees a key-up without its key-down.
    pub fn pending_ups(&self) -> bool {
        !self.down.is_empty()
    }

    pub fn on(&mut self, event: KeyIn) -> Verdict {
        match event {
            KeyIn::Ours => return Verdict::Pass,
            KeyIn::Click => {
                return if !self.released && self.hears_clicks() {
                    Verdict::Tell(CardKey::Click)
                } else {
                    Verdict::Pass
                };
            }
            // The release of a key the card took is swallowed whenever it comes.
            KeyIn::Up { code } => {
                return if self.down.remove(&code) {
                    Verdict::Swallow
                } else {
                    Verdict::Pass
                };
            }
            // So are its repeats, until it comes up (review of PR 1143).
            KeyIn::Down {
                code, repeat: true, ..
            } if self.released && self.down.contains(&code) => return Verdict::Swallow,
            KeyIn::Down { .. } => {}
        }
        if self.released {
            return Verdict::Pass;
        }
        match event {
            KeyIn::Down {
                code,
                modifiers,
                repeat,
            } => {
                let declared = card_key(code, modifiers).filter(|k| self.wanted(*k));
                match (declared, repeat) {
                    // The repeat of an arrow the sheet took moves on (spec 391, R-25).
                    (Some(key), true) if self.down.contains(&code) && key.repeats() => {
                        Verdict::Take(key)
                    }
                    // The repeat of a key the card took.
                    (Some(_), true) if self.down.contains(&code) => Verdict::Swallow,
                    // A declared key held since before the card: not the user's answer.
                    (Some(_), true) => Verdict::Pass,
                    (Some(key), false) => {
                        self.down.insert(code);
                        Verdict::Take(key)
                    }
                    // Anything else is typing in their app: let go.
                    (None, _) => {
                        self.released = true;
                        Verdict::Release
                    }
                }
            }
            KeyIn::Up { .. } | KeyIn::Ours | KeyIn::Click => Verdict::Pass,
        }
    }
}

/// Watches what the keys were held for, while a card holds them: the app in front when the card
/// appeared, and secure input off (review of PR 334). Either changing lets go of the keys.
#[derive(Debug, Clone, Copy)]
pub struct Watch {
    front: Option<i32>,
}

impl Watch {
    /// `front` is the frontmost app's process id when the card appeared.
    pub fn new(front: Option<i32>) -> Watch {
        Watch { front }
    }

    /// The card should let go: secure input came on, or another app came to the front.
    pub fn lost(&self, secure: bool, front: Option<i32>) -> bool {
        secure || front != self.front
    }
}

/// What a held card hears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardEvent {
    /// A declared key, swallowed.
    Key(CardKey),
    /// The user typed something else: the keys are let go; the card says "click to confirm".
    Released,
    /// The system stopped the tap (a slow callback, secure input): the card falls back to
    /// clicks and says so.
    Lost,
}

/// Where a held card's events go. Called on the tap's thread: it must return at once.
pub type Sink = Arc<dyn Fn(CardEvent) + Send + Sync>;

/// While this lives, the keys are held; dropping it removes the tap.
pub trait Held: Send {}

/// What can hold a card's keys: the macOS event tap, or a test's fake.
pub trait CardKeyTap: Send + Sync {
    /// Holds `keys` behind `gate` until the gate releases them or the handle is dropped. Fails
    /// when the tap cannot be made (no Accessibility permission).
    fn hold(&self, gate: KeyGate, sink: Sink) -> Result<Box<dyn Held>, String>;
}

/// What the card shows about its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysState {
    /// The card answers to its keys.
    Held,
    /// Confirm by click: the user typed, or the card appeared while they were typing.
    Click,
    /// Keys cannot be held (no Accessibility, or the system stopped the tap): click only.
    Unavailable,
}

/// Decides when a card holds its keys, and holds them through a [`CardKeyTap`].
pub struct CardKeys<T> {
    tap: T,
    held: Option<Box<dyn Held>>,
    /// Counts the cards shown: an event from an earlier card's tap is ignored.
    serial: u64,
}

impl<T> std::fmt::Debug for CardKeys<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardKeys")
            .field("holding", &self.held.is_some())
            .finish_non_exhaustive()
    }
}

impl<T: CardKeyTap> CardKeys<T> {
    pub fn new(tap: T) -> Self {
        CardKeys {
            tap,
            held: None,
            serial: 0,
        }
    }

    /// The serial the next card shown will have: the app's sink carries it with each event.
    pub fn next_serial(&self) -> u64 {
        self.serial + 1
    }

    /// An event with `serial` is from the card on screen, not from one it replaced.
    pub fn is_current(&self, serial: u64) -> bool {
        serial == self.serial
    }

    /// A card appeared that declares `keys`. `typing`: a key-down within [`TYPING_GRACE`];
    /// `secure`: secure input is on (a password field), when keys are never held.
    pub fn card_shown(
        &mut self,
        keys: &[CardKey],
        typing: bool,
        secure: bool,
        sink: Sink,
    ) -> KeysState {
        self.card_shown_when(keys, None, typing, secure, sink)
    }

    /// [`CardKeys::card_shown`], with one of `keys` taken only while its flag is set
    /// ([`KeyGate::only_while`]).
    pub fn card_shown_when(
        &mut self,
        keys: &[CardKey],
        only_while: Option<(CardKey, &'static AtomicBool)>,
        typing: bool,
        secure: bool,
        sink: Sink,
    ) -> KeysState {
        self.held = None;
        self.serial += 1;
        if keys.is_empty() {
            return KeysState::Click;
        }
        if secure {
            return KeysState::Unavailable;
        }
        let mut gate = KeyGate::new(keys, typing);
        if let Some((key, flag)) = only_while {
            gate = gate.only_while(key, flag);
        }
        if gate.released() {
            return KeysState::Click;
        }
        match self.tap.hold(gate, sink) {
            Ok(held) => {
                self.held = Some(held);
                KeysState::Held
            }
            Err(_) => KeysState::Unavailable,
        }
    }

    /// The keys were let go or lost: remove the tap.
    pub fn let_go(&mut self) {
        self.held = None;
    }

    /// The card went away: remove the tap.
    pub fn card_gone(&mut self) {
        self.held = None;
    }

    /// A tap is in place now.
    pub fn holding(&self) -> bool {
        self.held.is_some()
    }
}

/// The card on screen and the keys it holds, together, so a card can never leave its tap
/// behind: replacing or clearing the card drops the tap (second review of PR 334).
pub struct CardSlot<C, T> {
    card: Option<C>,
    keys: CardKeys<T>,
}

impl<C, T> std::fmt::Debug for CardSlot<C, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardSlot")
            .field("card", &self.card.is_some())
            .field("keys", &self.keys)
            .finish()
    }
}

impl<C, T: CardKeyTap> CardSlot<C, T> {
    pub fn new(tap: T) -> Self {
        CardSlot {
            card: None,
            keys: CardKeys::new(tap),
        }
    }

    pub fn card(&self) -> Option<&C> {
        self.card.as_ref()
    }

    /// A card on screen in place of any other: the other's tap goes with it. An update of the
    /// same card keeps its tap (`keep_keys`). Another card makes every earlier serial stale at
    /// once, before it holds keys of its own (#545).
    pub fn show(&mut self, card: C, keep_keys: bool) {
        if !keep_keys {
            self.keys.card_gone();
            self.keys.serial += 1;
        }
        self.card = Some(card);
    }

    /// No card on screen any more (a pill state, the bead, or nothing): its tap goes too.
    pub fn clear(&mut self) -> Option<C> {
        self.keys.card_gone();
        self.card.take()
    }

    /// The keys of the card on screen.
    pub fn keys(&mut self) -> &mut CardKeys<T> {
        &mut self.keys
    }

    /// Holds the keys of the card on screen now, read under this same borrow (#581): a copy of a
    /// card taken before this call may have been replaced, and its keys would answer the card
    /// that replaced it. `keys_of` gives a card's keys; `typing` and `secure` are asked only when
    /// there are keys to hold; `sink` is made for the serial the held card's events carry.
    /// `None` when the card on screen holds no keys, or there is none: any tap goes.
    pub fn hold_keys(
        &mut self,
        keys_of: impl FnOnce(&C) -> Vec<CardKey>,
        typing: impl FnOnce() -> bool,
        secure: impl FnOnce() -> bool,
        sink: impl FnOnce(u64) -> Sink,
    ) -> Option<KeysState> {
        let keys = self.card.as_ref().map(keys_of).unwrap_or_default();
        if keys.is_empty() {
            self.keys.card_gone();
            return None;
        }
        let sink = sink(self.keys.next_serial());
        Some(self.keys.card_shown(&keys, typing(), secure(), sink))
    }

    /// An event with `serial` is from the card on screen; with no card, none is.
    pub fn is_current(&self, serial: u64) -> bool {
        self.card.is_some() && self.keys.is_current(serial)
    }

    /// An answer may act on the card on screen: a key's (`Some`, its card's serial) only while
    /// that card is still the one on screen (#545); a click from the page (`None`) always.
    pub fn answers(&self, serial: Option<u64>) -> bool {
        serial.is_none_or(|serial| self.is_current(serial))
    }
}

#[cfg(test)]
mod tests {
    /// Spec 391, AC-10 (review of PR 461): a key typed into HyperMe's own ask box, then
    /// forgotten, leaves the next card's keys held.
    #[test]
    fn a_forgotten_key_is_not_typing() {
        super::note_key_down(code::K, false);
        assert!(super::typing_now());
        super::forget_typing();
        assert!(!super::typing_now());
        // Specs/1291-alerts AC-20 (review of slice 4): nor are the repeats of the digit that
        // answered the card before; a new press of one is, and so is any other key held.
        super::note_key_down(code::DIGITS[1], true);
        super::note_key_down(code::ZERO, true);
        assert!(!super::typing_now());
        for (code, repeat) in [(code::DIGITS[1], false), (code::K, true)] {
            super::note_key_down(code, repeat);
            assert!(super::typing_now());
            super::forget_typing();
        }
    }

    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    const NONE: Modifiers = Modifiers {
        command: false,
        shift: false,
        other: false,
    };
    const CMD: Modifiers = Modifiers {
        command: true,
        shift: false,
        other: false,
    };
    const SHIFT: Modifiers = Modifiers {
        command: false,
        shift: true,
        other: false,
    };

    fn down(code: u16, modifiers: Modifiers) -> KeyIn {
        KeyIn::Down {
            code,
            modifiers,
            repeat: false,
        }
    }

    fn repeat(code: u16) -> KeyIn {
        KeyIn::Down {
            code,
            modifiers: NONE,
            repeat: true,
        }
    }

    const ANSWER: [CardKey; 4] = [
        CardKey::Return,
        CardKey::CmdReturn,
        CardKey::Escape,
        CardKey::CmdO,
    ];

    /// The card takes its declared keys and swallows their release; ⌘↵ is not ↵.
    #[test]
    fn declared_keys_are_taken_and_swallowed() {
        let mut gate = KeyGate::new(&ANSWER, false);
        assert_eq!(
            gate.on(down(code::RETURN, NONE)),
            Verdict::Take(CardKey::Return)
        );
        assert_eq!(gate.on(repeat(code::RETURN)), Verdict::Swallow);
        assert_eq!(gate.on(KeyIn::Up { code: code::RETURN }), Verdict::Swallow);
        assert_eq!(
            gate.on(down(code::RETURN, CMD)),
            Verdict::Take(CardKey::CmdReturn)
        );
        assert_eq!(
            gate.on(down(code::KEYPAD_ENTER, NONE)),
            Verdict::Take(CardKey::Return)
        );
        assert_eq!(gate.on(down(code::O, CMD)), Verdict::Take(CardKey::CmdO));
        assert_eq!(
            gate.on(down(code::ESCAPE, NONE)),
            Verdict::Take(CardKey::Escape)
        );
        assert!(!gate.released());
    }

    /// Owner, 29 November 2026: any other key-down lets go of the keys, and from then on ↵
    /// reaches the app in front.
    #[test]
    fn typing_anything_else_lets_go() {
        let mut gate = KeyGate::new(&ANSWER, false);
        assert_eq!(gate.on(down(0, NONE)), Verdict::Release); // "a"
        assert!(gate.released());
        assert_eq!(gate.on(down(code::RETURN, NONE)), Verdict::Pass);
        // A key the card did not declare counts as typing, and so does ↵ with Shift.
        let mut gate = KeyGate::new(&ANSWER, false);
        assert_eq!(gate.on(down(code::K, CMD)), Verdict::Release);
        let mut gate = KeyGate::new(&ANSWER, false);
        assert_eq!(gate.on(down(code::RETURN, SHIFT)), Verdict::Release);
        // Option or Control with ↵ is typing too.
        let mut gate = KeyGate::new(&ANSWER, false);
        let option = Modifiers {
            command: false,
            shift: false,
            other: true,
        };
        assert_eq!(gate.on(down(code::RETURN, option)), Verdict::Release);
    }

    /// Spec 1049 5.6 (Q-5): ⇧↵ is its own key, taken only where declared (the native panel's
    /// mail row opens its ⋯ menu); ⇧⌘↵ and ⇧ with any other key stay typing.
    #[test]
    fn shift_return_is_taken_only_where_declared() {
        let panel = [CardKey::Return, CardKey::ShiftReturn, CardKey::Escape];
        let mut gate = KeyGate::new(&panel, false);
        assert_eq!(
            gate.on(down(code::RETURN, SHIFT)),
            Verdict::Take(CardKey::ShiftReturn)
        );
        assert_eq!(
            gate.on(down(code::KEYPAD_ENTER, SHIFT)),
            Verdict::Take(CardKey::ShiftReturn)
        );
        assert_eq!(
            gate.on(down(code::RETURN, NONE)),
            Verdict::Take(CardKey::Return)
        );
        let both = Modifiers {
            command: true,
            shift: true,
            other: false,
        };
        let mut gate = KeyGate::new(&panel, false);
        assert_eq!(gate.on(down(code::RETURN, both)), Verdict::Release);
        let mut gate = KeyGate::new(&panel, false);
        assert_eq!(gate.on(down(code::ESCAPE, SHIFT)), Verdict::Release);
    }

    /// Spec 1049 5.6 (coordinator, 19 December 2026): the native panel's ⇧↵ is taken only while
    /// its flag says a mail row is selected, read at each key-down. Otherwise it reaches the app
    /// in front as typed and, as any key the panel does not take, lets go of the keys: the
    /// typing rule, so a ⇧↵ typed into a chat app never leaves a later ↵ to the panel.
    #[test]
    fn shift_return_only_while_its_flag_is_set() {
        static MAIL: AtomicBool = AtomicBool::new(false);
        let panel = [CardKey::Return, CardKey::ShiftReturn, CardKey::Escape];
        let gate = || KeyGate::new(&panel, false).only_while(CardKey::ShiftReturn, &MAIL);
        let mut off = gate();
        assert_eq!(off.on(down(code::RETURN, SHIFT)), Verdict::Release);
        assert!(off.released());
        assert!(!off.pending_ups(), "its release is the app's too");
        let mut on = gate();
        MAIL.store(true, Ordering::SeqCst);
        assert_eq!(
            on.on(down(code::RETURN, SHIFT)),
            Verdict::Take(CardKey::ShiftReturn)
        );
        // Read at each key: the flag turning off lets the next ⇧↵ through.
        MAIL.store(false, Ordering::SeqCst);
        assert_eq!(on.on(KeyIn::Up { code: code::RETURN }), Verdict::Swallow);
        assert_eq!(on.on(down(code::RETURN, SHIFT)), Verdict::Release);
        // Other keys are untouched by the flag.
        let mut other = gate();
        assert_eq!(
            other.on(down(code::RETURN, NONE)),
            Verdict::Take(CardKey::Return)
        );
    }

    /// A key held down before the card appeared, such as an Enter still repeating, does not
    /// count, and its release passes through.
    #[test]
    fn a_key_held_before_the_card_does_not_count() {
        let mut gate = KeyGate::new(&ANSWER, false);
        assert_eq!(gate.on(repeat(code::RETURN)), Verdict::Pass);
        assert_eq!(gate.on(KeyIn::Up { code: code::RETURN }), Verdict::Pass);
        assert!(!gate.released());
        assert_eq!(
            gate.on(down(code::RETURN, NONE)),
            Verdict::Take(CardKey::Return)
        );
    }

    /// Review of PR 334: the release of a key the card took is swallowed even after the card let
    /// go, so the app never sees a key-up without its key-down; other key-ups pass.
    #[test]
    fn key_ups_of_taken_keys_are_swallowed_after_release() {
        let mut gate = KeyGate::new(&ANSWER, false);
        assert_eq!(
            gate.on(down(code::RETURN, NONE)),
            Verdict::Take(CardKey::Return)
        );
        assert!(gate.pending_ups());
        gate.release();
        assert_eq!(gate.on(down(code::RETURN, NONE)), Verdict::Pass);
        assert_eq!(gate.on(KeyIn::Up { code: code::RETURN }), Verdict::Swallow);
        assert!(!gate.pending_ups());
        assert_eq!(gate.on(KeyIn::Up { code: code::RETURN }), Verdict::Pass);
        // After a release by typing, too.
        let mut gate = KeyGate::new(&ANSWER, false);
        gate.on(down(code::ESCAPE, NONE));
        assert_eq!(gate.on(down(0, NONE)), Verdict::Release);
        assert_eq!(gate.on(KeyIn::Up { code: 0 }), Verdict::Pass);
        assert_eq!(gate.on(KeyIn::Up { code: code::ESCAPE }), Verdict::Swallow);
    }

    /// Spec 1049 5.4 and AC-7: the panel's keys are let go only on the first key typed into the
    /// app in front. The ⌘V HyperMe posts itself for ⌘↵ (paste again) carries the tag and
    /// passes without letting go, so Esc still closes the panel after a paste; the same ⌘V
    /// without the tag is the user's typing and lets go.
    #[test]
    fn our_own_paste_keeps_the_keys_held() {
        const V: u16 = 9;
        let panel = [CardKey::Return, CardKey::CmdReturn, CardKey::Escape];
        let mut gate = KeyGate::new(&panel, false);
        assert_eq!(
            gate.on(down(code::RETURN, CMD)),
            Verdict::Take(CardKey::CmdReturn)
        );
        assert!(is_ours(OWN_KEY_TAG));
        assert_eq!(gate.on(KeyIn::Ours), Verdict::Pass);
        assert_eq!(gate.on(KeyIn::Ours), Verdict::Pass);
        assert!(!gate.released());
        assert_eq!(
            gate.on(down(code::ESCAPE, NONE)),
            Verdict::Take(CardKey::Escape)
        );
        // The user's own ⌘V (no tag) is typing.
        assert!(!is_ours(0));
        let mut gate = KeyGate::new(&panel, false);
        assert_eq!(gate.on(down(V, CMD)), Verdict::Release);
        assert!(gate.released());
    }

    /// Review of PR 1143: a key the card took and still held keeps repeating after the keys are
    /// let go; its repeats are swallowed until it comes up, so a held ⌘↵ never reaches the app.
    #[test]
    fn repeats_of_a_taken_key_are_swallowed_after_release() {
        let mut gate = KeyGate::new(&ANSWER, false);
        assert_eq!(
            gate.on(down(code::RETURN, CMD)),
            Verdict::Take(CardKey::CmdReturn)
        );
        gate.release();
        let held = KeyIn::Down {
            code: code::RETURN,
            modifiers: CMD,
            repeat: true,
        };
        assert_eq!(gate.on(held), Verdict::Swallow);
        assert_eq!(gate.on(repeat(code::RETURN)), Verdict::Swallow);
        assert_eq!(gate.on(KeyIn::Up { code: code::RETURN }), Verdict::Swallow);
        // Once up, a later repeat (held before some other card) is the app's.
        assert_eq!(gate.on(repeat(code::RETURN)), Verdict::Pass);
    }

    /// Review of PR 334: secure input coming on, or another app coming to the front, lets go.
    #[test]
    fn secure_input_or_an_app_switch_lets_go() {
        let watch = Watch::new(Some(42));
        assert!(!watch.lost(false, Some(42)));
        assert!(watch.lost(true, Some(42)));
        assert!(watch.lost(false, Some(7)));
        assert!(watch.lost(false, None));
    }

    /// Second review of PR 334: clearing the card (the bead after the linger, a new pill state)
    /// or showing another drops the tap; an update of the same card keeps it; with no card, no
    /// event is current.
    #[test]
    fn the_tap_never_outlives_its_card() {
        let tap = FakeTap::default();
        let live = tap.live.clone();
        let mut slot: CardSlot<&str, FakeTap> = CardSlot::new(tap);
        slot.show("morning", false);
        let serial = slot.keys().next_serial();
        slot.keys().card_shown(&ANSWER, false, false, sink());
        assert_eq!(live.load(Ordering::SeqCst), 1);
        assert!(slot.is_current(serial));
        slot.show("morning, updated", true);
        assert_eq!(live.load(Ordering::SeqCst), 1, "an update keeps the tap");
        assert_eq!(slot.clear(), Some("morning, updated"));
        assert_eq!(
            live.load(Ordering::SeqCst),
            0,
            "clearing the card drops the tap"
        );
        assert!(!slot.is_current(serial));
        slot.show("alert", false);
        slot.keys().card_shown(&ANSWER, false, false, sink());
        slot.show("another alert", false);
        assert_eq!(
            live.load(Ordering::SeqCst),
            0,
            "a new card drops the old tap"
        );
    }

    /// Review of PR 334: an event from a card that another replaced is not the new card's.
    #[test]
    fn events_from_a_replaced_card_are_stale() {
        let mut keys = CardKeys::new(FakeTap::default());
        let first = keys.next_serial();
        keys.card_shown(&ANSWER, false, false, sink());
        assert!(keys.is_current(first));
        let second = keys.next_serial();
        keys.card_shown(&ANSWER, false, false, sink());
        assert!(!keys.is_current(first));
        assert!(keys.is_current(second));
    }

    /// #545: a key read from one card never answers the card that replaced it, even before the
    /// new card holds its own keys; an update of the same card keeps the key's serial.
    #[test]
    fn a_key_never_answers_the_card_that_replaced_its_own() {
        let mut slot: CardSlot<&str, FakeTap> = CardSlot::new(FakeTap::default());
        slot.show("alert", false);
        let alert = slot.keys().next_serial();
        slot.keys().card_shown(&ANSWER, false, false, sink());
        slot.show("alert, updated", true);
        assert!(slot.answers(Some(alert)), "an update is the same card");
        slot.show("command", false);
        assert!(!slot.answers(Some(alert)), "the key's card was replaced");
        slot.keys().card_shown(&ANSWER, false, false, sink());
        assert!(!slot.answers(Some(alert)));
        assert!(slot.answers(None), "a click answers the card on screen");
    }

    /// #581, AC-1: the tap holds the keys of the card on screen when it is made, under the
    /// serial its events carry: a card that replaced the caller's own before the tap was made
    /// is the one whose keys are held. With no card on screen, no tap is made.
    #[test]
    fn the_keys_held_are_the_card_on_screens() {
        let tap = FakeTap::default();
        let (live, held) = (tap.live.clone(), tap.keys.clone());
        let mut slot: CardSlot<&str, FakeTap> = CardSlot::new(tap);
        let keys_of = |card: &&str| match *card {
            "alert" => vec![CardKey::Escape],
            _ => vec![CardKey::Return, CardKey::CmdReturn],
        };
        // The alert's caller goes to hold its keys; a command card rises first.
        slot.show("alert", false);
        slot.show("command", false);
        let mut serial = 0;
        let state = slot.hold_keys(
            keys_of,
            || false,
            || false,
            |s| {
                serial = s;
                sink()
            },
        );
        assert_eq!(state, Some(KeysState::Held));
        assert_eq!(
            *held.lock().unwrap(),
            vec![vec![CardKey::Return, CardKey::CmdReturn]],
            "the command card's keys, not the alert's"
        );
        assert!(slot.is_current(serial), "under the command card's serial");
        slot.clear();
        assert_eq!(
            slot.hold_keys(keys_of, || false, || false, |_| sink()),
            None
        );
        assert_eq!(live.load(Ordering::SeqCst), 0, "no card, no tap");
    }

    /// A card that appears while the user is typing starts released; a card with no keys too.
    #[test]
    fn a_card_shown_mid_typing_starts_released() {
        let mut gate = KeyGate::new(&ANSWER, true);
        assert!(gate.released());
        assert_eq!(gate.on(down(code::RETURN, NONE)), Verdict::Pass);
        assert!(KeyGate::new(&[], false).released());
    }

    /// A key-down less than half a second ago is typing; none, or an older one, is not.
    #[test]
    fn typing_is_a_key_down_in_the_last_half_second() {
        assert!(!typing_at(0, 10_000));
        assert!(typing_at(10_000, 10_499));
        assert!(!typing_at(10_000, 10_500));
    }

    /// Specs/1291-alerts AC-20 (R-24): with the choices of Later open, their digits, 0 among them,
    /// are the card's; a click anywhere is told and passes, and takes nothing away. A digit it does
    /// not offer, ⌘0 or a letter reaches the app, lets go, and so does the next digit.
    #[test]
    fn the_choices_take_their_digits_and_hear_clicks() {
        let open = [CardKey::Digit(0), CardKey::Digit(2), CardKey::Click];
        for other in [
            down(18, NONE),
            down(code::ZERO, CMD),
            down(0, NONE),
            down(code::RETURN, NONE),
        ] {
            let mut gate = KeyGate::new(&open, false);
            assert!(gate.hears_clicks());
            assert_eq!(gate.on(KeyIn::Click), Verdict::Tell(CardKey::Click));
            assert_eq!(
                gate.on(down(code::ZERO, NONE)),
                Verdict::Take(CardKey::Digit(0))
            );
            assert_eq!(gate.on(down(19, NONE)), Verdict::Take(CardKey::Digit(2)));
            assert_eq!(gate.on(other), Verdict::Release, "{other:?}");
            assert_eq!(gate.on(down(19, NONE)), Verdict::Pass);
            assert_eq!(gate.on(KeyIn::Click), Verdict::Pass);
        }
        let mut closed = KeyGate::new(&ANSWER, false);
        assert!(!closed.hears_clicks());
        assert_eq!(closed.on(KeyIn::Click), Verdict::Pass);
        assert_eq!(closed.on(down(code::ZERO, NONE)), Verdict::Release);
    }

    /// Digits pick a choice when the card declares them.
    #[test]
    fn digits_are_choices() {
        let mut gate = KeyGate::new(&[CardKey::Digit(1), CardKey::Digit(2)], false);
        assert_eq!(gate.on(down(19, NONE)), Verdict::Take(CardKey::Digit(2)));
        assert_eq!(gate.on(down(20, NONE)), Verdict::Release);
    }

    /// Spec 391, AC-10 (R-25): the sheet's keys are ↑, ↓, ⌘↑ and ⌘1 to ⌘4 with ↵, ⌘↵, ⌘Z and
    /// Esc. Space and letters are never taken: they release the keys. Holding ↑ or ↓ moves on
    /// with each repeat; a held ↵ still acts once.
    #[test]
    fn sheet_keys_are_arrows_and_command_digits() {
        let sheet = [
            CardKey::Up,
            CardKey::Down,
            CardKey::CmdUp,
            CardKey::CmdDigit(1),
            CardKey::CmdDigit(2),
            CardKey::CmdDigit(3),
            CardKey::CmdDigit(4),
            CardKey::Return,
            CardKey::CmdZ,
            CardKey::Escape,
        ];
        let mut gate = KeyGate::new(&sheet, false);
        assert_eq!(
            gate.on(down(code::DOWN, NONE)),
            Verdict::Take(CardKey::Down)
        );
        assert_eq!(gate.on(repeat(code::DOWN)), Verdict::Take(CardKey::Down));
        assert_eq!(gate.on(KeyIn::Up { code: code::DOWN }), Verdict::Swallow);
        assert_eq!(gate.on(down(code::UP, NONE)), Verdict::Take(CardKey::Up));
        assert_eq!(gate.on(down(code::UP, CMD)), Verdict::Take(CardKey::CmdUp));
        assert_eq!(gate.on(down(18, CMD)), Verdict::Take(CardKey::CmdDigit(1)));
        assert_eq!(gate.on(down(21, CMD)), Verdict::Take(CardKey::CmdDigit(4)));
        // ⌘5 is not a tab: typing.
        let mut five = KeyGate::new(&sheet, false);
        assert_eq!(five.on(down(23, CMD)), Verdict::Release);
        // A held ↵ acts once, its repeats are swallowed.
        assert_eq!(
            gate.on(down(code::RETURN, NONE)),
            Verdict::Take(CardKey::Return)
        );
        assert_eq!(gate.on(repeat(code::RETURN)), Verdict::Swallow);
        // A plain digit is not a sheet key; Space and a letter release the keys.
        let mut digit = KeyGate::new(&sheet, false);
        assert_eq!(digit.on(down(18, NONE)), Verdict::Release);
        let mut space = KeyGate::new(&sheet, false);
        assert_eq!(space.on(down(49, NONE)), Verdict::Release);
        assert_eq!(space.on(down(code::DOWN, NONE)), Verdict::Pass);
        let mut letter = KeyGate::new(&sheet, false);
        assert_eq!(letter.on(down(0, NONE)), Verdict::Release);
        // ↑ with Shift selects text in the app in front: typing.
        let mut shifted = KeyGate::new(&sheet, false);
        assert_eq!(shifted.on(down(code::UP, SHIFT)), Verdict::Release);
    }

    /// A fake tap: counts the taps in place, fails when told to.
    #[derive(Clone, Default)]
    struct FakeTap {
        live: Arc<AtomicUsize>,
        fail: bool,
        gates: Arc<Mutex<Vec<bool>>>,
        /// The keys each tap was made for.
        keys: Arc<Mutex<Vec<Vec<CardKey>>>>,
    }

    struct FakeHeld(Arc<AtomicUsize>);
    impl Held for FakeHeld {}
    impl Drop for FakeHeld {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    impl CardKeyTap for FakeTap {
        fn hold(&self, gate: KeyGate, _: Sink) -> Result<Box<dyn Held>, String> {
            self.gates.lock().unwrap().push(gate.released());
            self.keys.lock().unwrap().push(gate.keys.clone());
            if self.fail {
                return Err("no Accessibility".to_owned());
            }
            self.live.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(FakeHeld(self.live.clone())))
        }
    }

    fn sink() -> Sink {
        Arc::new(|_| {})
    }

    /// No card, no tap; a key-taking card holds one tap; the card going, or the keys let go,
    /// removes it.
    #[test]
    fn the_tap_exists_only_while_a_card_holds_its_keys() {
        let tap = FakeTap::default();
        let live = tap.live.clone();
        let mut keys = CardKeys::new(tap);
        assert_eq!(live.load(Ordering::SeqCst), 0);
        assert_eq!(
            keys.card_shown(&ANSWER, false, false, sink()),
            KeysState::Held
        );
        assert_eq!(live.load(Ordering::SeqCst), 1);
        // A new card replaces the tap, never adds one.
        assert_eq!(
            keys.card_shown(&ANSWER, false, false, sink()),
            KeysState::Held
        );
        assert_eq!(live.load(Ordering::SeqCst), 1);
        keys.let_go();
        assert_eq!(live.load(Ordering::SeqCst), 0);
        keys.card_shown(&ANSWER, false, false, sink());
        keys.card_gone();
        assert_eq!(live.load(Ordering::SeqCst), 0);
        assert!(!keys.holding());
    }

    /// Never with secure input on; a card shown mid-typing or with no keys makes no tap and
    /// asks for a click; a tap that cannot be made means click only, said on the card.
    #[test]
    fn secure_input_typing_and_a_failed_tap_mean_clicks() {
        let tap = FakeTap::default();
        let live = tap.live.clone();
        let gates = tap.gates.clone();
        let mut keys = CardKeys::new(tap);
        assert_eq!(
            keys.card_shown(&ANSWER, false, true, sink()),
            KeysState::Unavailable
        );
        assert_eq!(
            keys.card_shown(&ANSWER, true, false, sink()),
            KeysState::Click
        );
        assert_eq!(keys.card_shown(&[], false, false, sink()), KeysState::Click);
        assert_eq!(live.load(Ordering::SeqCst), 0);
        assert!(gates.lock().unwrap().is_empty(), "no tap was even tried");

        let failing = FakeTap {
            fail: true,
            ..FakeTap::default()
        };
        let mut keys = CardKeys::new(failing);
        assert_eq!(
            keys.card_shown(&ANSWER, false, false, sink()),
            KeysState::Unavailable
        );
        assert!(!keys.holding());
    }
}
