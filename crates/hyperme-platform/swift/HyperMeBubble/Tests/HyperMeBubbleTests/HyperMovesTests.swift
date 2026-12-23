// Spec 1276, the rules of Hyper's moves (`HyperMoves`): what ends a move, what drops one, and what
// Hyper shows when it is over. The layers are the player's tests.
import XCTest

@testable import HyperMeBubble

final class HyperMovesTests: XCTestCase {
    private typealias Change = (inout HyperMoves.Around) -> Void

    /// Rules in which every move may play, with `change` applied.
    private func rules(_ change: Change = { _ in }) -> HyperMoves {
        var moves = HyperMoves()
        moves.set(around(change))
        return moves
    }

    private func around(_ change: Change) -> HyperMoves.Around {
        var around = HyperMoves.Around()
        around.restAllowed = true
        change(&around)
        return around
    }

    /// AC-1 (R-1): from every move over every state, a dictation leaves only itself, at once; the work is
    /// still there after it, and the move is not.
    func testDictationEndsEverything() {
        for move in HyperMove.allCases {
            for work in HyperWork.allCases {
                var moves = rules()
                moves.work = work
                XCTAssertTrue(moves.play(move, at: 0))
                let before = moves.state
                moves.set(around { $0.dictating = true })
                XCTAssertNil(moves.move, "\(move)")
                XCTAssertNil(moves.endsAt, "\(move)")
                XCTAssertEqual(moves.state, .dictating)
                moves.set(around { _ in })
                XCTAssertNil(moves.move, "\(move) came back")
                XCTAssertEqual(moves.state, before)
            }
        }
    }

    /// AC-1 (R-3, R-4): a move asked for while dictating, dragged, hidden or not awake is dropped and does
    /// not play afterwards; one under way ends.
    func testNothingPlaysWhenItMayNot() {
        let blocks: [(String, Change, HyperState?)] = [
            ("dictating", { $0.dictating = true }, .dictating), ("dragged", { $0.dragged = true }, .dragged),
            ("hidden", { $0.shown = false }, nil), ("not awake", { $0.awake = false }, nil),
        ]
        for (name, block, state) in blocks {
            for move in HyperMove.allCases {
                var moves = rules(block)
                XCTAssertFalse(moves.play(move, at: 0), "\(move), \(name)")
                moves.set(around { _ in })
                XCTAssertNil(moves.move, "\(move) was kept, \(name)")

                XCTAssertTrue(moves.play(move, at: 0))
                moves.set(around(block))
                XCTAssertNil(moves.move, "\(move) goes on, \(name)")
                XCTAssertEqual(moves.state, state, name)
            }
        }
    }

    /// AC-1 (R-14): when rest is not allowed, at-rest moves alone stop.
    func testOnlyRestMovesNeedRest() {
        for move in HyperMove.allCases {
            let atRest = [.somersault, .dotGame].contains(move)
            var moves = rules()
            XCTAssertTrue(moves.play(move, at: 0))
            moves.set(around { $0.restAllowed = false })
            XCTAssertEqual(moves.move, atRest ? nil : move)
            var refused = rules { $0.restAllowed = false }
            XCTAssertEqual(refused.play(move, at: 0), !atRest, "\(move)")
        }
    }

    /// A late signal that the Mac is awake never hides the recording pill (R-1).
    func testThePillShowsWhateverAwakeSays() {
        let moves = rules {
            $0.awake = false
            $0.dictating = true
        }
        XCTAssertEqual(moves.state, .dictating)
    }

    /// AC-3 (R-2): for every pair, a lower number ends the move and plays, the same or a higher one is
    /// dropped; of two alerts the newer plays, the same kind included.
    func testRanks() {
        for (first, _, firstRank, firstLength) in Self.table {
            for (second, _, secondRank, secondLength) in Self.table {
                var moves = rules()
                XCTAssertTrue(moves.play(first, at: 0))
                let alerts: [HyperMove] = [.watch, .bell]
                let wins = secondRank < firstRank || (alerts.contains(first) && alerts.contains(second))
                XCTAssertEqual(moves.play(second, at: 0.5), wins, "\(first), then \(second)")
                XCTAssertEqual(moves.move, wins ? second : first)
                XCTAssertEqual(moves.endsAt, wins ? 0.5 + secondLength : firstLength)
            }
        }
    }

