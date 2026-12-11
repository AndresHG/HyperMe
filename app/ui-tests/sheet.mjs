// The side-by-side sheet of a look run (spec 671 slice 4, AC-23; design 5.2): one HTML page with,
// for each image, the old one, the new one and their difference, light and dark of a page in one
// row. Every run of the look jobs keeps its sheet as an artifact, for the design gate.
//
//   node sheet.mjs --out DIR --title TEXT --old DIR --new DIR [--changed-only]
//       two folders of images, as the "Approve images" workflow has them before and after
//   node sheet.mjs --out DIR --title TEXT --old DIR --report PLAYWRIGHT_JSON [--changed-only]
//       the approved images, with each failed comparison's actual and diff from Playwright's report
//   node sheet.mjs --out DIR --title TEXT --old DIR --new DIR --measures SWIFT_LOG [--changed-only]
//       the bubble's renders: each `look-render: <render> <reference> <difference>` line of the
//       render tests pairs a render with the reference it was compared with, and its measure
//
// An image is changed when its bytes differ (page images on one machine are byte for byte the
// same), or, with --measures, when the render tests' own measure is above 0: CARenderer's bytes
// vary from run to run, and a render compared with another case's file (`sameAs`) is not new.
// The difference is Playwright's own diff image when the report has one; otherwise the browser
// draws it, the new image over the old with `mix-blend-mode: difference`. No package is needed.
// Tested by test-sheet.mjs.
import fs from 'node:fs';
import path from 'node:path';

function args(argv) {
  const opts = { changedOnly: false };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--changed-only') opts.changedOnly = true;
    else if (['--out', '--title', '--old', '--new', '--report', '--measures'].includes(a)) opts[a.slice(2)] = argv[++i];
    else throw new Error(`sheet.mjs: unknown argument ${a}`);
  }
  if (!opts.out || !opts.old || !(opts.new || opts.report)) {
    throw new Error('sheet.mjs: needs --out, --old, and --new or --report');
  }
  if (opts.measures && !opts.new) throw new Error('sheet.mjs: --measures needs --new');
  return opts;
}

const pngs = (dir) => (fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => f.endsWith('.png')) : []);

/** Each failed comparison's images from Playwright's JSON report, by approved name. */
function fromReport(file) {
  const found = {};
  const walk = (suite) => {
    for (const s of suite.suites || []) walk(s);
    for (const spec of suite.specs || []) {
      for (const t of spec.tests || []) {
        const last = (t.results || []).at(-1);
        for (const a of last?.attachments || []) {
          const m = /^(.*)-(actual|diff)\.png$/.exec(a.name || '');
          if (!m || !a.path) continue;
          const name = `${m[1]}-${t.projectName}.png`;
          found[name] = { ...found[name], [m[2]]: a.path };
        }
      }
    }
  };
  walk(JSON.parse(fs.readFileSync(file, 'utf8')));
  return found;
}

const sameBytes = (a, b) => fs.readFileSync(a).equals(fs.readFileSync(b));

/** The bubble's renders, each against the reference it was compared with and by its measure. */
function measured(opts) {
  const list = new Map();
  const used = new Set();
  for (const line of fs.readFileSync(opts.measures, 'utf8').split('\n')) {
    const m = /look-render: (\S+) (\S+) (\S+)\s*$/.exec(line);
    if (!m) continue;
    const [, name, ref, off] = m;
    used.add(ref);
    const e = { name, ref, measure: Number(off) };
    if (fs.existsSync(path.join(opts.old, ref))) e.old = path.join(opts.old, ref);
    if (fs.existsSync(path.join(opts.new, name))) e.new = path.join(opts.new, name);
    e.status = !e.old ? 'new' : !e.new ? 'removed' : e.measure > 0 ? 'changed' : 'same';
    e.bytes = e.old && e.new && !sameBytes(e.old, e.new);
    list.set(name, e);
  }
  for (const name of pngs(opts.old)) {
    if (!used.has(name) && !list.has(name)) list.set(name, { name, old: path.join(opts.old, name), status: 'removed' });
  }
  for (const name of pngs(opts.new)) {
    if (!list.has(name)) list.set(name, { name, new: path.join(opts.new, name), status: 'new' });
  }
  return [...list.values()];
}

