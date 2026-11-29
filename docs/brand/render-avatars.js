// Renders the round avatar of HyperMe, for sites that show logos in a circle (GitHub OAuth apps,
// Google sign-in, Slack, social profiles). Usage: node render-avatars.js <brand-dir>
// Writes avatar/*.svg and avatar/*.png. Needs Playwright with Chromium; no font. See README.md.
const { chromium } = require('playwright');
const fs = require('fs');

// The speed pill from the app icon, scaled about the centre so its farthest point sits at 60% of
// the radius: nothing clips in a circle crop, and it reads at 32 pixels.
const SCALE = 1.12;
const mark = (dot) => `<g transform="translate(512 512) scale(${SCALE}) translate(-512 -512)">
<rect x="250" y="440" width="120" height="56" rx="28" fill="#FFFFFF" opacity=".4"/><rect x="300" y="528" width="90" height="56" rx="28" fill="#FFFFFF" opacity=".25"/><rect x="420" y="404" width="354" height="216" rx="108" fill="#FFFFFF"/><circle cx="666" cy="512" r="48" fill="${dot}"/></g>`;
const svg = (dark, shape) => {
  const id = dark ? 'gd' : 'gl';
  const [top, bottom, dot] = dark ? ['#26262B', '#111113', '#8F74FF'] : ['#9077FF', '#6440F2', '#6440F2'];
  const ring = dark && shape === 'circle' ? ' stroke="#3A3A42" stroke-width="4"' : '';
  const bg = shape === 'circle'
    ? `<circle cx="512" cy="512" r="${dark ? 510 : 512}" fill="url(#${id})"${ring}/>`
    : `<rect width="1024" height="1024" fill="url(#${id})"/>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
<defs><linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${top}"/><stop offset="1" stop-color="${bottom}"/></linearGradient></defs>
${bg}
${mark(dot)}
</svg>
`;
};

(async () => {
  const out = `${process.argv[2]}/avatar`;
  fs.mkdirSync(out, { recursive: true });
  const b = await chromium.launch();
  for (const dark of [false, true]) {
    const theme = dark ? 'dark' : 'light';
    for (const shape of ['circle', 'square']) {
      const s = svg(dark, shape);
      const name = shape === 'circle' ? `hyperme-avatar-${theme}` : `hyperme-avatar-square-${theme}`;
      if (shape === 'circle') fs.writeFileSync(`${out}/${name}.svg`, s);
      for (const size of shape === 'circle' ? [512, 1024] : [1024]) {
        const p = await b.newPage({ deviceScaleFactor: 1, viewport: { width: size, height: size } });
        await p.setContent(`<style>*{margin:0}body{background:transparent}svg{display:block;width:${size}px;height:${size}px}</style>${s}`);
        await p.screenshot({ path: `${out}/${name}-${size}.png`, omitBackground: true });
        await p.close();
      }
    }
  }
  await b.close();
})();
