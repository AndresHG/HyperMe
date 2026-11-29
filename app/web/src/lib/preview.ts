// The 0.2 preview switch for the pages: the one gate every 0.2 surface asks before it shows
// (docs/plans/2026-11-29-v0-2.md). It reads `hyperme_core::preview::v0_2` through the
// `preview_v0_2` command once per page; the switch changes only after a restart. With it off,
// a page shows only what 0.1 has.
import { commands } from './ipc';

let asked: Promise<boolean> | null = null;

/** Voice commands and the to-do list (0.2) are on. A failed call counts as off. */
export function v0_2(): Promise<boolean> {
  asked ??= commands.previewV02().catch(() => false);
  return asked;
}
