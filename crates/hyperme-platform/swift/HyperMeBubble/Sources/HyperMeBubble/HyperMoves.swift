// Which of Hyper's moves plays, and what state it shows (specs/1276-hyper-moves, sections 3 to 5).
// Rust says what happened; these rules say what is played. Pure: the time comes in as an argument,
// and nothing here draws, keeps a timer or knows a window.

/// Hyper's moves (section 3). The raw value is the byte of `hm_bubble_play(move)`.
enum HyperMove: UInt8, CaseIterable, Sendable {
    case watch = 1
    case bell = 2
    case sign = 3
    case droppedDot = 4
    case party = 5
    case letter = 6
    case note = 7
    case book = 8
    case coffee = 9
    case highFive = 10
    case pull = 11
    case stretch = 12
    case somersault = 13
    case dotGame = 14

    /// A lower number wins (R-2).
    var rank: Int {
        switch self {
        case .watch, .bell: 1
        case .sign, .droppedDot: 2
        case .party: 3
        case .letter, .note, .book, .coffee, .highFive, .pull, .stretch: 4
        case .somersault, .dotGame: 5
        }
    }

    /// Seconds from start to end.
    var length: Double {
        switch self {
        case .watch, .sign: 3.4
        case .bell, .note: 3.2
        case .droppedDot, .book, .dotGame: 3.6
        case .party: 3
        case .letter: 3.3
        case .coffee: 4
        case .highFive: 1.7
        case .pull: 0.6
        case .stretch: 2.3
        case .somersault: 1.9
        }
    }

    /// An alert's move: a newer alert replaces it (R-2, R-21).
    var isAlert: Bool { self == .watch || self == .bell }
    /// Played at rest, only while Rust allows it (R-14).
    var isAtRest: Bool { self == .somersault || self == .dotGame }
    /// R-8: what may play while the panel is open.
    var playsWithPanelOpen: Bool {
        switch self {
        case .highFive, .party, .droppedDot, .sign, .pull: true
        default: false
        }
    }
    /// R-5: these do not happen with Reduce motion; the others show their still pose.
    var needsMotion: Bool { isAtRest || self == .stretch }
}

/// The work the user is waiting for (R-11, R-12). The raw value is the byte of `hm_bubble_set_work(kind)`.
enum HyperWork: UInt8, CaseIterable, Sendable {
    case none = 0
    case typing = 1
    case searching = 2
}

/// What Hyper shows under a move, the first that is true (section 3).
enum HyperState: Equatable, Sendable {
    case dictating
    case dragged
    case searching
    case typing
    case awake
}

struct HyperMoves: Equatable, Sendable {
    /// What is going on around Hyper. A change can end the move under way, and never starts one.
    struct Around: Equatable, Sendable {
        var dictating = false
        var dragged = false
        var shown = true
        /// The Mac is awake, unlocked and its display is on (R-4).
        var awake = true
        var panelOpen = false
        var reduceMotion = false
        /// Whether at-rest moves may play. Off until Rust says so.
        var restAllowed = false
    }

    private(set) var around = Around()
    /// Kept through a dictation, a drag and a move, so it comes back after them.
    var work = HyperWork.none
    private(set) var move: HyperMove?
    /// When the move under way ends, on the clock of `now`.
    private(set) var endsAt: Double?

    /// What Hyper shows when no move is over it. Nil: nothing runs (R-4).
    var state: HyperState? {
        guard around.shown else { return nil }
        // Before `awake`: a signal that came late must never keep the recording pill away.
        if around.dictating { return .dictating }
        guard around.awake else { return nil }
        if around.dragged { return .dragged }
        switch work {
        case .searching: return .searching
        case .typing: return .typing
        case .none: return .awake
        }
    }

    /// Asks for a move at `now`. True: play it from its start, in place of any under way. False: it is
    /// dropped, never kept for later.
    mutating func play(_ next: HyperMove, at now: Double) -> Bool {
        expire(at: now)
        guard allows(next) else { return false }
        if let move, next.rank >= move.rank, !(next.isAlert && move.isAlert) { return false }
        move = next
        endsAt = now + next.length
        return true
    }

    /// A newer alert that has no move of its own ends an older alert's move (R-2, R-21).
    mutating func alertWithoutMove() {
        if move?.isAlert == true { end() }
    }

    mutating func set(_ next: Around) {
        around = next
        if let move, !allows(move) { end() }
    }

    /// The move is over once its time has passed.
    mutating func expire(at now: Double) {
        if let endsAt, now >= endsAt { end() }
    }

    private mutating func end() {
        move = nil
        endsAt = nil
    }

    private func allows(_ move: HyperMove) -> Bool {
        around.shown && around.awake && !around.dictating && !around.dragged
            && (!around.panelOpen || move.playsWithPanelOpen)
            && (!around.reduceMotion || !move.needsMotion)
            && (around.restAllowed || !move.isAtRest)
    }
}
