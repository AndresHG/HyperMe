// Prints "<pid> <responsible pid>" for each pid given: the process macOS holds responsible for it,
// as Activity Monitor groups an app's WebKit helpers under the app (spec 671, design 4.5). Reads
// process information only. `responsibility_get_pid_responsible_for_pid` is exported by
// libSystem without a public header; when it is missing this prints nothing and exits 1, and the
// caller samples the app alone.
import Darwin

typealias Responsible = @convention(c) (pid_t) -> pid_t

guard let symbol = dlsym(dlopen(nil, RTLD_NOW), "responsibility_get_pid_responsible_for_pid") else {
    exit(1)
}
let responsible = unsafeBitCast(symbol, to: Responsible.self)
for argument in CommandLine.arguments.dropFirst() {
    if let pid = pid_t(argument) {
        print(pid, responsible(pid))
    }
}
