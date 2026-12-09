// Page screenshot checks (docs/DESIGN.md, "Checks"): WebKit, the engine of macOS's web view, at
// fixed sizes, light and dark. Approved images live next to the spec; they are made on a Mac,
// because the system font and its rendering are part of what they show.
//
// CI runs the behaviour tests only, on Linux: `npm run test:behaviour` passes `--ignore-snapshots`,
// which skips every image comparison (`toHaveScreenshot`) and keeps every other check. PORT picks
// another port when several worktrees run the checks at once.
//
// Every run also writes Playwright's JSON report, with the commit it ran on, for the test rig's
// ledger (spec 671, design 10.2 and 10.3): `target/rig-reports/<runner>/pages.playwright.json`,
// where the runner is RIG_RUNNER or `local`. RIG_COMMIT names the commit when the checkout's own
// HEAD is not the one to report (a pull request's merge commit in CI). A checkout with changes
// that are not committed reports `<commit>-dirty`, which the ledger never takes for the commit.
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { defineConfig } from '@playwright/test';

const port = Number(process.env.PORT || 4173);
const repo = fileURLToPath(new URL('../..', import.meta.url));

function commit() {
  if (process.env.RIG_COMMIT) return process.env.RIG_COMMIT;
  try {
    const git = (...args) => execFileSync('git', args, { cwd: repo, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    const head = git('rev-parse', 'HEAD');
    return git('status', '--porcelain') ? `${head}-dirty` : head;
  } catch {
    return ''; // no commit: the ledger reads no report without one
  }
}
const rigReport = `${repo}target/rig-reports/${process.env.RIG_RUNNER || 'local'}/pages.playwright.json`;

export default defineConfig({
  testDir: '.',
  fullyParallel: true,
  reporter: [['list'], ['json', { outputFile: rigReport }]],
  metadata: { commit: commit() },
  snapshotPathTemplate: '{testDir}/approved/{arg}-{projectName}{ext}',
  expect: { toHaveScreenshot: { maxDiffPixelRatio: 0.002, animations: 'disabled' } },
  use: {
    baseURL: `http://localhost:${port}`,
    browserName: 'webkit',
    deviceScaleFactor: 1,
    locale: 'en-GB',
    timezoneId: 'Europe/Madrid',
    trace: 'off',
  },
  projects: [
    { name: 'light', use: { colorScheme: 'light' } },
    { name: 'dark', use: { colorScheme: 'dark' } },
  ],
  // The pages are built first (app/web, with the controls gallery), then served with the stand-in for Tauri's API.
  webServer: { command: 'HYPERME_GALLERY=1 npm --prefix ../web run build && node serve.mjs', url: `http://localhost:${port}/home.html`, reuseExistingServer: !process.env.CI },
});