    /// AC-3 (R-2): a newer alert with no move ends an older alert's, and no other.
    func testAnAlertWithoutAMove() {
        for move in HyperMove.allCases {
            var moves = rules()
            XCTAssertTrue(moves.play(move, at: 0))
            moves.alertWithoutMove()
            XCTAssertEqual(moves.move, [.watch, .bell].contains(move) ? nil : move)
        }
    }

    /// AC-3 (section 3): what is still true comes back after a move and after a dictation, and the state
    /// follows the work.
    func testStatesComeBack() {
        var moves = rules()
        moves.work = .typing
        XCTAssertEqual(moves.state, .typing)
        XCTAssertTrue(moves.play(.bell, at: 10))
        moves.expire(at: 13.1)
        XCTAssertEqual(moves.move, .bell)
        moves.expire(at: 13.2)
        XCTAssertNil(moves.move)
        XCTAssertEqual(moves.state, .typing)
        // Over by its own time, though nobody said so: a move of the same rank plays.
        XCTAssertTrue(moves.play(.letter, at: 20))
        XCTAssertTrue(moves.play(.note, at: 20 + HyperMove.letter.length))

        moves.set(around { $0.dictating = true })
        moves.set(around { _ in })
        XCTAssertEqual(moves.state, .typing)

        moves.work = .searching
        XCTAssertEqual(moves.state, .searching)
        moves.work = .typing
        XCTAssertEqual(moves.state, .typing)
        moves.work = .none
        XCTAssertEqual(moves.state, .awake)
    }

    /// AC-5 (R-5): with Reduce motion the at-rest moves and the stretch do not happen; the rest do, as
    /// their still pose.
    func testReduceMotionDropsWhatIsOnlyMovement() {
        for move in HyperMove.allCases {
            var moves = rules { $0.reduceMotion = true }
            XCTAssertEqual(moves.play(move, at: 0), ![.somersault, .dotGame, .stretch].contains(move), "\(move)")
        }
    }

    /// AC-7 (R-8): with the panel open only these play; opening it ends any other.
    func testPanelOpen() {
        let allowed: [HyperMove] = [.highFive, .party, .droppedDot, .sign, .pull]
        for move in HyperMove.allCases {
            var open = rules { $0.panelOpen = true }
            XCTAssertEqual(open.play(move, at: 0), allowed.contains(move), "\(move)")
            var moves = rules()
            XCTAssertTrue(moves.play(move, at: 0))
            moves.set(around { $0.panelOpen = true })
            XCTAssertEqual(moves.move, allowed.contains(move) ? move : nil)
        }
    }

    /// Section 3's table, and the bytes agreed with Rust, copied by hand: a wrong one in the code fails here.
    private static let table: [(move: HyperMove, byte: UInt8, rank: Int, length: Double)] = [
        (.watch, 1, 1, 3.4), (.bell, 2, 1, 3.2), (.sign, 3, 2, 3.4), (.droppedDot, 4, 2, 3.6),
        (.party, 5, 3, 3), (.letter, 6, 4, 3.3), (.note, 7, 4, 3.2), (.book, 8, 4, 3.6),
        (.coffee, 9, 4, 4), (.highFive, 10, 4, 1.7), (.pull, 11, 4, 0.6), (.stretch, 12, 4, 2.3),
        (.somersault, 13, 5, 1.9), (.dotGame, 14, 5, 3.6),
    ]

    func testTheTable() {
        XCTAssertEqual(Self.table.map(\.move), HyperMove.allCases)
        for row in Self.table {
            XCTAssertEqual(row.move.rawValue, row.byte, "\(row.move)")
            XCTAssertEqual(row.move.rank, row.rank, "\(row.move)")
            XCTAssertEqual(row.move.length, row.length, "\(row.move)")
        }
        XCTAssertEqual([HyperWork.none, .typing, .searching].map(\.rawValue), [0, 1, 2])
    }
}
