  const NS = 'http://www.w3.org/2000/svg';
  const $ = (id) => document.getElementById(id);
  const lerp = (a, b, t) => a + (b - a) * t;
  const clamp = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
  const smooth = (t) => t * t * (3 - 2 * t);
  const plateau = (u) => (u < .3 ? smooth(u / .3) : u > .7 ? smooth((1 - u) / .3) : 1);
  const rr = (n, a) => { for (const k in a) n.setAttribute(k, typeof a[k] === 'number' ? a[k].toFixed(2) : a[k]); };
  const el = (tag, a, parent) => { const n = document.createElementNS(NS, tag); rr(n, a || {}); if (parent) parent.appendChild(n); return n; };
  const tf = (x0, y0, x, y, sx = 1, sy = 1) => `translate(${x.toFixed(2)} ${y.toFixed(2)}) scale(${sx.toFixed(3)} ${sy.toFixed(3)}) translate(${-x0} ${-y0})`;
  const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  const pick = { mark: 'badge', mwork: 'fade', rm: 'side', tell: 'yes' };
  const rmq = matchMedia('(prefers-reduced-motion: reduce)');
  const opts = { what: 'task', amber: 'deep', waits: 'on', get motion() { return rmq.matches ? 'reduce' : 'full'; } };
  const reduce = () => opts.motion === 'reduce';
  // ---------- Hyper as built (Hyper.swift, HyperPose.swift, HyperEffects.swift) ----------
  // Poses: the numbers round five's rig used. Waiting: a 3.6 s breath, a blink every 5.2 s, the dot floating, the scarf
  // swaying and the hands floating; one small movement every 20 to 60 s. Dictating: the recording pill, red dot, 11 bars.
  const BASE = { lie: 0, tilt: 0, dy: 0, eyeS: 1, happy: 0, wide: 1, lx: 0, ly: 0, turn: 0, pitch: 0, worry: 0, browUp: 0,
    mSmile: 1, mFlat: 0, mO: 0, mOpen: 0, dim: 0, orbit: 0 };
  const POSE = {
    idle: {},
    listening: { lie: 1, mSmile: 0 },
    working: { tilt: -5, lx: 2.6, ly: -2.6, pitch: .35, browUp: 1, mSmile: 0, mFlat: 1, orbit: 1 },
    done: { happy: 1, tilt: 4, dy: -1.5 },
    error: { eyeS: .62, worry: 1, mSmile: 0, mFlat: 1, dy: 3, dim: 1, ly: 2 },
    // Not built: round four's two states, redrawn in the built look (section 5). `side` is +1 when the card is right.
    new: (s) => ({ wide: 1.16, browUp: 1, mSmile: 0, mO: 1, lx: 2.4 * s, ly: -1.2, turn: .45 * s, tilt: 3 * s }),
    telling: (s) => ({ mSmile: 0, mOpen: 1, tilt: 4 * s, lx: 2 * s, turn: .55 * s, browUp: .4 }),
    look: (s) => ({ lx: 2.4 * s, turn: .5 * s }),
  };
  const GEST = {
    shake: { dur: .7, f: (u, g) => { g.rot = Math.sin(u * Math.PI * 5) * 4 * (1 - u); } },
    hop: { dur: .65, f: (u, g) => { g.y = -Math.abs(Math.sin(u * Math.PI * 2)) * (u < .5 ? 6 : 2.5); } },
    leanLeft: { dur: 1.4, f: (u, g) => { g.rot = -7.5 * plateau(u); } },
    leanRight: { dur: 1.4, f: (u, g) => { g.rot = 7.5 * plateau(u); } },
  };
  const KINDS = Object.keys(GEST);
  const G = {
    body: [{ x: 32, y: 28, width: 56, height: 74, rx: 28 }, { x: 8, y: 40, width: 104, height: 40, rx: 20 }],
    dot: [{ cx: 60, cy: 13, r: 6 }, { cx: 27, cy: 60, r: 7.5 }],
    t1: [{ x: 7, y: 52, width: 23, height: 9, rx: 4.5 }, { x: 14, y: 55.5, width: 12, height: 9, rx: 4.5 }],
    t2: [{ x: 15, y: 66, width: 16, height: 9, rx: 4.5 }, { x: 16, y: 55.5, width: 10, height: 9, rx: 4.5 }],
    gloss: [{ cx: 49, cy: 38, rx: 11, ry: 5 }, { cx: 52, cy: 45.5, rx: 26, ry: 3.2 }],
    spec: [{ cx: 45.5, cy: 36, rx: 5.4, ry: 2.3 }, { cx: 32, cy: 45, rx: 10, ry: 1.5 }],
    ground: [{ cx: 60, cy: 109, rx: 30, ry: 4.5 }, { cx: 60, cy: 88, rx: 50, ry: 4 }],
    contact: [{ cx: 60, cy: 106.5, rx: 24, ry: 3 }, { cx: 60, cy: 84, rx: 46, ry: 2.6 }],
  };
  const mix = (pair, t) => { const o = {}; for (const k in pair[0]) o[k] = lerp(pair[0][k], pair[1][k], t); return o; };
  // Tiny icons for what waits, in a box of about 8 units round (0, 0).
  const ICON = {
    task: '<path d="M-3 .2L-1 2.4L3.2-2.3" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>',
    meeting: '<rect x="-3.4" y="-2.8" width="6.8" height="6.2" rx="1.2" fill="none" stroke="#fff" stroke-width="1.3"/><path d="M-3.4-.6H3.4M-1.7-4V-1.9M1.7-4V-1.9" stroke="#fff" stroke-width="1.3" stroke-linecap="round"/>',
    other: '<circle r="2.3" fill="#fff"/>',   // something else waits: a plain dot, no meaning claimed
    connector: '<path d="M-1.6-4V-1.6M1.6-4V-1.6M-3.1-1.6H3.1V.4A3.1 3.1 0 0 1-3.1.4Z M0 3.4V4.6" fill="none" stroke="#fff" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>',
  };
  const BREATH = 3.2;   // R-12: three breaths of 3.2 s

  let tNow = 0, lvl = 0, lvlTick = 0;
  const all = [];

  class Hyper {
    constructor(host, size, o = {}) {
      this.host = host; this.size = size; this.o = o; this.state = 'idle'; this.prev = 'idle'; this.side = 1;
      this.p = { ...BASE }; this.fadeT = 1; this.vis = true;
      this.seed = Math.random() * 6; this.blinkAt = 1 + Math.random() * 4; this.blink = 0;
      this.hop = 0; this.shake = 0; this.spark = 0; this.orbit = -Math.PI / 2; this.wave = 0; this.talk = 0;
      this.gest = null; this.autoAt = 20 + Math.random() * 40;
      this.mark = o.mark || null; this.arriveT = 1e9; this.markShown = 0; this.speaking = false; this.phase = 0; this.lastLvl = -1; this.hf = false; this.hfPressed = false; this.hfShown = 0;
      this.build(); all.push(this);
    }
    get markKind() { return this.o.markKind || pick.mark; }
    get still() { return reduce() || !!this.o.still; }
    get rmStyle() { return this.o.rm || pick.rm; }
    get markOn() { return this.o.markOn ? this.o.markOn() : opts.waits === 'on'; }
    build() {
      const d = (this.div = document.createElement('div'));
      d.className = 'av' + (this.size === 96 ? ' real' : ''); d.style.setProperty('--s', this.size + 'px'); d._h = this;
      const s = el('svg', { viewBox: '0 0 120 120' }); d.appendChild(s);
      const r = (this.r = {});
      r.ring = el('circle', { cx: 60, cy: 60, r: 58.4, fill: 'none', stroke: '#8f74ff', 'stroke-width': 2.5, opacity: 0 }, s);   // today's stand-in: round the whole cell
      r.ground = el('ellipse', { fill: 'url(#ground)' }, s);
      r.contact = el('ellipse', { fill: 'url(#contact)' }, s);
      r.pose = el('g', {}, s);
      r.trails = el('g', {}, r.pose);
      r.t1 = el('rect', { fill: '#fff', 'fill-opacity': .5, stroke: '#8f74ff', 'stroke-opacity': .6, 'stroke-width': .7 }, r.trails);
      r.t2 = el('rect', { fill: '#fff', 'fill-opacity': .3, stroke: '#8f74ff', 'stroke-opacity': .6, 'stroke-width': .7 }, r.trails);
      r.hands = el('g', {}, r.pose);
      r.hl = el('circle', { fill: 'url(#ball)', stroke: 'url(#rim)', 'stroke-width': 1, filter: 'url(#drop)' }, r.hands);
      r.hr = el('circle', { fill: 'url(#ball)', stroke: 'url(#rim)', 'stroke-width': 1, filter: 'url(#drop)' }, r.hands);
      r.body = el('rect', { fill: 'url(#glassV)', filter: 'url(#drop)' }, r.pose);
      r.shade = el('rect', { fill: 'url(#shadeV)' }, r.pose);
      r.rim = el('rect', { fill: 'none', stroke: 'url(#rimV)', 'stroke-width': 1.6 }, r.pose);
      r.gloss = el('ellipse', { fill: '#fff', filter: 'url(#soft)', opacity: .7 }, r.pose);
      r.spec = el('ellipse', { fill: '#fff', opacity: .95 }, r.pose);
      r.dotLight = el('ellipse', { fill: 'url(#dotGlow)' }, r.pose);
      r.face = el('g', {}, r.pose);
      r.visor = el('rect', { height: 30, fill: 'url(#visor)' }, r.face);
      r.visorGloss = el('rect', { height: 15, fill: 'url(#visorGloss)' }, r.face);
      r.visorRim = el('rect', { height: 29, fill: 'none', stroke: 'url(#visorRim)', 'stroke-width': 1 }, r.face);
      r.cheek = [39.5, 80.5].map((x) => el('circle', { cx: x, cy: 81, r: 3.3, fill: '#c9bbff', opacity: .5 }, r.face));
      const clip = el('clipPath', { id: 'v' + all.length + '_' + Math.floor(Math.random() * 1e6) }, s);
      r.clip = el('rect', { height: 30 }, clip);
      r.look = el('g', { 'clip-path': `url(#${clip.id})` }, r.face);
      r.eyes = el('g', { filter: 'url(#glow)' }, r.look);
      r.eye = [51, 69].map((x) => { const g = el('g', {}, r.eyes);
        el('rect', { x: x - 3.5, y: 52.5, width: 7, height: 11, rx: 3.5, fill: 'url(#iris)' }, g);
        el('circle', { cx: x - 1.3, cy: 55.6, r: 1.45, fill: '#fff', opacity: .95 }, g);
        el('circle', { cx: x + 1.1, cy: 60, r: .65, fill: '#fff', opacity: .6 }, g); g._x = x; return g; });
      r.happy = el('g', {}, r.look);
      r.arc = [51, 69].map((x) => { const p = el('path', { d: `M${x - 5} 59.5 Q${x} 52.5 ${x + 5} 59.5`, stroke: 'url(#iris)', 'stroke-width': 3, fill: 'none', 'stroke-linecap': 'round' }, r.happy); p._x = x; return p; });
      r.brow = [['M46 49.5 Q51 47 56 49.5', 51], ['M64 49.5 Q69 47 74 49.5', 69]].map(([dd, x]) => { const p = el('path', { d: dd, stroke: '#c9bbff', 'stroke-width': 1.8, fill: 'none', 'stroke-linecap': 'round' }, r.look); p._x = x; return p; });
      r.mouth = el('g', {}, r.look);
      r.mSmile = el('path', { d: 'M55 66.5 Q60 71 65 66.5', stroke: '#c9bbff', 'stroke-width': 2.2, fill: 'none', 'stroke-linecap': 'round' }, r.mouth);
      r.mFlat = el('path', { d: 'M56 68 Q60 67 64 68', stroke: '#c9bbff', 'stroke-width': 2.2, fill: 'none', 'stroke-linecap': 'round' }, r.mouth);
      r.mO = el('ellipse', { cx: 60, cy: 67.5, rx: 2.2, ry: 2.7, fill: '#c9bbff' }, r.mouth);
      r.mOpen = el('path', { d: 'M56 66 Q60 73 64 66 Z', fill: '#c9bbff' }, r.mouth);
      r.bars = el('g', {}, r.pose);
      r.b = Array.from({ length: 11 }, (_, i) => el('rect', { width: 3.6, rx: 1.8, fill: i % 2 ? '#c9bbff' : '#8f74ff' }, r.bars));
      r.dotg = el('g', {}, r.pose);
      r.glow = el('circle', { fill: 'url(#dotGlow)' }, r.dotg);
      r.glowR = el('circle', { fill: 'url(#dotGlowR)' }, r.dotg);
      r.dot = el('circle', { fill: 'url(#dot)' }, r.dotg);
      r.dotR = el('circle', { fill: 'url(#dotR)' }, r.dotg);
      // Option A: a small ring round the dot. Option C: the dot grows into a disc with the icon.
      r.dring = el('circle', { fill: 'none', stroke: '#8f74ff', 'stroke-width': 1.6 }, r.dotg);
      r.dicon = el('g', {}, r.dotg);
      r.diconDisc = el('circle', { r: 8.6, fill: 'url(#markViolet)', stroke: '#fff', 'stroke-opacity': .7, 'stroke-width': .9 }, r.dicon);
      r.diconG = el('g', {}, r.dicon);
      // Option B (picked 5 December 2026, in amber): a mark by the head, top right, clear of the body, the dot and the hands.
      r.badge = el('g', {}, r.pose);
      r.badgeDisc = el('circle', { r: 8.2, fill: 'url(#markAmber-deep)', stroke: '#fff', 'stroke-width': 1.2, filter: 'url(#drop)' }, r.badge);
      r.badgeG = el('g', {}, r.badge);
      // Hands-free on Hyper's own pill (decided 5 December 2026), drawn from PR 515 (merged 5 December 2026): the ✕ where the red dot was,
      // the ✓ mirroring it, both dark circles (#26262b) about 19 pt across at 96 pt; the seven middle bars between them.
      r.hf = el('g', { opacity: 0 }, r.pose);
      el('circle', { cx: 27, cy: 60, r: 11.9, fill: '#26262b' }, r.hf);
      el('path', { d: 'M23.6 56.6L30.4 63.4M30.4 56.6L23.6 63.4', stroke: '#a1a1aa', 'stroke-width': 2, 'stroke-linecap': 'round' }, r.hf);
      r.hfOk = el('circle', { cx: 93, cy: 60, r: 11.9, fill: '#26262b' }, r.hf);
      r.hfTick = el('path', { d: 'M88.4 60.4L91.8 63.8L97.8 56.6', stroke: '#22c55e', 'stroke-width': 2.4, fill: 'none', 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, r.hf);
      r.spark = el('g', { opacity: 0 }, r.pose);
      el('path', { d: 'M97 23L98.8 28.2L104 30L98.8 31.8L97 37L95.2 31.8L90 30L95.2 28.2Z', fill: '#ffe27a', filter: 'url(#glow)' }, r.spark);
      el('circle', { cx: 106, cy: 39, r: 1.6, fill: '#fff' }, r.spark);
      this.host.appendChild(d);
    }
    place(x, y) { this.x = x; this.y = y; this.div.style.left = x + 'px'; this.div.style.top = y + 'px'; }
    set(state, side) {
      if (side) this.side = side;
      if (state === this.state) return;
      this.prev = this.state; this.state = state; this.fadeT = this.still ? 0 : 1;
      if (this.still) return;
      if (state === 'done') { this.hop = 1; this.spark = 1; }
      if (state === 'error') this.shake = 1;
      if (state === 'new' && this.tellStyle === 'yes') this.hop = 1;
      if (state === 'telling' && this.tellStyle === 'yes') this.talk = 2.2;
      if (state === 'listening') { this.gest = null; this.wave = 0; }
    }
    get tellStyle() { return this.o.tell || pick.tell; }
    arrive(scale = 1) { this.arriveT = 0; this.arriveScale = scale; }
    hover() { if (this.state === 'idle' && !this.still) this.wave = 1; }
    gesture(k) { if (!this.still && this.state === 'idle') this.gest = { kind: k, t: 0 }; }
    poseFor(st) {
      let ps = POSE[st];
      if ((st === 'new' || st === 'telling')) { const style = this.tellStyle; if (style === 'none') return {}; if (style === 'quiet') ps = POSE.look; }
      return typeof ps === 'function' ? ps(this.side) : ps || {};
    }
    tick(dt) {
      const r = this.r, still = this.still, t = tNow;
      let st = this.state;
      if (this.fadeT < 1) { this.fadeT = still ? Math.min(1, this.fadeT + dt / .36) : 1; if (this.fadeT < .5) st = this.prev; this.div.style.opacity = Math.abs(1 - 2 * this.fadeT).toFixed(2); }
      const target = { ...BASE, ...this.poseFor(st) };
      if (st === 'telling' && this.talk <= 0) { target.mOpen = 0; target.mSmile = 1; }
      // The small movement while waiting: one, every 20 to 60 s at random (a one-shot timer natively).
      if (st === 'idle' && !still && !this.o.noAuto) { this.autoAt -= dt; if (this.autoAt <= 0) { this.gesture(KINDS[Math.floor(Math.random() * KINDS.length)]); this.autoAt = 20 + Math.random() * 40; } }
      const g = { rot: 0, x: 0, y: 0 };
      if (this.gest) { const def = GEST[this.gest.kind]; this.gest.t += dt; const u = clamp(this.gest.t / def.dur); def.f(u, g); if (u >= 1 || still || this.state !== 'idle') { this.gest = null; g.rot = g.x = g.y = 0; } }
      const p = this.p, kk = still ? 1 : 1 - Math.exp(-dt * 11);
      for (const k in target) p[k] = lerp(p[k], target[k], k === 'lie' && !still ? 1 - Math.exp(-dt * 9) : kk);
      // Blink every 5.2 s (the built loop); the breath, dot, scarf and hands on a 3.6 s loop.
      const L = smooth(clamp(p.lie)), up = 1 - L;
      if (!still && L < .3 && st !== 'error') { this.blinkAt -= dt; if (this.blinkAt <= 0) { this.blink = 1; this.blinkAt = 5.2; } }
      this.blink = Math.max(0, this.blink - dt * 7);
      const blinkS = 1 - Math.sin(this.blink * Math.PI) * .92;
      const w = (2 * Math.PI) / 3.6, breath = still ? 0 : Math.sin(t * w + this.seed);
      const fl = still ? 0 : Math.sin(t * w + this.seed - .7);
      this.hop = Math.max(0, this.hop - dt * 1.9); this.shake = Math.max(0, this.shake - dt * 2.2);
      this.spark = Math.max(0, this.spark - dt * .7); this.wave = Math.max(0, this.wave - dt / 1.1); this.talk = Math.max(0, this.talk - dt);
      if (still) this.hop = this.shake = this.wave = this.talk = 0;
      const hopY = -Math.sin(clamp(1 - this.hop) * Math.PI) * 7 * (this.hop > 0 ? 1 : 0);
      const shakeX = Math.sin(t * 40) * 2.2 * this.shake;
      const turn = clamp(p.turn, -1, 1) * up, pitch = clamp(p.pitch, -1, 1) * up;
      const tilt = p.tilt * up + g.rot, lift = hopY + g.y;

      const body = mix(G.body, L);
      [r.body, r.shade].forEach((n) => rr(n, body));
      rr(r.rim, { x: body.x + .6, y: body.y + .6, width: body.width - 1.2, height: body.height - 1.2, rx: body.rx - .6 });
      const gl = mix(G.gloss, L), sp = mix(G.spec, L), slide = -tilt * .45;
      rr(r.gloss, { ...gl, cx: gl.cx + slide * .5 });
      rr(r.spec, { ...sp, cx: sp.cx + slide, cy: sp.cy + Math.abs(tilt) * .1 - pitch * 1.2, transform: `rotate(${(-28 * up).toFixed(1)} ${(sp.cx + slide).toFixed(1)} ${sp.cy.toFixed(1)})` });
      const gr = mix(G.ground, L), air = 1 + lift / 14;
      rr(r.ground, { ...gr, cx: gr.cx + 3, rx: gr.rx * 1.04, opacity: air * .8 });
      const ct = mix(G.contact, L); rr(r.contact, { ...ct, rx: ct.rx * air, cx: ct.cx + g.x, opacity: clamp(air * air) });
      const sx = 1 - Math.abs(turn) * .035;
      r.pose.setAttribute('transform', `translate(${(shakeX + g.x).toFixed(2)} ${(p.dy * up + lift + breath * -.55 * up - .55 * up).toFixed(2)}) rotate(${tilt.toFixed(2)} 60 102) translate(60 102) skewY(${(turn * 1.6).toFixed(2)}) scale(${sx.toFixed(4)} 1) translate(-60 -102)`);

      const t1 = mix(G.t1, L), t2 = mix(G.t2, L), sway = (still ? 0 : (Math.sin(t * w + this.seed - 1.1) + 1) * .75) * up;
      [[r.t1, t1], [r.t2, t2]].forEach(([n, q]) => { rr(n, { ...q, x: q.x - turn * 4 - sway, opacity: clamp(1 - L * 1.6) }); });
      r.hands.setAttribute('opacity', clamp(1 - L * 2).toFixed(2));
      // The hover wave: the left hand lifts and waves twice (1.1 s, as built).
      const wu = 1 - this.wave, wv = this.wave > 0 ? [0, -12, -9, -12, -9, 0] : null;
      let wy = 0; if (wv) { const f = wu * 5, i = Math.min(4, Math.floor(f)); wy = lerp(wv[i], wv[i + 1], smooth(f - i)); }
      const hl = { cx: 19 + turn * 4, cy: 80 + (fl + 1) * .8 + wy, r: 7 * (1 + turn * .12) }, hr = { cx: 101 + turn * 4, cy: 80 + (fl + 1) * .8, r: 7 * (1 - turn * .12) };
      rr(r.hl, hl); rr(r.hr, hr);

      let vx = 38 + turn * 5, vw = 44, vy = 44 - pitch * 3, fy = -pitch * 4.2;
      const ex = [51, 69].map((x) => x + turn * 7.5), mx = 60 + turn * 7, cxs = [39.5, 80.5].map((x) => x + turn * 5);
      r.face.setAttribute('opacity', clamp(1 - L * 2.2).toFixed(2));
      rr(r.visor, { x: vx, y: vy, width: vw, rx: 15 }); rr(r.clip, { x: vx, y: vy, width: vw, rx: 15 });
      rr(r.visorGloss, { x: vx, y: vy, width: vw, rx: 7.5 }); rr(r.visorRim, { x: vx + .5, y: vy + .5, width: vw - 1, rx: 14.5 });
      r.cheek.forEach((n, i) => rr(n, { cx: cxs[i], cy: 81 - pitch * 2.4 }));
      const lx = p.lx, ly = p.ly, eyeY = 58 + fy + ly, ey = p.eyeS * blinkS;
      r.eye.forEach((n, i) => n.setAttribute('transform', tf(n._x, 58, ex[i] + lx, eyeY, p.wide, ey * p.wide)));
      r.arc.forEach((n, i) => n.setAttribute('transform', tf(n._x, 58, ex[i] + lx, eyeY, 1, 1)));
      r.eyes.setAttribute('opacity', (1 - p.happy).toFixed(2)); r.happy.setAttribute('opacity', p.happy.toFixed(2));
      const bu = p.browUp, wo = p.worry;
      r.brow.forEach((n, i) => { const sgn = i ? 1 : -1, x = n._x;
        n.setAttribute('opacity', clamp(bu + wo).toFixed(2));
        n.setAttribute('transform', `translate(${(ex[i] - x + lx * .5).toFixed(2)} ${(fy + ly * .4 - bu * (i ? 2.2 : 1.5)).toFixed(2)}) rotate(${(sgn * wo * 14 - (i ? bu * 8 : 0)).toFixed(1)} ${x} 49)`); });
      r.mouth.setAttribute('transform', tf(60, 67, mx + lx * .4, 67 + fy + ly * .5, 1, 1));
      const flap = this.talk > 0 ? .35 + .65 * Math.abs(Math.sin(t * 9) * Math.sin(t * 3.1 + 1)) : 1;
      r.mSmile.setAttribute('opacity', p.mSmile.toFixed(2)); r.mFlat.setAttribute('opacity', p.mFlat.toFixed(2));
      r.mO.setAttribute('opacity', p.mO.toFixed(2));
      r.mOpen.setAttribute('opacity', p.mOpen.toFixed(2)); r.mOpen.setAttribute('transform', `translate(60 66) scale(1 ${flap.toFixed(2)}) translate(-60 -66)`);

      // The dot: floats a beat behind the breath; circles the head while working; the pill's red eye while dictating.
      this.hfShown = still ? (this.hf ? 1 : 0) : this.hfShown + ((this.hf ? 1 : 0) - this.hfShown) * (1 - Math.exp(-dt * 10));
      const hfK = clamp((L - .5) * 2) * this.hfShown;
      r.hf.setAttribute('opacity', hfK.toFixed(2));
      rr(r.hfOk, { fill: this.hfPressed ? '#33333a' : '#26262b' });   // the pointer on ✓ lightens it (PR 515's hover)
      const dpos = mix(G.dot, L);
      let dx = 0, dyy = (fl - 1) * 1.2 * up;
      if (p.orbit > .02 && still) { if (this.rmStyle === 'side') { dx = 34 * p.orbit; dyy += 18 * p.orbit; } }   // Reduce motion: as built the dot stays at rest; B holds it beside the head, up and to the right
      else if (p.orbit > .02) { this.orbit += dt * 3.4; dx = Math.cos(this.orbit) * 30 * p.orbit; dyy += (Math.sin(this.orbit) * 9 + 6) * p.orbit; } else this.orbit = -Math.PI / 2;
      const behind = !still && p.orbit > .5 && Math.sin(this.orbit) < -.2;
      r.dotg.setAttribute('transform', `translate(${dx.toFixed(2)} ${dyy.toFixed(2)})`);
      r.dotg.style.opacity = (behind ? .55 : 1) * (1 - p.dim * .55) * (1 - hfK);   // hands-free: the ✕ takes the dot's place
      // The voice: one level, set at most 30 times a second; each setting draws the 11 bars once (as built: each bar on its own beat).
      if (st === 'listening' && this.speaking && lvlTick !== this.lastLvl) { this.lastLvl = lvlTick; this.phase += .42; }
      const lv = st === 'listening' && this.speaking ? lvl : 0;
      r.bars.setAttribute('opacity', clamp((L - .45) * 2.4).toFixed(2));
      if (L > .4) r.b.forEach((b, i) => {
        const u = i / 10, env = .45 + .55 * Math.sin(Math.PI * (.08 + u * .84));
        const jig = still ? .5 : .35 + .65 * Math.abs(Math.sin(this.phase * (1.5 + i * .17) + i * 1.9));
        const h = 5 + (still ? (this.speaking ? .5 : 0) : lv) * 22 * env * jig;
        // Hands-free: the seven middle bars only, between the ✕ and the ✓.
        const mid = i >= 2 && i <= 8, hx = 42 + (i - 2) * 6;
        rr(b, { x: lerp(45 + u * 54, mid ? hx : 45 + u * 54, hfK) - 1.8, y: 60 - h / 2, height: h, opacity: mid ? 1 : 1 - hfK });
      });

      // The mark when something waits (section 1). Its moment: three breaths of 3.2 s, then still.
      const kind = this.markKind, on = this.markOn ? 1 : 0;
      this.markShown += (on - this.markShown) * (1 - Math.exp(-dt * 8));   // with Reduce motion a fade, with no pop or pulses
      const sc = this.arriveScale || 1;
      this.arriveT += dt / sc;
      const a = this.arriveT, br = !still && on && a < 3 * BREATH ? (1 - Math.cos((2 * Math.PI * a) / BREATH)) / 2 : 0;
      const pop = !still && on && a < .45 ? Math.sin((a / .45) * Math.PI) * .25 : 0;
      const ms = this.markShown * up;
      const showIcon = kind === 'icon' ? ms : 0;
      const dr = dpos.r * (1 + lv * .12) * (1 - showIcon * .2);
      [r.dot, r.dotR].forEach((n) => rr(n, { cx: dpos.cx, cy: dpos.cy, r: dr }));
      r.dotR.setAttribute('opacity', L.toFixed(2)); r.dot.setAttribute('opacity', (1 - L).toFixed(2));
      const glowBoost = kind === 'dot' || kind === 'icon' ? ms * (.45 + br * .6) : 0;
      [r.glow, r.glowR].forEach((n) => rr(n, { cx: dpos.cx, cy: dpos.cy, r: dpos.r * (1.9 + lv * 1.1 + glowBoost * 1.6) }));
      r.glow.setAttribute('opacity', ((1 - p.dim) * (.8 + glowBoost * .5) * (1 - L)).toFixed(2));
      r.glowR.setAttribute('opacity', ((1 - p.dim) * (.8 + lv * .6) * L).toFixed(2));
      rr(r.dotLight, { cx: 60 + dx * .35, cy: 33, rx: 15, ry: 5, opacity: clamp((1 - p.dim) * up * (behind ? .3 : .75)) });
      // Today's stand-in: a ring round the whole cell (opacity breaths, as Bubble.swift's placeholder).
      const ringA = kind === 'today' ? ms * (1 - br * .65) : 0;
      r.ring.setAttribute('opacity', ringA.toFixed(2));
      // A: the ring round the dot.
      const dA = kind === 'dot' ? ms : 0;
      rr(r.dring, { cx: dpos.cx, cy: dpos.cy, r: 10.5 + br * 2.6, opacity: dA * (1 - br * .45), 'stroke-width': 1.6 });
      // C: the dot becomes the icon.
      r.dicon.setAttribute('opacity', showIcon.toFixed(2));
      r.dicon.setAttribute('transform', `translate(${dpos.cx} ${dpos.cy}) scale(${(still ? 1 : showIcon * (1 + br * .12 + pop)).toFixed(3)})`);   // with Reduce motion opacity only
      // B: the amber mark, popping in and pulsing.
      const wTarget = this.state === 'working' ? 1 : 0;   // 1b B: the mark fades while working
      this.workK = wTarget && up < .99 ? 1 : (this.workK || 0) + (wTarget - (this.workK || 0)) * (1 - Math.exp(-dt * 8));   // from the pill: hidden at once, so it never flashes as Hyper stands up
      const workFade = (this.o.mwork || pick.mwork) === 'fade' ? 1 - this.workK : 1;
      const bB = kind === 'badge' ? ms * workFade : 0;
      r.badge.setAttribute('opacity', bB.toFixed(2));
      r.badge.setAttribute('transform', `translate(89 22) scale(${(still ? 1 : bB * (1 + br * .14 + pop)).toFixed(3)})`);   // with Reduce motion opacity only
      const what = this.o.what || opts.what;
      const amber = this.o.amber || opts.amber || 'deep';   // until one is chosen, the recommended one
      if (this._amber !== amber) { this._amber = amber; r.badgeDisc.setAttribute('fill', `url(#markAmber-${amber})`); }
      if (this._what !== what) { this._what = what; r.badgeG.innerHTML = ICON[what]; r.diconG.innerHTML = ICON[what]; }
      r.spark.setAttribute('opacity', (this.spark > 0 ? Math.sin(this.spark * Math.PI) : 0).toFixed(2));
      r.spark.setAttribute('transform', `${kind === 'badge' && ms > .5 ? 'translate(120 0) scale(-1 1) ' : ''}translate(97 30) rotate(${((1 - this.spark) * 50).toFixed(1)}) scale(${(.6 + (1 - this.spark) * .6).toFixed(2)}) translate(-97 -30)`);
    }
  }

  // A made-up voice: syllables in bursts, with short pauses (the real level comes from the microphone).
  function voice(t) {
    const phrase = (Math.sin(t * .9) + 1) / 2 > .08 ? 1 : .15;
    const syl = Math.pow(Math.abs(Math.sin(t * 5.3) * Math.sin(t * 2.1 + 1.3)), .7);
    return clamp((.2 + .8 * syl) * phrase * (.75 + .25 * Math.sin(t * 13.1)) * .95);
  }



  const seg = (t, a, b) => clamp((t - a) / (b - a)), ease = (t, a, b) => smooth(seg(t, a, b));
  const arc = (t, a, b) => Math.sin(seg(t, a, b) * Math.PI);
  const between = (t, a, b, r = .25) => Math.min(ease(t, a, a + r), 1 - ease(t, b - r, b));   // up, hold, down
  const P2 = (x, y) => ({ x, y });
  const mixP = (a, b, u) => P2(lerp(a.x, b.x, u), lerp(a.y, b.y, u));
  const HL = P2(19, 80), HR = P2(101, 80), MARK = P2(89, 22), DOT = P2(60, 13);
  const at = (n, x, y, rot = 0, s = 1, o = 1) => { n.setAttribute('transform', `translate(${x.toFixed(2)} ${y.toFixed(2)}) rotate(${rot.toFixed(1)}) scale(${s.toFixed(3)})`); n.setAttribute('opacity', clamp(o).toFixed(2)); };
  const PROP = {
    bell: (g) => { const e = el('g', {}, g); el('circle', { cy: 8.5, r: 2.6, fill: '#b86204' }, e); el('path', { d: 'M-8 7C-6 4-6.5-7 0-8C6.5-7 6 4 8 7Z', fill: '#f0a040', stroke: '#b86204', 'stroke-width': 1.1, 'stroke-linejoin': 'round' }, e); el('circle', { cy: -9.5, r: 1.8, fill: '#b86204' }, e); return e; },
    note: (g) => { const e = el('g', {}, g); el('rect', { x: -12, y: -13, width: 24, height: 26, rx: 2.5, fill: '#ffe27a', stroke: '#b86204', 'stroke-width': .9 }, e);
      e.lines = [-6, 0, 6].map((y) => el('path', { d: `M-7 ${y}H7`, stroke: '#7a4a05', 'stroke-width': 1.7, 'stroke-linecap': 'round', 'stroke-dasharray': 14 }, e)); return e; },
    pencil: (g) => { const e = el('g', {}, g); el('path', { d: 'M0 0L2-4L12-14L15-11L5-1Z', fill: '#7c5cff', stroke: '#fff', 'stroke-width': .8 }, e); return e; },
    lines: (g) => { const e = el('g', {}, g); el('path', { d: 'M-13-7Q-16 0-13 7M13-7Q16 0 13 7', fill: 'none', stroke: '#f0a040', 'stroke-width': 1.8, 'stroke-linecap': 'round' }, e); return e; },
  };
  const HAPPY = { happy: 1, mSmile: 1 }, WOW = { browUp: 1, mSmile: 0, mO: 1, wide: 1.12 };
  const toMark = (h, n, from, t, a, b) => { const u = ease(t, a, b), p = mixP(from, MARK, u); at(n, p.x + (from.y > 60 ? arc(t, a, b) * 26 : 0), p.y - arc(t, a, b) * 6, 0, lerp(1, .5, u), t < b ? 1 : 0); if (t >= b) h.flag = true; };
  const ACTS = {
    // <!-- needs 1276: bell --> with the speech bubble that comes with it
    bell: { dur: 3.2, key: .9, init: (h) => { h.e = PROP.bell(h.hold); h.w = PROP.lines(h.hold); }, f: (t, c, h) => {
      const k = between(t, 0, 3, .3), ring = between(t, .35, 1.25, .12) + between(t, 1.65, 2.55, .12), p = mixP(HR, P2(98, 50), k); c.front = true; c.hr = p;
      at(h.e, p.x, p.y - 11, Math.sin(t * 24) * 24 * ring, 1, k); at(h.w, p.x, p.y - 11, 0, 1 + .12 * Math.sin(t * 24), ring * .9);
      c.y -= (arc(t, .3, .7) + arc(t, 1.6, 2)) * 6; c.rot += Math.sin(t * 24) * 1.2 * ring; Object.assign(c.pose, { mSmile: 0, mOpen: 1, browUp: 1, turn: .2 }); if (t > 2.7) h.flag = true; } },
    // <!-- needs 1276: note -->
    jot: { dur: 3.2, key: 1.3, init: (h) => { h.e = PROP.note(h.hold); h.w = PROP.pencil(h.hold); }, f: (t, c, h) => {
      const k = between(t, 0, 2.5, .4), w = between(t, .4, 1.7, .1); c.front = true; c.hl = mixP(HL, P2(44, 88), k); const wx = Math.sin(t * 19) * 5 * w; c.hr = mixP(HR, P2(74 + wx, 82 + seg(t, .4, 1.7) * 10), k);
      if (t < 2.1) at(h.e, 59, 86, -4, .3 + .7 * k, k); else toMark(h, h.e, P2(59, 86), t, 2.1, 2.55);
      at(h.w, 66 + wx, 79 + seg(t, .4, 1.7) * 12, 0, .95, t < 1.9 ? k : 0); h.e.lines.forEach((n, i) => n.setAttribute('stroke-dashoffset', (14 * (1 - seg(t, .45 + i * .42, .8 + i * .42))).toFixed(1)));
      Object.assign(c.pose, t < 1.8 ? { ly: 2.8, lx: .6, pitch: -.4, mSmile: 0, mFlat: 1 } : HAPPY); } },
    // <!-- needs 1276: swing --> the landing that ends it
    land: { dur: .8, key: .7, init: () => {}, f: (t, c) => { c.sy *= 1 - .16 * arc(t, 0, .28) + .06 * arc(t, .28, .55); c.sx *= 1 + .1 * arc(t, 0, .28); Object.assign(c.pose, HAPPY); } },
  };
  class Hyper7 extends Hyper {
    build() {
      super.build(); const r = this.r, s = this.div.firstChild; this.flag = false; this.o.markOn = () => this.flag && !this.quiet; this.o.noAuto = true;
      r.act = el('g', {}); s.insertBefore(r.act, r.pose); r.act.appendChild(r.pose);
      this.hold = el('g', {}, r.pose); this.air = el('g', {}, s); this.actPose = null; this.panel = 0;
    }
    poseFor(st) { return { ...super.poseFor(st), ...(this.actPose || {}) }; }
    play(name) { this.stop(); const a = ACTS[name]; if (this.still && a.rare) return; this.act = a; this.actT = 0; a.init(this); if (this.still) this.fadeIn = 0; }
    stop() { this.act = null; this.actPose = null; this.fived = false; this.panel = 0; this.hold.replaceChildren(); this.air.replaceChildren(); }
    clear() { this.stop(); this.fadeIn = 1; this.div.style.opacity = ''; this.flag = false; this.set('idle'); this.gest = null; }
    get busy() { return !!this.act; }
    tick(dt) {
      let c = null; const r = this.r;
      if (this.act) { this.actT += dt; if (!this.act.loop && this.actT > this.act.dur) { if (this.still) { const q = this.blank(); this.act.f(this.act.dur, q, this); } this.stop(); } }
      if (this.act) { c = this.blank(); this.act.f(this.still ? this.act.key : this.actT, c, this); this.actPose = c.pose; }
      else if (this.held) { c = this.blank(); const s = this.held; c.pivot = 26; c.rot = s.rot; c.hl = mixP(HL, P2(17, 50), 1); c.hr = mixP(HR, P2(103, 50), 1); Object.assign(c.pose, WOW); this.actPose = c.pose; if (this.still) { c = null; this.actPose = null; } }
      else if (this.near) { c = this.blank(); lookTo(c, this.near.x, this.near.y); this.actPose = c.pose; } else this.actPose = null;
      super.tick(dt); c = c || this.blank();
      const wantFront = !!c.front; if (wantFront !== this.front) { this.front = wantFront; if (wantFront) r.pose.appendChild(r.hands); else r.pose.insertBefore(r.hands, r.body); }
      if (!this.still && Math.abs(((c.rot + 180) % 360 + 360) % 360 - 180) < 30) { const rise = Math.max(0, -c.y + (c.sy - 1) * 89 - 1); if (rise) { const d = c.dot || P2(0, 0); if (d.y > -8 && d.y < 6) c.dot = P2(d.x, d.y + rise); } }   // the dot never leaves the window
      const py = c.pivot; r.act.setAttribute('transform', `translate(${c.x.toFixed(2)} ${c.y.toFixed(2)}) rotate(${c.rot.toFixed(2)} 60 ${py}) translate(60 ${py === 65 ? 65 : 102}) scale(${c.sx.toFixed(3)} ${c.sy.toFixed(3)}) translate(-60 ${py === 65 ? -65 : -102})`);
      if (c.hl) rr(r.hl, { cx: c.hl.x, cy: c.hl.y }); if (c.hr) rr(r.hr, { cx: c.hr.x, cy: c.hr.y, r: 7 * c.hrS });
      if (c.dot || c.dotS !== 1) { const d = c.dot || P2(0, 0); r.dotg.setAttribute('transform', `translate(${d.x.toFixed(2)} ${d.y.toFixed(2)}) translate(60 13) scale(${c.dotS.toFixed(2)}) translate(-60 -13)`); r.dotg.style.opacity = 1; }
      const airK = clamp(1 + c.y / 18); if (c.y) { r.contact.setAttribute('opacity', (airK * airK).toFixed(2)); r.ground.setAttribute('opacity', (airK * .8).toFixed(2)); }
      if (this.fadeIn < 1) { this.fadeIn = Math.min(1, this.fadeIn + dt / .3); this.div.style.opacity = this.fadeIn.toFixed(2); }
      if (this.mini) { this.mini.style.opacity = this.panel; this.mini.style.transform = this.still ? 'none' : `scale(${(.94 + .06 * this.panel).toFixed(3)})`; }
    }
    blank() { return { x: 0, y: 0, rot: 0, sx: 1, sy: 1, pivot: 102, pose: {}, hrS: 1, dotS: 1 }; }
  }
