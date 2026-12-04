// The preview switch for the pages: the one gate every 0.3 surface asks before it shows
// (docs/plans/2026-12-01-v0-3.md). It reads `hyperme_core::preview::v0_3` through the
// `preview_v0_3` command once per page; the switch changes only after a restart. With 0.3 off, a
// page shows only what 0.2 has. The 0.2 switch was removed on 4 December 2026: 0.2 is the default.
import { commands } from './ipc';

let asked03: Promise<boolean> | null = null;

/** Email (0.3) is on. A failed call counts as off. */
export function v0_3(): Promise<boolean> {
  asked03 ??= commands.previewV03().catch(() => false);
  return asked03;
}
