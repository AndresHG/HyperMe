import XCTest

/// Throwaway for issue 708 (never merged): reads a file elsewhere in the repository. It passes in
/// the checkout and must fail in the copy the CI job tests.
final class ThrowawayOutsideTests: XCTestCase {
    func testReadsAFileOutsideThePackage() throws {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<7 { url = url.deletingLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("scripts/ci-gate.sh"), encoding: .utf8)
        XCTAssertTrue(text.contains("CI gate"))
    }
}
