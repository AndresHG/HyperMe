// Tests sheet.mjs, the side-by-side sheet every run of the look jobs keeps as an artifact (spec 671
// slice 4, AC-23). The costly mistake is a sheet that leaves out an image that changed, so the
// design gate signs off a change it never saw. Run: `node --test test-sheet.mjs` (no browser).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const sheet = path.join(import.meta.dirname, 'sheet.mjs');
// Two different one-pixel PNGs: the sheet compares bytes, so any two distinct files will do.
const red = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==', 'base64');
const blue = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPj/HwADBwIAMCbHYQAAAABJRU5ErkJggg==', 'base64');

function folder(files) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sheet-'));
  for (const [name, bytes] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true });
    fs.writeFileSync(path.join(dir, name), bytes);
  }
  return dir;
}

function run(...args) {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 'sheet-out-'));
  const printed = execFileSync('node', [sheet, '--out', out, '--title', 'Test', ...args], { encoding: 'utf8' });
  return { out, printed, html: fs.readFileSync(path.join(out, 'index.html'), 'utf8') };
}

test('AC-23: with --changed-only, the sheet shows each changed, new and removed image and nothing else', () => {
  const old = folder({ 'home-light.png': red, 'home-dark.png': red, 'same-light.png': red, 'gone-dark.png': red });
  const now = folder({ 'home-light.png': blue, 'home-dark.png': red, 'same-light.png': red, 'added-light.png': blue });
  const { out, printed, html } = run('--old', old, '--new', now, '--changed-only');
  assert.match(html, /home-light\.png/);
  assert.match(html, /added-light\.png/);
  assert.match(html, /gone-dark\.png/);
  assert.doesNotMatch(html, /same-light\.png/);
  // Light and dark of one page sit in one row, so the unchanged dark one shows beside its light one.
  assert.match(html, /home-dark\.png/);
  assert.match(printed, /1 changed, 1 new, 1 removed/);
  // The images travel with the sheet: the artifact opens on its own.
  assert.ok(fs.existsSync(path.join(out, 'old', 'home-light.png')));
  assert.ok(fs.existsSync(path.join(out, 'new', 'home-light.png')));
});

test('AC-23: without --changed-only, the sheet shows every image of the run, old beside new', () => {
  const old = folder({ 'a-light.png': red, 'a-dark.png': red });
  const now = folder({ 'a-light.png': red, 'a-dark.png': red });
  const { html, printed } = run('--old', old, '--new', now);
  assert.match(html, /a-light\.png/);
  assert.match(html, /a-dark\.png/);
  assert.match(printed, /0 changed, 0 new, 0 removed, 2 the same/);
});

test("AC-23: from Playwright's report, the actual and diff images of each failed comparison replace the approved one", () => {
  const approved = folder({ 'home-light.png': red, 'home-dark.png': red, 'pill-dark.png': red });
  const results = folder({ 'r/home-actual.png': blue, 'r/home-diff.png': blue, 'r/pill-actual.png': blue });
  const report = {
    suites: [{
      suites: [],
      specs: [
        { tests: [{ projectName: 'light', results: [{ attachments: [
          { name: 'home-expected.png', contentType: 'image/png', path: path.join(approved, 'home-light.png') },
          { name: 'home-actual.png', contentType: 'image/png', path: path.join(results, 'r/home-actual.png') },
          { name: 'home-diff.png', contentType: 'image/png', path: path.join(results, 'r/home-diff.png') },
        ] }] }] },
        // A retried test: only its last result counts.
        { tests: [{ projectName: 'dark', results: [
          { attachments: [{ name: 'pill-actual.png', contentType: 'image/png', path: path.join(results, 'r/pill-actual.png') }] },
          { attachments: [] },
        ] }] },
      ],
    }],
  };
  const file = path.join(results, 'report.json');
  fs.writeFileSync(file, JSON.stringify(report));
  const { out, html, printed } = run('--old', approved, '--report', file);
  assert.match(printed, /1 changed, 0 new, 0 removed, 2 the same/);
  assert.deepEqual(fs.readFileSync(path.join(out, 'new', 'home-light.png')), blue);
  assert.deepEqual(fs.readFileSync(path.join(out, 'diff', 'home-light.png')), blue);
  assert.deepEqual(fs.readFileSync(path.join(out, 'new', 'pill-dark.png')), red);
  assert.match(html, /diff\/home-light\.png/);
});

test('AC-23: a report with no failures gives a sheet of the approved images, all the same', () => {
  const approved = folder({ 'a-light.png': red });
  const file = path.join(approved, '..', `report-${process.pid}.json`);
  fs.writeFileSync(file, JSON.stringify({ suites: [] }));
  const { printed } = run('--old', approved, '--report', file);
  assert.match(printed, /0 changed, 0 new, 0 removed, 1 the same/);
});

test("AC-23: with the render tests' measures, a render is changed by its measure, not its bytes, and a sameAs render is not new", () => {
  const refs = folder({ 'rest-light.png': red, 'done-light.png': red });
  const renders = folder({ 'rest-light.png': blue, 'done-light.png': red, 'reduce-done-light.png': red });
  const log = path.join(renders, '..', `renders-${process.pid}.txt`);
  fs.writeFileSync(log, [
    "Test Case '-[HyperRenderTests testEachState]' started.",
    'look-render: rest-light.png rest-light.png 0.0',
    'look-render: done-light.png done-light.png 0.0123',
    'look-render: reduce-done-light.png done-light.png 0.0',
  ].join('\n'));
  const { printed, html } = run('--old', refs, '--new', renders, '--measures', log, '--changed-only');
  // rest: bytes differ, measure 0, so the same; done: bytes equal here, measure above 0, so changed.
  assert.match(printed, /1 changed, 0 new, 0 removed, 2 the same .*1 of the same differ in bytes only/);
  assert.match(html, /done-light\.png <span>changed<\/span> <small>1\.230 % of pixels off/);
  assert.doesNotMatch(html, /reduce-done/);
  const all = run('--old', refs, '--new', renders, '--measures', log).html;
  assert.match(all, /reduce-done-light\.png <span>same<\/span> <small>0\.000 % of pixels off · against done-light\.png/);
  assert.match(all, /rest-light\.png <span>same<\/span> <small>0\.000 % of pixels off · bytes differ/);
});
