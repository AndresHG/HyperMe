// Which copy of HyperMe this page runs in (#849): its name as macOS shows it ("HyperMe", or
// "HyperMe Dev" for the dev app) and whether it listens to the dictation key. Asked once per
// page; Rust holds the one source (install.rs, `app_name`). Texts that name the app wait for the
// answer instead of guessing a name. A failed ask is not kept, so the next page that asks tries
// again.
import { commands, type ThisCopy } from './ipc';

let answer: Promise<ThisCopy> | null = null;

export function thisCopy(): Promise<ThisCopy> {
  return (answer ??= commands.thisCopy().catch((e: unknown) => {
    answer = null;
    throw e;
  }));
}
