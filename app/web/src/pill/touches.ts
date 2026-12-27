import { commands } from '../lib/ipc';

/** Tells Rust that the sheet or the card was touched, at most once a second. */
export function touches() {
  let at = 0;
  return () => {
    const now = Date.now();
    if (now - at < 1000) return;
    at = now;
    commands.sheetTouched();
  };
}