function entries(opts) {
  if (opts.measures) return measured(opts);
  const list = new Map();
  for (const name of pngs(opts.old)) list.set(name, { name, old: path.join(opts.old, name) });
  if (opts.report) {
    for (const name of list.keys()) list.get(name).new = list.get(name).old;
    for (const [name, got] of Object.entries(fromReport(opts.report))) {
      const e = list.get(name) || { name };
      if (got.actual) e.new = got.actual;
      if (got.diff) e.diff = got.diff;
      list.set(name, e);
    }
  } else {
    for (const name of pngs(opts.new)) list.set(name, { ...list.get(name), name, new: path.join(opts.new, name) });
  }
  for (const e of list.values()) {
    e.status = !e.old ? 'new' : !e.new ? 'removed'
      : sameBytes(e.old, e.new) ? 'same' : 'changed';
  }
  return [...list.values()];
}

const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);

function cell(e, out) {
  if (!e) return '<td class="none">none</td>';
  const copy = (kind) => {
    if (!e[kind]) return null;
    fs.mkdirSync(path.join(out, kind), { recursive: true });
    fs.copyFileSync(e[kind], path.join(out, kind, e.name));
    return `${kind}/${encodeURIComponent(e.name)}`;
  };
  const [o, n, d] = [copy('old'), copy('new'), copy('diff')];
  const img = (src, label) => (src ? `<figure><img src="${src}" alt="${label}"><figcaption>${label}</figcaption></figure>` : `<figure class="none">no ${label}</figure>`);
  const diff = d ? img(d, 'difference')
    : o && n ? `<figure><div class="blend" style="background-image:url('${o}')"><img src="${n}" alt="difference"></div><figcaption>difference</figcaption></figure>`
    : '';
  const notes = [
    e.measure !== undefined ? `${(e.measure * 100).toFixed(3)} % of pixels off` : null,
    e.ref && e.ref !== e.name ? `against ${esc(e.ref)}` : null,
    e.bytes && e.status === 'same' ? 'bytes differ' : null,
  ].filter(Boolean);
  const note = notes.length ? ` <small>${notes.join(' · ')}</small>` : '';
  return `<td class="${e.status}"><h3>${esc(e.name)} <span>${e.status}</span>${note}</h3>${img(o, 'old')}${img(n, 'new')}${diff}</td>`;
}

function main() {
  const opts = args(process.argv.slice(2));
  fs.mkdirSync(opts.out, { recursive: true });
  const all = entries(opts);
  const count = (s) => all.filter((e) => e.status === s).length;
  const bytesOnly = all.filter((e) => e.status === 'same' && e.bytes).length;
  const summary = `${count('changed')} changed, ${count('new')} new, ${count('removed')} removed, ${count('same')} the same`
    + (opts.measures ? ` (by the render tests' measure; ${bytesOnly} of the same differ in bytes only)` : '');
  // Light and dark of one page in one row.
  const rows = new Map();
  for (const e of all) {
    const m = /^(.*)-(light|dark)\.png$/.exec(e.name);
    const [stem, side] = m ? [m[1], m[2]] : [e.name, 'light'];
    rows.set(stem, { ...rows.get(stem), [side]: e });
  }
  const shown = [...rows.entries()]
    .filter(([, r]) => !opts.changedOnly || [r.light, r.dark].some((e) => e && e.status !== 'same'))
    .sort(([a], [b]) => a.localeCompare(b));
  const body = shown.map(([stem, r]) => `<tr><th>${esc(stem)}</th>${cell(r.light, opts.out)}${cell(r.dark, opts.out)}</tr>`).join('\n');
  const html = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>${esc(opts.title || 'Look')}</title>
<style>
body { font: 13px -apple-system, system-ui, sans-serif; margin: 16px; }
table { border-collapse: collapse; } th, td { border: 1px solid #ccc; padding: 8px; vertical-align: top; text-align: left; }
h3 { font-size: 12px; margin: 0 0 6px; } h3 span { font-weight: normal; color: #666; }
td.changed h3 span, td.new h3 span, td.removed h3 span { color: #c00; font-weight: bold; }
figure { display: inline-block; margin: 0 8px 0 0; } figcaption { color: #666; }
img { max-width: 360px; display: block; } .blend { display: inline-block; background-size: 100% 100%; }
.blend img { mix-blend-mode: difference; } .none { color: #999; }
</style></head><body>
<h1>${esc(opts.title || 'Look')}</h1><p>${summary}${opts.changedOnly ? '; only rows with a change are shown' : ''}.</p>
<table><tr><th></th><th>light</th><th>dark</th></tr>
${body}
</table></body></html>
`;
  fs.writeFileSync(path.join(opts.out, 'index.html'), html);
  console.log(`sheet: ${summary} (${path.join(opts.out, 'index.html')})`);
}

main();
