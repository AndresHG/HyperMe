import Foundation

private let perfLog = ProcessInfo.processInfo.environment["HYPERME_PERF_LOG"]

/// Appends `name` and the time to the file `HYPERME_PERF_LOG` names, as `perf_marks::mark` does in
/// Rust (same clock); nothing when it is not set or the file is not there yet.
func perfMark(_ name: String) {
    guard let perfLog, let file = FileHandle(forWritingAtPath: perfLog) else { return }
    file.seekToEndOfFile()
    file.write(Data("\(name)\t\(clock_gettime_nsec_np(CLOCK_UPTIME_RAW))\n".utf8))
    try? file.close()
}
