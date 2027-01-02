//! Card keys: a card from the pill takes ↵, Esc and its shortcuts while it appears, without ever
//! taking focus (docs/UX.md, rule 2). Decided by the owner on 29 November 2026, "Keys until you
//! type": the card holds its keys when it appears; the moment the user types anything else in
//! their app, it lets go of them and is confirmed by click, so a stray ↵ mid-typing cannot fire a
//! card. In a card's first half second a ↵ or a number is the app's too ([`LOOK_FIRST`]; owner,
//! 31 December 2026, for ↵).
//!
//! [`KeyGate`] is the rule, tested here on every platform. [`CardKeyTap`] is what holds the keys:
//! on macOS an active Quartz event tap that exists only while a card holds its keys (no tap at
//! idle, so no cost), swallows only the card's declared keys and passes everything else. Linux
//! and Windows follow behind the same trait. [`CardKeys`] decides when to hold: never while
//! secure input is on, never for a card that takes no keys, and click-only when the tap cannot
//! be made.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

/// Every key-down since HyperMe started. Nothing resets it, [`forget_typing`] neither.
static KEY_DOWNS: AtomicU64 = AtomicU64::new(0);

/// How long a card on screen takes no ↵ and no number: one pressed so soon was meant for the app in
/// front, and reaches it ([`KeyGate::answers_from`]; owner, 31 December 2026, for ↵).
pub const LOOK_FIRST: Duration = Duration::from_millis(500);

/// A key the user pressed has reached the hotkey listener since HyperMe started.
static HEARD: AtomicBool = AtomicBool::new(false);

/// A key typed in another app has reached it ([`proves`]), which the agent's card waits for.
static KEY_HEARD: AtomicBool = AtomicBool::new(false);

/// When the first of those was heard, in Unix ms.
static PROVED_MS: AtomicU64 = AtomicU64::new(0);

/// What of HyperMe's has the keyboard, one bit for each [`Ours`]: all of them until it is known.
static OURS: AtomicU8 = AtomicU8::new(0b111);

/// When the last of them let it go, in Unix ms.
static LEFT_US_MS: AtomicU64 = AtomicU64::new(0);

/// How HyperMe can have the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Ours {
    /// A window of its own is the key one, the panels included.
    Window = 1,
    /// It is the active app, with a window or none.
    App = 2,
    /// A menu of its own is open.
    Menu = 4,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// A key went down somewhere: the hotkey listener calls this for every key-down, with its source user
/// data. Each is counted; the count is known from the first that [`proves`] on.
pub fn note_key_down(user_data: i64) {
    let now = now_ms();
    LAST_KEY_DOWN_MS.store(now, Ordering::Relaxed);
    KEY_DOWNS.fetch_add(1, Ordering::Relaxed);
    if !KEY_HEARD.load(Ordering::Relaxed) && proves(user_data, now) {
        PROVED_MS.store(now, Ordering::SeqCst);
        KEY_HEARD.store(true, Ordering::SeqCst);
        // HyperMe took the keyboard meanwhile: either this sees it, or `keyboard_in_ours` sees the time.
        if !proves(user_data, now) {
            KEY_HEARD.store(false, Ordering::SeqCst);
        }
    }
}

/// Whether a key that reached the listener was typed in another app (spec 922, R-33): HyperMe did not
/// post it, and has not had the keyboard for the last half second.
fn proves(user_data: i64, now: u64) -> bool {
    !is_ours(user_data)
        && OURS.load(Ordering::SeqCst) == 0
        && !typing_at(LEFT_US_MS.load(Ordering::Relaxed), now)
}

/// HyperMe has the keyboard in this way now, or not any more. The news may come later than the first key
/// typed there, so one heard just before does not count. Called on the main thread only.
pub fn keyboard_in_ours(how: Ours, now_it_is: bool) {
    let now = now_ms();
    if now_it_is {
        OURS.fetch_or(how as u8, Ordering::SeqCst);
        if typing_at(PROVED_MS.load(Ordering::SeqCst), now) {
            KEY_HEARD.store(false, Ordering::SeqCst);
        }
    } else {
        // The time first: who sees that none is left sees it too.
        LEFT_US_MS.store(now, Ordering::Relaxed);
        OURS.fetch_and(!(how as u8), Ordering::AcqRel);
    }
}

