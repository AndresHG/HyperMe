// Tests shots-reporter.mjs, the list of page images a run compared, which scripts/look-shots.sh
// holds against the approved folder (spec 671 slice 4, AC-22). The costly mistake is a name that
// does not match the approved file, so every image looks uncompared, or a compared one is left out.
// Run: `node --test test-shots-reporter.mjs` (no browser).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import ShotsReporter from './shots-reporter.mjs';

const inProject = (name) => ({ parent: { project: () => ({ name }) } });

test('AC-22: each toHaveScreenshot step is listed once as <name>-<project>.png, sorted, and nothing else', () => {
  const outputFile = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'shots-')), 'rig', 'pages.shots.txt');
  const r = new ShotsReporter({ outputFile });
  r.onStepEnd(inProject('light'), {}, { category: 'expect', title: 'Expect "toHaveScreenshot(home-today.png)"' });
  r.onStepEnd(inProject('dark'), {}, { category: 'expect', title: 'Expect "toHaveScreenshot(home-today.png)"' });
  // A retry compares the same image again: listed once.
  r.onStepEnd(inProject('dark'), {}, { category: 'expect', title: 'Expect "toHaveScreenshot(home-today.png)"' });
  r.onStepEnd(inProject('light'), {}, { category: 'expect', title: 'Expect "toHaveScreenshot(card-ask.png)"' });
  r.onStepEnd(inProject('light'), {}, { category: 'expect', title: 'Expect "toBeVisible"' });
  r.onStepEnd(inProject('light'), {}, { category: 'test.step', title: 'toHaveScreenshot(not-an-expect.png)' });
  r.onEnd();
  assert.equal(fs.readFileSync(outputFile, 'utf8'), 'card-ask-light.png\nhome-today-dark.png\nhome-today-light.png\n');
});
