// Page screenshot checks (docs/DESIGN.md, "Checks"): WebKit, the engine of macOS's web view, at
// fixed sizes, light and dark. Approved images live next to the spec. They are made and compared
// on one pinned Mac runner, macos-26 (.github/workflows/approve-images.yml and pages-look.yml,
// spec 671 slice 4): the system font and its rendering are part of what they show, and another
// Mac draws a few pixels differently.
//
// The comparison is Playwright's `ssim-cie94` at 0 differing pixels (spec 671, AC-22, amended
// 11 December 2026). Pixelmatch, the default, skips anti-aliased pixels: at 0.2% it let a 2-point
// change of a card's corner radius through on every image. One machine renders byte for byte the
// same run to run, so 0 holds there.
//
// CI's Linux job runs the behaviour tests only: `npm run test:behaviour` passes `--ignore-snapshots`,
// which skips every image comparison (`toHaveScreenshot`) and keeps every other check. PORT picks
// another port when several worktrees run the checks at once.
//
// Every run also writes Playwright's JSON report, with the commit it ran on, for the test rig's
// ledger (spec 671, design 10.2 and 10.3): `target/rig-reports/<runner>/pages.playwright.json`,
// where the runner is RIG_RUNNER or `local`. The commit is the checkout's HEAD, the one whose
// files ran (in CI on a pull request, that is its merge commit, not its head). A checkout with
// changes that are not committed reports `<commit>-dirty`, which the ledger never takes for it.
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { defineConfig } from '@playwright/test';

const port = Number(process.env.PORT || 4173);
const repo = fileURLToPath(new URL('../..', import.meta.url));

function commit() {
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
  // The images the run compared, for scripts/look-shots.sh (spec 671, AC-22).
  reporter: [['list'], ['json', { outputFile: rigReport }], ['./shots-reporter.mjs', { outputFile: rigReport.replace(/playwright\.json$/, 'shots.txt') }]],
  // Whether this run compared images: `--ignore-snapshots` passes every `toHaveScreenshot` without
  // making it, so the ledger counts no image check of a run that does not say `compared`.
  metadata: { commit: commit(), snapshots: process.argv.includes('--ignore-snapshots') ? 'ignored' : 'compared' },
  snapshotPathTemplate: '{testDir}/approved/{arg}-{projectName}{ext}',
  expect: { toHaveScreenshot: { comparator: 'ssim-cie94', maxDiffPixels: 0, animations: 'disabled' } },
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
  // Never a server already running: it may be another worktree's build, and the report would then
  // name this checkout's commit for pages it did not build. A taken port stops the run; set PORT.
  webServer: { command: 'HYPERME_GALLERY=1 npm --prefix ../web run build && node serve.mjs', url: `http://localhost:${port}/home.html`, reuseExistingServer: false },
});
