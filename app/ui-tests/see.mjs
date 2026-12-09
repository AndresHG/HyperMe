// `step` and `see` (spec 671, design 10.3). A test that is the machine half of one of the owner's
// hands-on steps names each action with `step` and checks what he should see with `see`. Each
// records itself in the test's annotations only after it ran and passed, so the JSON report
// carries what the test did and saw; `scripts/rig-ledger.sh --steps` writes his list from those
// two and nothing else.
//
//   await step(testInfo, 'With a mail thread open in Waiting, click Draft', async () => { ... });
//   await see(page, testInfo, 'Reply to');
//
// Use `step`, never a bare `test.step`: a step that was skipped (`test.step.skip`, or
// `stepInfo.skip()` inside it) looks like one that ran in Playwright's report, while `step`
// records nothing when its body was skipped or threw.
import { expect, test } from '@playwright/test';

export async function step(testInfo, title, body) {
  await test.step(title, async (stepInfo) => {
    await body(stepInfo);
    testInfo.annotations.push({ type: 'step', description: title });
  });
}

export async function see(page, testInfo, text) {
  await expect(page.getByText(text, { exact: true }).first()).toBeVisible();
  // Recorded only after the assertion passed: a text the page did not show is never written down.
  testInfo.annotations.push({ type: 'see', description: String(text) });
}
