// Lists the page images a run compared (spec 671 slice 4, AC-22), for scripts/look-shots.sh, which
// fails when an approved image was compared by no test. Playwright's JSON report does not carry
// expect steps; a reporter sees each `toHaveScreenshot` step with its name and project.
// Writes `<name>-<project>.png` per line to target/rig-reports/<RIG_RUNNER or local>/pages.shots.txt,
// beside the JSON report. Images are named by `snapshotPathTemplate` ({arg}-{projectName}{ext}).
import fs from 'node:fs';
import path from 'node:path';

export default class ShotsReporter {
  constructor({ outputFile }) {
    this.outputFile = outputFile;
    this.shots = new Set();
  }

  onStepEnd(test, _result, step) {
    if (step.category !== 'expect') return;
    const m = /toHaveScreenshot\((.+?)\)/.exec(step.title);
    if (!m) return;
    const name = m[1].replace(/\.png$/, '');
    this.shots.add(`${name}-${test.parent.project()?.name}.png`);
  }

  onEnd() {
    fs.mkdirSync(path.dirname(this.outputFile), { recursive: true });
    fs.writeFileSync(this.outputFile, [...this.shots].sort().map((s) => `${s}\n`).join(''));
  }

  printsToStdio() {
    return false;
  }
}
