// The preview switches for the pages: the one gate every 0.2 surface asks before it shows
// (docs/plans/2026-11-29-v0-2.md), and the one every 0.3 surface asks
// (docs/plans/2026-12-01-v0-3.md). They read `hyperme_core::preview::v0_2` and `v0_3` through the
// `preview_v0_2` and `preview_v0_3` commands once per page; the switches change only after a
// restart. With 0.2 off, a page shows only what 0.1 has; with 0.3 off, only what 0.2 has.
import { commands } from './ipc';

let asked: Promise<boolean> | null = null;
let asked03: Promise<boolean> | null = null;

/** Voice commands and the to-do list (0.2) are on. A failed call counts as off. */
export function v0_2(): Promise<boolean> {
  asked ??= commands.previewV02().catch(() => false);
  return asked;
}

/** Email (0.3) is on: its switch and the 0.2 one it builds on. A failed call counts as off. */
export function v0_3(): Promise<boolean> {
  asked03 ??= commands.previewV03().catch(() => false);
  return asked03;
}
