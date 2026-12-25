The Info.plist `scripts/bundle-macos.sh --print-plist` printed at master d88ec96, before `--dev`
existed (#841), for the installed app (`installed.plist`), a test copy built elsewhere
(`elsewhere.plist`) and a release (`release.plist`, `--register-scheme`). The version and commit
are `@VERSION@` and `@COMMIT@`. `src/dev_bundle_tests.rs` holds the script's normal output to
these bytes, so the installed app keeps its identity: never regenerate them from the script.

One line was added by hand since: `NSAudioCaptureUsageDescription`, what macOS shows when a meeting
first records the sound of the other apps (#1293).
The words of `NSMicrophoneUsageDescription` were changed by hand too, for meetings: the owner chose
them on 25 December 2026 (#1293).
