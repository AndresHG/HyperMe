// `see` (spec 671, design 10.3): asserts that a text is visible and records it in the test's
// annotations, so the JSON report carries what the test saw. A test that is the machine half of
// one of the owner's hands-on steps names its actions with `test.step` and checks what he should
// see with `see`; `scripts/rig-ledger.sh --steps` writes his list from those two and nothing else.
//
//   await test.step('With a mail thread open in Waiting, click Draft', async () => { ... });
//   await see(page, testInfo, 'Reply to');
import { expect } from '@playwright/test';

export async function see(page, testInfo, text) {
  await expect(page.getByText(text, { exact: true }).first()).toBeVisible();
  // Recorded only after the assertion passed: a text the page did not show is never written down.
  testInfo.annotations.push({ type: 'see', description: text });
}