/// The rig says that a key was typed in another app, whatever has the keyboard: its runs type none.
#[cfg(feature = "rig")]
pub fn rig_heard_a_key() {
    note_key_down(0);
    PROVED_MS.store(0, Ordering::Relaxed);
    KEY_HEARD.store(true, Ordering::Release);
}

/// How many keys went down so far, to know whether one did since the user asked for something (spec 922,
/// R-33): for the agent's card. One typed in a password field is not seen. `None` until one typed
/// in another app was heard: until then it cannot be told from nobody typing.
pub fn key_downs() -> Option<u64> {
    KEY_HEARD
        .load(Ordering::Acquire)
        .then(|| KEY_DOWNS.load(Ordering::Relaxed))
}

/// A key event reached the hotkey listener, a modifier's too, with this source user data. One that
/// HyperMe posted itself proves nothing.
pub fn note_heard(user_data: i64) {
    if !is_ours(user_data) {
        HEARD.store(true, Ordering::Relaxed);
    }
}

/// Whether any key of the user's has been heard so far ([`note_heard`]).
pub fn heard() -> bool {
    HEARD.load(Ordering::Relaxed)
}

/// HyperMe cannot tell whether the user types elsewhere, so a card takes clicks only: Input Monitoring
/// is not `allowed` and no key was `heard`. A key heard is proof enough: macOS may go on saying no
/// after a grant until HyperMe is opened again.
pub fn deaf(heard: bool, allowed: impl FnOnce() -> bool) -> bool {
    !heard && !allowed()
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

    /// A key that answers the card and is as likely meant for the app in front: ↵ with or without ⌘ or
    /// ⇧, which sends or ends a line there, and a bare number, which is typed there.
    fn is_answer(self) -> bool {
        matches!(
            self,
            CardKey::Return | CardKey::CmdReturn | CardKey::ShiftReturn | CardKey::Digit(_)
        )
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
    /// Until this moment a ↵ or a number is the app's in front ([`KeyGate::answers_from`]).
    answers_from: Option<Instant>,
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
            answers_from: None,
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

    /// Takes ↵, ⌘↵, ⇧↵ and the numbers only from `moment` on: one pressed before it was meant for the
    /// app in front, so it reaches it and, as typing, lets go of the keys.
    pub fn answers_from(mut self, moment: Instant) -> KeyGate {
        self.answers_from = Some(moment);
        self
    }

    fn too_soon(&self, key: CardKey) -> bool {
        key.is_answer() && self.answers_from.is_some_and(|from| Instant::now() < from)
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
                    (Some(key), false) if !self.too_soon(key) => {
                        self.down.insert(code);
                        Verdict::Take(key)
                    }
                    // Anything else is typing in their app: let go.
                    _ => {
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

/// While this lives, the keys are held; dropping it lets them go.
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
        self.card_shown_when(keys, None, None, typing, secure, sink)
    }

    /// [`CardKeys::card_shown`], with one of `keys` taken only while its flag is set
    /// ([`KeyGate::only_while`]), or ↵ and the numbers only from a moment on
    /// ([`KeyGate::answers_from`]).
    pub fn card_shown_when(
        &mut self,
        keys: &[CardKey],
        only_while: Option<(CardKey, &'static AtomicBool)>,
        answers_from: Option<Instant>,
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
        if let Some(moment) = answers_from {
            gate = gate.answers_from(moment);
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
    /// When the card on screen first came to hold its keys: its [`LOOK_FIRST`] runs from there.
    held_at: Option<Instant>,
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
            held_at: None,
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
            self.held_at = None;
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
    /// No card takes a ↵ or a number in its first half second ([`LOOK_FIRST`]), unless `asked` says
    /// that the user opened what it shows with the card's own key or a click: they look at it already.
    /// `None` when the card on screen holds no keys, or there is none: any tap goes.
    pub fn hold_keys(
        &mut self,
        keys_of: impl FnOnce(&C) -> Vec<CardKey>,
        asked: impl FnOnce(&C) -> bool,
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
        let (typing, secure) = (typing(), secure());
        let from = *self.held_at.get_or_insert_with(Instant::now) + LOOK_FIRST;
        let from = (!self.card.as_ref().is_some_and(asked)).then_some(from);
        Some(
            self.keys
                .card_shown_when(&keys, None, from, typing, secure, sink),
        )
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
        let _alone = TYPED.lock().unwrap_or_else(|p| p.into_inner());
        super::note_key_down(0);
        assert!(super::typing_now());
        super::forget_typing();
        assert!(!super::typing_now());
    }

    /// Spec 922, AC-24 (R-33): a key typed since the user asked still counts once the clock of typing is
    /// forgotten, so the agent's card takes a click only.
    #[test]
    fn a_key_then_forget_typing_still_means_click() {
        let _alone = TYPED.lock().unwrap_or_else(|p| p.into_inner());
        elsewhere();
        super::note_key_down(0);
        let asked = super::key_downs();
        assert!(asked.is_some());
        super::note_key_down(0);
        super::forget_typing();
        assert_ne!(super::key_downs(), asked);
    }

    /// What is typed is one for the process, so the tests that type take turns.
    static TYPED: Mutex<()> = Mutex::new(());

    /// The keyboard has been in other apps for a while.
    fn elsewhere() {
        for how in [super::Ours::Window, super::Ours::App, super::Ours::Menu] {
            super::keyboard_in_ours(how, false);
        }
        std::thread::sleep(super::TYPING_GRACE);
    }

    /// HyperMe as it starts, with no key heard.
    fn started() {
        super::KEY_HEARD.store(false, Ordering::Relaxed);
    }

    /// Spec 922 R-33: the agent's card takes a click until a key is heard in another app. None that
    /// HyperMe posted, none typed while it has the keyboard, and none as it lets it go.
    #[test]
    fn the_agents_card_waits_for_a_key_in_another_app() {
        let _alone = TYPED.lock().unwrap_or_else(|p| p.into_inner());
        let known = |user_data| {
            super::note_key_down(user_data);
            super::key_downs().is_some()
        };
        for how in [super::Ours::Window, super::Ours::App, super::Ours::Menu] {
            elsewhere();
            started();
            super::keyboard_in_ours(how, true);
            std::thread::sleep(super::TYPING_GRACE);
            assert!(!known(0), "{how:?}");
            super::keyboard_in_ours(how, false);
            assert!(!known(0), "{how:?} just left");
        }
        elsewhere();
        assert!(!known(super::OWN_KEY_TAG), "one of HyperMe's own");
        assert!(known(0), "typed in another app");
        let asked = super::key_downs();
        // Once known for a while, every key-down is one more, wherever it was.
        std::thread::sleep(super::TYPING_GRACE);
        super::keyboard_in_ours(super::Ours::Window, true);
        super::note_key_down(super::OWN_KEY_TAG);
        assert!(super::key_downs().is_some_and(|now| Some(now) != asked));
    }

    /// Spec 922 R-33: with one window of ours gone, HyperMe may still be the active app. And a key that
    /// came just before the news that HyperMe has the keyboard may have been typed there.
    #[test]
    fn the_agents_card_still_waits_while_hyperme_has_the_keyboard() {
        let _alone = TYPED.lock().unwrap_or_else(|p| p.into_inner());
        elsewhere();
        started();
        super::keyboard_in_ours(super::Ours::App, true);
        super::keyboard_in_ours(super::Ours::Window, true);
        super::keyboard_in_ours(super::Ours::Window, false);
        std::thread::sleep(super::TYPING_GRACE);
        super::note_key_down(0);
        assert!(super::key_downs().is_none(), "still the active app");

        elsewhere();
        super::note_key_down(0);
        assert!(super::key_downs().is_some());
        super::keyboard_in_ours(super::Ours::Window, true);
        assert!(super::key_downs().is_none(), "the news came after the key");

        elsewhere();
        super::note_key_down(0);
        std::thread::sleep(super::TYPING_GRACE);
        super::keyboard_in_ours(super::Ours::Window, true);
        assert!(super::key_downs().is_some(), "heard long before");
    }

    /// Spec 922 R-33 is the agent's card's: the other cards do not change with it.
    #[test]
    fn other_cards_are_as_before() {
        let _alone = TYPED.lock().unwrap_or_else(|p| p.into_inner());
        super::HEARD.store(false, Ordering::Relaxed);
        super::keyboard_in_ours(super::Ours::Window, true);
        super::note_heard(0);
        assert!(super::heard() && !super::deaf(super::heard(), || false));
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

    /// The rule of a card's first half second (owner, 31 December 2026, for ↵): any ↵ at 0.3 s is the app's,
    /// its release too, and lets go of the keys; one at 0.6 s is the card's. Esc and ⌘Z are the card's
    /// from the start.
    #[test]
    fn an_enter_of_the_first_half_second_is_the_apps() {
        let keys = [
            CardKey::Return,
            CardKey::CmdReturn,
            CardKey::ShiftReturn,
            CardKey::CmdZ,
            CardKey::Escape,
        ];
        let after = |ms| {
            let came = Instant::now() - Duration::from_millis(ms);
            KeyGate::new(&keys, false).answers_from(came + LOOK_FIRST)
        };
        for modifiers in [NONE, CMD, SHIFT] {
            for enter in [code::RETURN, code::KEYPAD_ENTER] {
                let mut early = after(300);
                assert_eq!(early.on(down(enter, modifiers)), Verdict::Release);
                assert_eq!(early.on(KeyIn::Up { code: enter }), Verdict::Pass);
                assert_eq!(early.on(down(enter, modifiers)), Verdict::Pass, "let go");
                let mut late = after(600);
                assert!(matches!(late.on(down(enter, modifiers)), Verdict::Take(_)));
                assert_eq!(late.on(KeyIn::Up { code: enter }), Verdict::Swallow);
            }
        }
        for (key, modifiers, taken) in [
            (code::ESCAPE, NONE, CardKey::Escape),
            (code::Z, CMD, CardKey::CmdZ),
        ] {
            assert_eq!(after(0).on(down(key, modifiers)), Verdict::Take(taken));
        }
    }

    /// The same for the numbers a card offers, 0 to 9: one at 0.3 s is typed in the app in front, and so
    /// is the next; one at 0.6 s picks.
    #[test]
    fn a_number_of_the_first_half_second_is_the_apps() {
        let numbers: Vec<_> = (0..=9).map(CardKey::Digit).collect();
        for n in 0..=9u8 {
            let key = match n {
                0 => code::ZERO,
                n => code::DIGITS[usize::from(n) - 1],
            };
            let after = |ms| {
                let came = Instant::now() - Duration::from_millis(ms);
                KeyGate::new(&numbers, false).answers_from(came + LOOK_FIRST)
            };
            let mut early = after(300);
            assert_eq!(early.on(down(key, NONE)), Verdict::Release, "{n}");
            assert_eq!(early.on(KeyIn::Up { code: key }), Verdict::Pass);
            assert_eq!(early.on(down(key, NONE)), Verdict::Pass, "let go");
            let taken = Verdict::Take(CardKey::Digit(n));
            assert_eq!(after(600).on(down(key, NONE)), taken);
        }
    }

    /// The choices of Later, opened by the user's own ⌘K or click, take their numbers at once, as in
    /// 0.4.0 (coordinator, 1 January 2027); a card that came up otherwise does not.
    #[test]
    fn choices_the_user_opened_take_their_numbers_at_once() {
        let numbers = [CardKey::Digit(1), CardKey::Digit(2)];
        let tap = FakeTap::default();
        let gates = tap.gates.clone();
        let mut slot: CardSlot<bool, FakeTap> = CardSlot::new(tap);
        for asked in [false, true] {
            slot.show(asked, false);
            slot.hold_keys(
                |_| numbers.to_vec(),
                |asked| *asked,
                || false,
                || false,
                |_| sink(),
            );
        }
        let mut gates = gates.lock().unwrap();
        assert_eq!(gates[0].on(down(18, NONE)), Verdict::Release);
        assert_eq!(
            gates[1].on(down(18, NONE)),
            Verdict::Take(CardKey::Digit(1))
        );
    }

    /// An ↵ held since before the card still counts for nothing in the first half second, and does not
    /// take the card's keys from it: the next press, later, answers.
    #[test]
    fn an_enter_held_since_before_leaves_the_card_its_keys() {
        let mut gate =
            KeyGate::new(&ANSWER, false).answers_from(Instant::now() + Duration::from_millis(40));
        assert_eq!(gate.on(repeat(code::RETURN)), Verdict::Pass);
        assert_eq!(gate.on(KeyIn::Up { code: code::RETURN }), Verdict::Pass);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(
            gate.on(down(code::RETURN, NONE)),
            Verdict::Take(CardKey::Return)
        );
    }

    /// Every card in the slot has the rule, from when it first holds its keys: an update and keys taken
    /// again keep that moment, and another card has its own. The sheet's keys have none.
    #[test]
    fn every_card_has_its_own_first_half_second() {
        let tap = FakeTap::default();
        let gates = tap.gates.clone();
        let mut sheet = CardKeys::new(tap.clone());
        sheet.card_shown(&ANSWER, false, false, sink());
        let mut slot: CardSlot<&str, FakeTap> = CardSlot::new(tap);
        let mut hold = |card, update| {
            slot.show(card, update);
            slot.hold_keys(
                |_| ANSWER.to_vec(),
                |_| false,
                || false,
                || false,
                |_| sink(),
            );
            std::thread::sleep(Duration::from_millis(5));
        };
        let before = Instant::now();
        hold("ticket", false);
        let after = Instant::now();
        hold("ticket", true);
        hold("event", false);
        let from: Vec<_> = gates
            .lock()
            .unwrap()
            .iter()
            .map(|g| g.answers_from)
            .collect();
        assert_eq!(from[0], None, "the sheet");
        let first = from[1].unwrap();
        assert!(first >= before + LOOK_FIRST && first <= after + LOOK_FIRST);
        assert_eq!(from[2], from[1], "the same card");
        assert!(from[3] > from[1], "another card");
    }

    /// Without Input Monitoring nobody knows whether the user types, so a card takes clicks only: with
    /// no permission and no key ever heard. A key heard is proof enough, since macOS may go on saying
    /// no until HyperMe is opened again; allowed and nothing typed yet, the card has its keys.
    #[test]
    fn a_card_takes_clicks_only_when_typing_cannot_be_heard() {
        for (heard, allowed, deaf) in [
            (false, false, true),
            (false, true, false),
            (true, false, false),
            (true, true, false),
        ] {
            assert_eq!(super::deaf(heard, || allowed), deaf, "{heard} {allowed}");
        }
    }

    /// Only a key of the user's proves that keys are heard, not the paste's own ⌘V.
    #[test]
    fn a_key_hyperme_posts_is_not_a_key_heard() {
        let _alone = TYPED.lock().unwrap_or_else(|p| p.into_inner());
        super::HEARD.store(false, Ordering::Relaxed);
        super::note_heard(super::OWN_KEY_TAG);
        assert!(!super::heard());
        super::note_heard(0);
        assert!(super::heard());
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
            |_| false,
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
            slot.hold_keys(keys_of, |_| false, || false, || false, |_| sink()),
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
        gates: Arc<Mutex<Vec<KeyGate>>>,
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
            self.keys.lock().unwrap().push(gate.keys.clone());
            self.gates.lock().unwrap().push(gate);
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
