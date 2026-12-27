(() => {
'use strict';
// ---------- Facts that can change, in one place (checked 25 December 2026) ----------
const FACTS = {
  checked: '25 December 2026',
  hear: { time: 'About two minutes.', recommended: 'speechmatics', others: ['assemblyai', 'openai'] },
  tidy: { time: 'A little over a minute.', recommended: 'groq', others: ['openai'] },
  services: {
    speechmatics: { name: 'Speechmatics', offer: 'Free to start: $100 of credit, lasts 12 months, no card.', steps: ['Sign up', 'Projects > API keys', 'Create new key', 'Copy it'] },
    groq: { name: 'Groq', offer: 'Free plan: about 100 dictations a day for now.', steps: ['Sign up', 'API Keys', 'Create a key', 'Copy it'],
      extra: 'If you reach the limit, HyperMe can use another service. You can add another in Settings.' },
    assemblyai: { name: 'AssemblyAI', offer: '$50 of credit. Free accounts cannot opt out of training on your audio.', steps: ['Sign up', 'API keys', 'Create a key', 'Copy it'] },
    openai: { name: 'OpenAI', offer: 'Prepaid, from $5. One key does both jobs.', steps: ['Sign up', 'Add credit, from $5', 'Create a key', 'Copy it'] },
  },
};
const SAID = { raw: 'Lunch with Ana is on Friday, um, no, Thursday at one.', um: 'Friday, um, no, ', clean: 'Lunch with Ana is on Thursday at one.' };
const TASK = 'Water the plants';

const steps = [
  { id: 'hello', title: 'Hello', seconds: 10 },
  { id: 'carry', title: 'Carry Hyper to its place', seconds: 15 },
  { id: 'mic', title: 'Microphone', seconds: 10, setup: true },
  { id: 'notice', title: 'Notice the key', seconds: 25, setup: true },
  { id: 'hearkey', title: 'A key for hearing you', seconds: 90, setup: true },
  { id: 'dictate', title: 'First dictation', seconds: 25 },
  { id: 'paste', title: 'Paste where you type', seconds: 25, setup: true },
  { id: 'tidykey', title: 'A key for tidying', seconds: 75, setup: true },
  { id: 'word', title: 'Correct a name', seconds: 30, optional: true },
  { id: 'ask', title: 'Ask for a task', seconds: 25 },
  { id: 'back', title: 'Hyper comes back', seconds: 25 },
  { id: 'end', title: 'What to say next', seconds: 15 },
].map((s) => ({ optional: false, setup: false, enabled: !s.optional, ...s }));
const at = (id) => steps.findIndex((s) => s.id === id);

const $ = (id) => document.getElementById(id);
const stage = $('stage'), stack = $('stack'), box = $('say'), card = $('card'), note = $('note'), sims = $('sims');
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
const speed = location.hash.includes('selftest') ? .04 : 1;

let S, cur = null, timers = [], talk = null, holding = 0, busy = false, range = null, paused = false, over = false;
const fresh = () => ({ mic: false, notice: false, hear: false, paste: false, tidy: false, copyOnly: false, words: null, task: null, example: false, svc: {}, home: false });
const later = (f, ms) => { const t = setTimeout(f, ms * speed); timers.push(t); return t; };

// ---------- Hyper ----------
const hyper = new Hyper7(stage, 96, { what: 'task' });
const av = hyper.div; let size = 96, side = 'left';
av.setAttribute('role', 'button'); av.tabIndex = 0; av.setAttribute('aria-label', 'Hyper. Arrow keys move it.');
stage.insertBefore(av, stack);
const W = () => stage.clientWidth, H = () => stage.clientHeight;
const homeAt = () => ({ x: W() - 96 - 10, y: Math.round(H() * .56) });
function put(x, y, s = 96, glide = false) { if (hyper.x === undefined) glide = false; size = s; av.classList.toggle('glide', glide); av.style.setProperty('--s', s + 'px'); hyper.place(clamp(x, 0, W() - s), clamp(y, 28, H() - s)); arrange(); if (glide) setTimeout(() => av.classList.remove('glide'), 400); }
const goHome = (glide) => { const h = homeAt(); S.home = true; put(h.x, h.y, 96, glide); };

// The bubble opens on the side with room and keeps its tail on Hyper's body.
function arrange() {
  if (hyper.x === undefined) return;
  const mid = hyper.x + size / 2, w = stack.offsetWidth, h = stack.offsetHeight, roomR = W() - hyper.x - size - 12;
  side = mid > W() / 2 + 2 && hyper.x > w + 24 ? 'left' : roomR > w + 12 ? 'right' : 'left';
  stack.className = side;
  const over = side === 'left' && hyper.x < w + 24;           // no room beside it: above or below
  const x = side === 'left' ? hyper.x - 12 - w : hyper.x + size + 12, body = hyper.y + size * .56;
  let y = body - h * .55; if (over) y = hyper.y > h + 44 ? hyper.y - h - 8 : hyper.y + size + 8;
  y = clamp(y, 40, Math.max(40, H() - h - 16));
  stack.style.left = clamp(x, 12, Math.max(12, W() - w - 12)) + 'px'; stack.style.top = y + 'px';
  const tail = $('tail'); if (tail) { tail.style.display = over ? 'none' : ''; tail.style.top = clamp(body - y - box.offsetTop - 8, 20, box.offsetHeight - 36) + 'px'; }
  box.style.setProperty('--ox', side === 'left' ? '100%' : '0%');
  const r = av.getBoundingClientRect(), left = r.left + r.width / 2 > W() / 2;
  for (const n of sims.children) { const sw = n.offsetWidth; n.style.left = (left ? clamp((hyper.x - stack.offsetWidth - sw) / 2, 24, W() - sw - 24) : clamp(W() - sw - 80, 24, W())) + 'px'; n.style.top = clamp((H() - n.offsetHeight) / 2 - 20, 44, H()) + 'px'; }
  const sp = homeAt(); $('spot').style.left = sp.x - 4 + 'px'; $('spot').style.top = sp.y - 4 + 'px';
}
new ResizeObserver(arrange).observe(stack);
addEventListener('resize', () => { if (cur === 'hello' && !over) hello0(); else if (S.home) goHome(); else arrange(); caret(); });

// ---------- The bubble ----------
const tailSvg = '<svg id="tail" viewBox="0 0 9 16" aria-hidden="true"><path d="M0 0L7.4 7.2Q8.4 8 7.4 8.8L0 16"/></svg>';
function say(o) {
  hyper.quiet = true;
  box.className = 'dark' + (o.cls ? ' ' + o.cls : ''); box.hidden = false;
  box.innerHTML = `<h1 id="sayT">${o.t}</h1>${o.p ? `<p id="sayP">${o.p}</p>` : ''}${o.html || ''}${o.hint ? `<p class="fine">${o.hint}</p>` : ''}<div class="acts"></div>${o.fine ? `<p class="fine">${o.fine}</p>` : ''}${o.strip ? '<div class="strip"><i></i></div>' : ''}${tailSvg}`;
  const acts = box.querySelector('.acts');
  (o.acts || []).forEach((a) => acts.append(btn(a.l, a.f, a.main ? 'main' : '', a.k))); if (!acts.children.length) acts.remove();
  if (o.foot) { const f = document.createElement('div'); f.className = 'foot'; if (o.foot !== 'later') f.append(btn('Skip this', skip, 'quiet')); else f.append(document.createElement('span')); const on = steps.filter((x) => x.enabled), c = document.createElement('span'); c.className = 'count'; c.textContent = `${on.findIndex((x) => x.id === cur) + 1} of ${on.length}`; f.append(c); f.append(btn('Finish later', finishLater, 'quiet')); box.insertBefore(f, $('tail')); }
  box.style.animation = 'none'; void box.offsetWidth; box.style.animation = '';
  $('live').textContent = box.querySelector('h1').textContent + '. ' + (box.querySelector('p')?.textContent || '');
  if (o.focus !== false) (box.querySelector('.fn') || box.querySelector('.main'))?.focus({ preventScroll: true });
  arrange(); caret();
}
function btn(l, f, cls = '', k) { const b = document.createElement('button'); b.type = 'button'; b.className = cls; b.innerHTML = l + (k ? `<kbd>${k}</kbd>` : ''); b.onclick = f; return b; }
const words = (t, p) => { box.querySelector('h1').textContent = t; const q = $('sayP'); if (q) q.textContent = p; $('live').textContent = t + '. ' + p; };
const hush = () => { box.hidden = true; box.innerHTML = ''; hyper.quiet = false; };
const next = { l: 'Go on', main: true, f: () => advance() };

// ---------- The note ----------
const seedNote = () => { note.innerHTML = '<h2>Friday</h2><p>Pick up the parcel after work</p><p>Send Ana the photos</p><p><br></p>'; range = null; };
document.addEventListener('selectionchange', () => { const s = getSelection(); if (s.rangeCount && note.contains(s.anchorNode) && s.anchorNode !== note) { range = s.getRangeAt(0).cloneRange(); caret(); } });
note.addEventListener('blur', () => caret()); note.addEventListener('focus', () => caret()); note.addEventListener('scroll', () => caret());
const blockOf = (n) => { while (n && n.parentNode !== note) n = n.parentNode; return n; };
function spotInNote() { if (range && note.contains(range.startContainer)) return range; if (!note.lastElementChild) note.innerHTML = '<p><br></p>'; const r = document.createRange(); r.selectNodeContents(note.lastElementChild); r.collapse(false); return r; }
function caret() {
  const c = $('caret'), show = document.activeElement !== note && ['dictate', 'paste', 'word'].includes(cur) && !over && !paused; c.hidden = !show; if (!show) return;
  const r = spotInNote(), q = r.getClientRects()[0] || blockOf(r.startContainer)?.getBoundingClientRect(); if (!q) return;
  c.style.left = (r.getClientRects()[0] ? q.right : q.left) + 'px'; c.style.top = q.top + 2 + 'px';
}
function write(html, cls) {
  const r = spotInNote(), b = blockOf(r.startContainer), n = document.createElement('span'); n.className = 'new ' + (cls || ''); n.innerHTML = html;
  if (b && !b.textContent.trim()) b.replaceChildren(n); else { r.collapse(false); r.insertNode(n); n.before(' '); }
  const p = document.createElement('p'); p.innerHTML = '<br>'; (blockOf(n) || n).after(p); range = document.createRange(); range.setStart(p, 0); range.collapse(true); caret(); return n;
}
const sentence = () => S.tidy ? SAID.clean : SAID.raw.replace(SAID.um, `<span class="um">${SAID.um}</span>`);
function pasteWords() { write(sentence()); S.words = S.tidy ? SAID.clean : SAID.raw; S.pasted = true; }
function tidyNote() { note.querySelectorAll('.um').forEach((u) => { const d = document.createElement('del'); d.textContent = u.textContent; u.replaceWith(d); setTimeout(() => { d.remove(); caret(); }, 1500 * speed); }); }

// ---------- Drawn pieces of macOS and of a website ----------
const APPICON = '<svg class="ic" viewBox="100 100 824 824" aria-hidden="true"><defs><linearGradient id="gl" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9077FF"/><stop offset="1" stop-color="#6440F2"/></linearGradient></defs><rect x="102" y="102" width="820" height="820" rx="185" fill="url(#gl)"/><rect x="250" y="440" width="120" height="56" rx="28" fill="#fff" opacity=".4"/><rect x="300" y="528" width="90" height="56" rx="28" fill="#fff" opacity=".25"/><rect x="420" y="404" width="354" height="216" rx="108" fill="#fff"/><circle cx="666" cy="512" r="48" fill="#6440F2"/></svg>';
function sim(html, cls, label) { sims.innerHTML = `<div class="win sim ${cls || ''}" role="dialog" aria-label="${label}">${html}</div>`; arrange(); return sims.firstChild; }
const closeSim = () => { sims.replaceChildren(); };
function settings(name, text, done) {
  const n = sim(`<header>System Settings</header><div class="in"><h2>${name}</h2><p>${text}</p><div class="perm">${APPICON}<b>HyperMe</b><button class="sw target" role="switch" aria-checked="false" aria-label="${name} for HyperMe"></button></div><p class="drawn">A drawing of the real window. Nothing changes on this Mac.</p></div>`, '', name); n.style.width = '420px'; arrange();
  const sw = n.querySelector('.sw'); sw.focus(); sw.onclick = () => { sw.setAttribute('aria-checked', 'true'); sw.classList.remove('target'); later(() => { closeSim(); done(); }, 550); };
}
const cheer = () => { hyper.set('done'); setTimeout(() => { if (hyper.state === 'done') hyper.set('idle'); }, 1100); };

// ---------- Hold to talk. In this preview: the fn key drawn in the bubble, or Space. ----------
const KEYS = '<div class="keys"><button type="button" class="fn target" aria-label="Hold fn and talk">fn</button><span aria-hidden="true">⌃</span><span aria-hidden="true">⌥</span><span aria-hidden="true">⌘</span><span aria-hidden="true"></span></div>';
const FINE = 'fn is the bottom left key. In this preview, hold it here or hold Space. Nothing is recorded, the words are made up.';
const fineNow = () => { const f = S.told ? 'Or hold Space.' : FINE; S.told = true; return f; };
const able = () => S.mic && S.notice && S.hear;
function listenFor(o) {
  talk = o; const ok = o.ok;
  say({ t: ok ? o.t : 'Here is how it goes', p: ok ? o.p : 'Something I need is still missing, so I’ll only show you. You can add it later in Settings.', cls: 'wide', html: `<div class="quote">${o.quote}</div>` + (ok ? KEYS : ''), fine: ok ? fineNow() : '', foot: 'both', acts: ok ? [] : [{ l: 'Show me', main: true, f: auto }] });
  const fn = box.querySelector('.fn'); if (!fn) return;
  fn.addEventListener('pointerdown', (e) => { e.preventDefault(); fn.focus(); try { fn.setPointerCapture(e.pointerId); } catch {} press(); });
  fn.addEventListener('contextmenu', (e) => e.preventDefault());
  fn.onclick = (e) => { if (e.detail === 0 && !holding && !busy) auto(); };   // Enter, or a screen reader's click
}
function press() { if (!talk || holding || busy) return; holding = performance.now(); hyper.stop(); hyper.set('listening'); hyper.speaking = true; box.querySelector('.fn')?.classList.add('down'); words('I’m listening', 'Let go when you are done.'); }
function release(force) {
  if (!holding) return; const held = performance.now() - holding; holding = 0; hyper.speaking = false; box.querySelector('.fn')?.classList.remove('down');
  if (held < 500 * speed && !force) { hyper.set('idle'); words('A little longer', 'Keep fn down while you talk, then let go.'); return; }
  busy = true; hyper.set('working'); const f = talk.done; later(() => { busy = false; talk = null; cheer(); f(); }, 450);
}
function auto() { press(); later(() => release(true), 1500); }
addEventListener('pointerup', () => release()); addEventListener('pointercancel', () => release()); addEventListener('blur', () => release());
addEventListener('keydown', (e) => {
  const inNote = note.contains(document.activeElement), b = document.activeElement?.closest?.('button');
  if (e.code === 'Space' && talk?.ok && !(b && !b.classList.contains('fn'))) { e.preventDefault(); if (!e.repeat) press(); return; }
  if (e.key.toLowerCase() === 'v' && (e.metaKey || e.ctrlKey) && onPaste) { e.preventDefault(); onPaste(); return; }
  if (e.key.toLowerCase() === 'z' && (e.metaKey || e.ctrlKey) && onUndo && !inNote) { e.preventDefault(); onUndo(); return; }
  if (e.key === 'Escape') { if (!$('menu').hidden) { menu(false); $('mb').focus(); } else if (onEsc) onEsc(); return; }
  if (e.key === 'Enter' && !inNote && !b && document.activeElement !== av) box.querySelector('.main')?.click();
});
addEventListener('keyup', (e) => { if (e.code === 'Space' && holding) { e.preventDefault(); release(); } });
let onPaste = null, onEsc = null, onUndo = null;

// ---------- Carrying Hyper ----------
let drag = null;
const near = () => { const h = homeAt(); return Math.hypot(hyper.x - h.x, hyper.y - h.y) < 130; };
av.addEventListener('pointerdown', (e) => { if (holding || busy || e.button) return; drag = { x: e.clientX - hyper.x, y: e.clientY - hyper.y, sx: e.clientX, sy: e.clientY, v: 0, rv: 0, moved: false }; try { av.setPointerCapture(e.pointerId); } catch {} e.preventDefault(); av.focus({ preventScroll: true }); });
av.addEventListener('pointermove', (e) => {
  if (!drag) return; if (!drag.moved && Math.hypot(e.clientX - drag.sx, e.clientY - drag.sy) < 4) return;
  if (!drag.moved) { drag.moved = true; hyper.stop(); hyper.held = { rot: 0 }; av.classList.add('held'); av.classList.remove('target', 'glide'); stack.style.visibility = 'hidden'; }
  const nx = clamp(e.clientX - drag.x, 0, W() - size), ny = clamp(e.clientY - drag.y, 28, H() - size); drag.v += nx - hyper.x; hyper.place(nx, ny); $('spot').classList.toggle('near', near());
});
function drop() {
  if (!drag) return; const d = drag; drag = null; av.classList.remove('held'); stack.style.visibility = '';
  if (!d.moved) return tap(); hyper.held = null; if (!hyper.still) hyper.play('land'); S.home = false;
  if (cur === 'carry' && !S.carried) { if (near()) goHome(true); carried(); } else arrange();
}
av.addEventListener('pointerup', drop); av.addEventListener('pointercancel', drop); av.addEventListener('pointerenter', () => { if (!drag) hyper.hover(); });
av.addEventListener('keydown', (e) => { const m = { ArrowLeft: [-32, 0], ArrowRight: [32, 0], ArrowUp: [0, -32], ArrowDown: [0, 32] }[e.key]; if (m) { e.preventDefault(); S.home = false; av.classList.remove('target'); put(hyper.x + m[0], hyper.y + m[1]); $('spot').classList.toggle('near', near()); if (cur === 'carry' && !S.carried && near()) { goHome(true); carried(); } } else if (e.key === 'Enter') { if (cur === 'carry' && !S.carried) carried(); else tap(); } });
function tap() { if (paused) resume(); else if (over) ended(); else hyper.hover(); }

// ---------- The steps ----------
function hello0() { put(W() / 2 - 84, H() / 2 - 110, 168); }
function carried() { S.carried = true; $('spot').hidden = true; $('spot').classList.remove('near'); say({ t: near() ? 'Much better' : 'Here is fine too', p: 'Move me whenever I’m in your way. I stay where you put me.', acts: [next], foot: 'later' }); }

function permission(o) {
  const ask = () => say({ t: o.t, p: o.p, html: o.html, cls: 'wide', fine: o.fine, foot: 'both', acts: [{ l: o.go, main: true, f: open }, ...(o.second ? [o.second] : [])] });
  const open = () => { say({ t: o.wait, p: o.waitP, foot: 'both' }); o.open(ok, no); };
  const ok = () => { S[o.key] = true; cheer(); o.done ? o.done() : advance(); };
  const no = () => { closeSim(); S.refused = true; say({ t: o.offT, p: o.offP, acts: [{ l: 'Open System Settings', main: true, f: open }, { l: 'Go on', f: () => advance() }], foot: 'later' }); };
  ask();
}

function keyStep(kind, t, p, after) {
  const F = FACTS[kind]; let id = S.svc[kind] || F.recommended, st = 0, choosing = false;
  const s = () => FACTS.services[id];
  const draw = () => {
    const rec = id === F.recommended;
    const list = choosing ? `<div class="pick">${[id, ...[F.recommended, ...F.others].filter((x) => x !== id)].map((x) => `<button type="button" data-svc="${x}"><b>${x === id ? 'Keep ' : ''}${FACTS.services[x].name}${x === F.recommended ? ' (recommended)' : ''}</b><span>${esc(FACTS.services[x].offer)}</span></button>`).join('')}</div>` : '';
    const x = s().extra, field = st ? `<div class="field ${st === 3 ? 'ok' : ''}"><span>${st === 1 ? 'Your key goes here' : '••••••••••••••••'}</span><i>${['', '', 'Testing…', '✓ Works'][st]}</i></div>` : '';
    say({ t: st === 3 ? 'It works' : st ? 'Now paste it here' : t, p: st === 3 ? kind === 'hear' ? 'Now I can hear you.' : 'Now I can tidy, and understand what you ask.' : st ? 'It goes into your Mac’s keychain and stays there. HyperMe has no servers in between.' : p, hint: st || choosing ? '' : (kind === 'hear' && rec && steps[at('tidykey')].enabled ? 'Two free sign-ups in all: this one now, one later. ' : '') + F.time, cls: 'wide', foot: st === 3 ? 'later' : 'both',
      html: choosing ? list : `<div class="prov"><div class="n">${s().name}${rec ? '<span class="tag">Recommended</span>' : ''}${st < 2 && !choosing ? '<button type="button" class="quiet v" data-choose>Choose another</button>' : ''}</div><p>${esc(s().offer)}</p>${field}${x && st === 3 ? `<p class="fine">${x}</p>` : ''}</div>`,
      acts: choosing || st === 2 ? [] : st === 0 ? [{ l: 'Get a key ↗', main: true, f: page }, { l: 'I have one', f: () => { st = 1; draw(); } }] : st === 1 ? [{ l: 'Paste', k: '⌘V', main: true, f: paste }] : [{ l: 'Go on', main: true, f: () => { S.svc[kind] = id; after(); } }] });
    onPaste = st === 1 ? paste : null;
    const q = (sel, f) => { const n = box.querySelector(sel); if (n) n.onclick = f; };
    q('[data-choose]', () => { choosing = true; draw(); box.querySelector('[data-svc]').focus(); });
    box.querySelectorAll('[data-svc]').forEach((b) => { b.onclick = () => { id = b.dataset.svc; choosing = false; st = 0; draw(); }; });
  };
  const page = () => {
    say({ t: `Four small steps at ${s().name}`, p: 'Make a key there and copy it. I wait here.', foot: 'both' });
    const n = sim(`<header>${s().name}</header><div class="in"><h2>Make a key</h2><ol>${s().steps.map((x) => `<li>${esc(x)}</li>`).join('')}</ol><button type="button" class="b main">Do it for me and copy the key</button><p class="drawn">The real button opens their website in your browser. Here one click does it, with a made-up key.</p></div>`, '', s().name); n.style.width = '400px'; arrange();
    const b = n.querySelector('.b'); b.focus(); b.onclick = () => { closeSim(); st = 1; draw(); };
  };
  const paste = () => { onPaste = null; st = 2; draw(); later(() => { st = 3; S[kind] = true; if (id === 'openai') S.tidy = true; cheer(); draw(); }, 700); };
  draw();
}

const RUN = {
  hello() {
    hello0(); hyper.set('idle'); later(() => hyper.hover(), 700);
    say({ t: 'Hi, I’m Hyper', p: 'I live on your Mac. You say it, I write it down or get it done. Come, I’ll show you.', acts: [{ l: 'Show me', main: true, f: () => advance() }, { l: 'Later', f: finishLater }] });
  },
  carry() {
    const r = $('app').getBoundingClientRect(); put(r.right - 190, r.top + 60, 96, true); $('spot').hidden = false; av.classList.add('target'); S.home = false; S.carried = false;
    say({ t: 'I’m standing on your note', p: 'Pick me up and drop me at the edge of the screen.', acts: [{ l: 'Do it for me', f: () => { av.classList.remove('target'); goHome(true); carried(); } }], foot: 'both' });
    av.focus({ preventScroll: true });
  },
  mic() {
    permission({ key: 'mic', t: 'May I hear you?', p: 'Only when you press the fn key.' + (steps[at('notice')].enabled && steps[at('hearkey')].enabled ? ' Two OKs and one sign-up, and then you talk.' : ''), go: S.refused ? 'Open System Settings' : 'Allow the microphone', wait: 'macOS is asking', waitP: 'Click Allow in its window.',
      // macOS asks once. After a no, the way is the switch in System Settings.
      open(ok, no) { if (S.refused) { say({ t: 'Switch on HyperMe', p: 'It is in the list.', foot: 'both' }); return settings('Microphone', 'Allow the apps below to use your microphone.', ok); } const n = sim(`${APPICON}<h2 style="font-size:13px;line-height:18px">“HyperMe” would like to access the microphone.</h2><p>To hear you when you press the fn key.</p><div class="two"><button type="button" class="b">Don't Allow</button><button type="button" class="b target">Allow</button></div><p class="drawn">A drawing. This page asks for no microphone.</p>`, 'ask', 'Microphone'); const [a, b] = n.querySelectorAll('.b'); a.onclick = no; b.onclick = () => { closeSim(); ok(); }; b.focus(); },
      offT: 'Then I can’t hear you yet', offP: 'macOS does not ask twice, so you switch it on in System Settings. If you go on, I only show you how it looks.' });
  },
  notice() {
    permission({ key: 'notice', t: 'And notice the fn key', p: 'You hold fn to talk, in any app. To see it go down, I need what macOS calls Input Monitoring.', go: 'Open System Settings', wait: 'Switch on HyperMe', waitP: 'It is in the list. I notice by myself when it is on.', open: (ok) => settings('Input Monitoring', 'Allow the apps below to notice keys while you use other apps.', ok) });
  },
  hearkey() { keyStep('hear', 'Who should listen?', 'HyperMe is open source and runs on your own accounts, so you choose who does the work. Your voice goes straight to them. You need a key, which is a code from their site.', () => advance()); },
  dictate() {
    const done = () => {
      S.words = S.tidy ? SAID.clean : SAID.raw;
      if (!able()) { pasteWords(); }
      else if (!S.paste && !S.copyOnly && steps[at('paste')].enabled) return advance();
      else if (!S.paste) return copied();
      else pasteWords();
      say({ t: 'There, in your note', p: S.tidy ? 'You said “Friday, um, no”. I kept what you meant.' : 'Where your cursor is, your words go. In every app.', acts: [next], foot: 'later' });
    };
    listenFor({ ok: able(), t: 'Hold fn and talk', p: 'Your words go where your cursor is. Say anything, for example:', quote: '“' + SAID.raw + '”', done });
  },
  paste() {
    const w = S.words && !S.pasted; const put1 = () => { if (w) pasteWords(); say({ t: w ? 'There, in your note' : 'Good, I can write for you now', p: 'Where your cursor is, your words go. In every app.', acts: [next], foot: 'later' }); };
    permission({ key: 'paste', t: w ? 'I heard you' : 'One more OK', html: w ? `<div class="quote">${esc(S.words)}</div>` : '', p: w ? 'To put this in your note myself, I need what macOS calls Accessibility.' : 'To put your words where you type, I need what macOS calls Accessibility.', go: 'Open System Settings',
      second: { l: 'Go on without it', f: () => { S.copyOnly = true; w ? copied() : advance(); } }, fine: 'Without it, Hyper copies and you press ⌘V.', wait: 'Switch on HyperMe', waitP: w ? 'Your words are safe with me.' : 'It is in the list.', open: (ok) => settings('Accessibility', 'Allow the apps below to control your computer.', ok), done: put1 });
  },
  tidykey() {
    if (S.svc.hear === 'openai') { S.tidy = true; tidyNote(); return say({ t: 'Your OpenAI key does this too', p: 'It tidies your words and understands what you ask me. Nothing more to add.', acts: [next], foot: 'later' }); }
    const um = !!note.querySelector('.um');
    keyStep('tidy', um ? 'That “um” can go' : 'Now, the tidying', (steps[at('hearkey')].enabled ? 'A second service, with its own key,' : 'A service of your choice') + ' tidies your text and understands what you ask me.' + (steps[at('hearkey')].enabled ? '' : ' You need a key, which is a code from their site.'), () => {
      if (!um) return advance(); tidyNote(); hyper.gesture('hop');
      say({ t: 'Look at your note', p: 'The slip is gone, what you meant stays. From now on I do that each time.', acts: [next], foot: 'later' });
    });
  },
  word() {
    listenFor({ ok: able(), t: 'Try it with a name', p: 'Names are hard to hear. Hold fn and say:', quote: '“Tell <b>Brightwell</b> we are ready.”', done() {
      const n = write('Tell <button type="button" class="fix target" contenteditable="false">Bright Well</button> we are ready.'), b = n.querySelector('.fix');
      const fixed = (v) => { S.word = v; const t = document.createElement('span'); t.className = 'new'; t.textContent = v; (n.querySelector('input') || n.querySelector('.fix'))?.replaceWith(t); cheer();
        say({ t: esc(v) + ', got it', p: 'Next time I write it your way.', acts: [next, { l: 'Forget it', f: () => { S.word = null; say({ t: 'Forgotten', p: 'Your note stays as you wrote it.', acts: [next], foot: 'later' }); } }], foot: 'later' }); };
      b.onclick = () => { const i = document.createElement('input'); i.value = 'Bright Well'; i.setAttribute('aria-label', 'Write the name'); i.contentEditable = 'false'; b.replaceWith(i); i.focus(); i.select(); let end = false; const go = () => { const v = i.value.trim(); if (end || !v || v === 'Bright Well') return; end = true; fixed(v); }; i.onkeydown = (e) => { e.stopPropagation(); if (e.key === 'Enter') { e.preventDefault(); go(); } }; i.onblur = () => setTimeout(go, 0); };
      say({ t: 'I got that name wrong', p: 'Click it in the note, write Brightwell and press Enter.', acts: [{ l: 'Fix it for me', f: () => fixed('Brightwell') }], foot: 'both' }); b.focus();
    } });
  },
  ask() {
    const listen = () => { card.hidden = true; listenFor({ ok: able() && S.tidy, t: 'Now ask me for something', p: 'Hold fn again. Say my name first and I do it instead of writing it:', quote: '“<b>Hyper</b>, add a task: water the plants at five.”', done() {
      S.task = TASK; card.className = 'dark'; card.hidden = false; card.innerHTML = `<h1>Added</h1><div class="line">${TASK} · today 17:00</div><div class="acts"></div>`;
      card.querySelector('.acts').append(btn('Undo', undo, '', '⌘Z'), btn('Close', () => advance(), '', 'esc')); onEsc = () => advance(); onUndo = undo;
      say({ t: 'On your list', cls: 'wide', p: 'If I ever get it wrong, Undo takes it back.', acts: [next], foot: 'later' }); } }); };
    const undo = () => { onUndo = null; S.task = null; card.querySelector('h1').textContent = 'Undone'; card.querySelector('.acts').remove(); say({ t: 'Gone, as if you never said it', cls: 'wide', acts: [{ l: 'Say it again', main: true, f: listen }, { l: 'Go on', f: () => advance() }], foot: 'later' }); };
    listen();
  },
  back() {
    $('clock').textContent = 'Fri 16:49'; const mine = !!S.task;
    say({ t: 'I’ll let you work', p: mine ? 'Go on with your note. I’m here if you need me.' : 'Say you have a task at five: water the plants. Go on with your note.', foot: 'both', focus: false });
    later(() => { hush(); }, 3000);
    later(() => { $('clock').textContent = 'Fri 16:50'; $('clock').classList.add('tick'); }, 4600);
    later(() => { hyper.o.what = 'task'; hyper.play('bell'); }, 5000);
    const open = () => { onEsc = null; hyper.stop(); hyper.flag = false; $('clock').classList.remove('tick'); hush(); card.className = 'dark today'; card.hidden = false;
      card.innerHTML = `<h1>Today</h1><div class="task"><button type="button" class="tickb target" aria-label="Done: ${TASK}"></button><span class="t">${TASK}</span><em>17:00</em></div>`;
      const b = card.querySelector('.tickb'); b.focus(); b.onclick = () => { if (b.textContent) return; b.textContent = '✓'; b.classList.remove('target'); b.parentNode.classList.add('ok'); hyper.play('five'); say({ t: 'High five', cls: 'wide', p: 'You went on with your work and I kept an eye on the time.', acts: [next], foot: 'later' }); };
      say({ t: 'Watered them?', cls: 'wide', p: 'Tick it off.', foot: 'both', focus: false }); };
    const wait = () => { onEsc = null; hyper.stop(); hyper.flag = false; $('clock').classList.remove('tick'); say({ t: 'Fine, it stays on your list', p: 'You find it in Today, here with me.', acts: [next], foot: 'later' }); };
    // Alert text, buttons and time line as in spec 1276 (R-20 to R-30). <!-- the bubble window itself is also built with 1276 -->
    later(() => { say({ t: 'Due in 10 min · 17:00', p: TASK, cls: 'alert', hint: '↵ Open · esc Close', strip: true, acts: [{ l: 'Open Today', main: true, f: open }, { l: 'Close', f: wait }], focus: document.activeElement !== note }); onEsc = wait; }, 5550);
    later(() => { if (box.classList.contains('alert')) { onEsc = null; hyper.flag = true; say({ t: 'I left a mark on me', p: 'That is what I do when you are busy.', acts: [{ l: 'Open Today', main: true, f: open }, { l: 'Go on', f: () => advance() }], foot: 'later', focus: false }); hyper.quiet = false; } }, 66000);
  },
  end() {
    hyper.hover();
    // What was skipped or refused is named, with one button that goes to it and comes back here.
    const miss = [['mic', 'mic', 'the microphone', 'Allow the microphone'], ['notice', 'notice', 'noticing the fn key', 'Let me notice the fn key'], ['hear', 'hearkey', 'a key from a service that hears you', 'Add the hearing key'], ['tidy', 'tidykey', 'a key from a service that tidies and understands', 'Add the tidying key']].filter((m) => !S[m[0]]);
    if (miss.length) {
      const names = miss.map((m) => m[2]), list = names.length > 1 ? names.slice(0, -1).join(', ') + ' and ' + names.at(-1) : names[0], m = miss[0];
      return say({ t: able() ? 'You can talk, not ask yet' : 'Almost there', p: (able() ? 'Hold fn and your words are written as you say them. To do what you ask, I still need ' : 'I can’t hear you yet. Still missing: ') + list + '.', cls: 'wide', acts: [{ l: m[0] === 'mic' && S.refused ? 'Switch on the microphone' : m[3], main: true, f: () => { S.fixing = true; enter(m[1]); } }, { l: 'Not now', f: finish }], fine: 'This guide stays in the menu at the top right, under my icon.' });
    }
    say({ t: 'That is all you need', p: (S.paste ? 'Hold fn and write anywhere.' : 'Hold fn anywhere. I copy, you press ⌘V.') + ' I’m here at the edge. When you want more, say:', cls: 'wide', html: '<div class="quote">“<b>Hyper</b>, remind me to call Ana tomorrow at ten.”</div><div class="quote" style="margin-top:8px">“<b>Hyper</b>, make this shorter.” <span style="color:var(--color-pill-label-secondary)">With some text selected.</span></div>',
      acts: [{ l: 'Start', main: true, f: finish }, { l: 'Show me again', f: () => reset() }], fine: 'This guide stays in the menu at the top right, under my icon.' });
  },
};

// ---------- Moving through it ----------
function clean() { timers.forEach(clearTimeout); timers = []; talk = null; holding = 0; busy = false; onPaste = onEsc = onUndo = null; paused = over = false; closeSim(); card.hidden = true; $('spot').hidden = true; av.classList.remove('target'); $('clock').classList.remove('tick'); hyper.stop(); hyper.held = null; hyper.flag = false; hyper.speaking = false; hyper.set('idle'); drag = null; stack.style.visibility = ''; menu(false);
  note.querySelectorAll('.fix, input').forEach((n) => n.replaceWith('Brightwell')); }
function enter(id) { clean(); cur = id; RUN[id](); dispatchEvent(new CustomEvent('guide-step', { detail: id })); }
// What a step leaves true when it is switched off: the flow goes on as if it had been set up before.
function assume(id, jump) { if (id === 'mic') S.mic = true; if (id === 'notice') S.notice = true; if (id === 'hearkey') S.hear = true; if (id === 'paste') S.paste = true; if (id === 'tidykey') { S.tidy = true; jump ? note.querySelectorAll('.um').forEach((u) => u.remove()) : tidyNote(); } if (id === 'carry') goHome(!jump); }
function advance() {
  if (S.fixing) { S.fixing = false; return steps[at('end')].enabled ? enter('end') : finish(); }
  const from = at(cur); if (cur === 'hello' || cur === 'carry') { if (!S.carried && cur === 'carry') goHome(true); }
  for (let i = from + 1; i < steps.length; i++) { if (steps[i].enabled) return enter(steps[i].id); assume(steps[i].id); }
  finish();
}
function skip() { if (cur === 'paste') S.copyOnly = true; advance(); }
function finish() { clean(); over = true; if (size !== 96) goHome(true); hush(); caret(); hyper.hover(); dispatchEvent(new CustomEvent('guide-step', { detail: 'over' })); }
function ended() { say({ t: 'Need the guide again?', acts: [{ l: 'Show it', main: true, f: () => reset() }, { l: 'No', f: hush }] }); }
function finishLater() { clean(); paused = true; if (size !== 96) goHome(true); caret(); say({ t: 'Whenever you like', p: 'Click me and we go on where we were.', acts: [{ l: 'OK', main: true, f: wayBack }] }); later(wayBack, 9000); }
// Small, and it stays: the way back beside Hyper.
function wayBack() { box.className = 'dark chip'; box.innerHTML = tailSvg; box.prepend(btn('Go on with the guide', resume, 'quiet')); arrange(); }
function resume() { const id = steps[at(cur)].enabled ? cur : null; if (id) enter(id); else { paused = false; advance(); } }
const FLAG = { mic: 'mic', notice: 'notice', hearkey: 'hear', paste: 'paste', tidykey: 'tidy' };
function go(id) {
  const n = at(id); if (n < 0) return false; clean(); S = fresh(); seedNote(); hush(); $('clock').textContent = id === 'end' ? 'Fri 16:50' : 'Fri 16:49';
  steps.slice(0, n).forEach((s) => { assume(s.id, true); if (!s.enabled) return;
    if (s.id === 'dictate') { if (id === 'paste' && steps[at('paste')].enabled) S.words = S.tidy ? SAID.clean : SAID.raw; else { if (!steps[at('tidykey')].enabled) S.tidy = true; pasteWords(); } }
    if (s.id === 'word') write('Tell Brightwell we are ready.'); if (s.id === 'ask') S.task = TASK; });
  if (id !== 'hello' && id !== 'carry') { const h = homeAt(); put(h.x, h.y); S.home = true; }
  // A setup step that is switched off counts as already done.
  steps.forEach((x) => { if (x.setup && !x.enabled) S[FLAG[x.id]] = true; });
  enter(id); return true;
}
function reset() { const f = steps.find((s) => s.enabled); if (f) go(f.id); else { S = fresh(); seedNote(); goHome(); finish(); } }
function setEnabled(id, v) {
  const s = steps[at(id)]; if (!s) return false; s.enabled = !!v; if (s.setup && at(id) > at(cur)) S[FLAG[id]] = !v;
  if (!v && id === cur && !over && !paused) { assume(id); advance(); } return true;
}
function setTheme(t) { document.documentElement.dataset.theme = t === 'dark' ? 'dark' : 'light'; }
window.GUIDE = { steps, go, setEnabled, setTheme, reset, get current() { return over ? 'over' : cur; } };

// The focus ring is for the keyboard only, also when the guide moves the focus itself after a click.
const byKeys = (on) => document.documentElement.toggleAttribute('data-keys', on);
addEventListener('keydown', () => byKeys(true), true); addEventListener('pointerdown', () => byKeys(false), true);

// ---------- The menu bar ----------
function menu(on) { $('mGuide').textContent = over ? 'Show the guide again' : 'Go on with the guide'; $('mAgain').hidden = over; $('menu').hidden = !on; $('mb').setAttribute('aria-expanded', String(on)); if (on) $('mGuide').focus(); }
$('mb').onclick = (e) => { e.stopPropagation(); menu($('menu').hidden); }; $('mGuide').onclick = () => { menu(false); if (over) reset(); else if (paused) resume(); else (box.querySelector('.fn') || box.querySelector('.main') || av).focus({ preventScroll: true }); }; $('mAgain').onclick = () => { menu(false); reset(); }; addEventListener('click', (e) => { if (!$('menu').contains(e.target)) menu(false); });

// ---------- Drawing Hyper ----------
let last = performance.now(), lastK = -1;
function frame(t) {
  const dt = Math.min(.05, Math.max(0, (t - last) / 1000)); last = t; tNow += dt;
  const k = Math.floor(tNow * 30); if (k !== lastK) { lastK = k; lvl = voice(tNow); lvlTick++; }
  if (hyper.held) { const s = hyper.held, d = drag || { v: 0, rv: 0 }, to = clamp(-d.v * 2.6, -26, 26); d.v *= Math.exp(-dt * 9); d.rv += (to - s.rot) * 90 * dt; d.rv *= Math.exp(-dt * 5); s.rot += d.rv * dt; }
  hyper.tick(dt); requestAnimationFrame(frame);
}
const rm = matchMedia('(prefers-reduced-motion: reduce)'); rm.addEventListener('change', () => { opts.motion = rm.matches ? 'reduce' : 'full'; hyper.fadeT = 1; av.style.opacity = ''; });
requestAnimationFrame(frame);

const q = new URLSearchParams(location.hash.slice(1));
setTheme(q.get('theme') || (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'));
if (!(q.get('step') && go(q.get('step')))) reset();
addEventListener('hashchange', () => { const h = new URLSearchParams(location.hash.slice(1)); if (h.get('theme')) setTheme(h.get('theme')); if (h.get('step')) go(h.get('step')); });

// ---------- #selftest: plays the whole flow and writes PASS or the error ----------
if (q.has('selftest')) (async () => {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms)), log = [];
  const until = async (f, what) => { for (let i = 0; i < 300; i++) { if (f()) return; await wait(10); } throw new Error('Timed out: ' + what + ' at ' + GUIDE.current + ' | ' + box.textContent); };
  const ok = (c, what) => { if (!c) throw new Error('Not true: ' + what + ' at ' + GUIDE.current + ' | ' + box.textContent); log.push(what); };
  const inside = () => { const r = stack.getBoundingClientRect(); ok(r.left >= 0 && r.top >= 28 && r.right <= W() && r.bottom <= H(), `bubble inside (${GUIDE.current} ${Math.round(r.top)}-${Math.round(r.bottom)})`); };
  const hit = async (label) => { const f = () => [...stage.querySelectorAll('button')].find((b) => b.offsetParent && b.textContent.trim().startsWith(label)); await until(f, 'button ' + label); await wait(5); inside(); f().click(); };
  const step = (id) => until(() => GUIDE.current === id, 'step ' + id);
  const pe = (n, t, x, y) => n.dispatchEvent(new PointerEvent(t, { clientX: x, clientY: y, bubbles: true, pointerId: 1, button: 0 }));
  const hold = async (key) => { await until(() => box.querySelector('.fn'), 'fn'); inside(); if (key) { dispatchEvent(new KeyboardEvent('keydown', { code: 'Space', key: ' ' })); ok(hyper.state === 'listening', 'Space listens'); await wait(60); dispatchEvent(new KeyboardEvent('keyup', { code: 'Space', key: ' ' })); } else { pe(box.querySelector('.fn'), 'pointerdown', 0, 0); ok(hyper.state === 'listening', 'fn listens'); await wait(60); pe(window, 'pointerup', 0, 0); } };
  const flick = async () => { await until(() => sims.querySelector('.sw'), 'switch'); sims.querySelector('.sw').click(); };
  const key = async () => { await hit('Get a key'); await hit('Do it for me'); await hit('Paste'); await until(() => box.textContent.includes('Works'), 'key works'); await hit('Go on'); };
  const carry = async () => { const a = { left: hyper.x, top: hyper.y }, h = homeAt(); pe(av, 'pointerdown', a.left + 40, a.top + 40); pe(av, 'pointermove', a.left + 90, a.top + 60); ok(!!hyper.held, 'swings while carried'); pe(av, 'pointermove', h.x + 20, h.y + 60); pe(av, 'pointerup', h.x + 20, h.y + 60); ok(Math.abs(hyper.x - h.x) < 1, 'snaps to the edge'); };
  const setup = async () => { await hit('Show me'); await step('carry'); await carry(); await hit('Go on'); await step('mic'); await hit('Allow the'); [...sims.querySelectorAll('.b')][1].click(); await step('notice'); await hit('Open System'); await flick(); await step('hearkey'); };
  try {
    // 1. The short path, by mouse.
    reset(); await setup(); await key(); await step('dictate'); await hold(); await step('paste'); ok(!note.textContent.includes('Lunch'), 'nothing pasted before the OK'); $('mb').click(); ok($('mGuide').textContent === 'Go on with the guide' && !$('mAgain').hidden, 'menu under way'); $('mGuide').click(); ok(GUIDE.current === 'paste' && S.words === SAID.raw && S.mic && box.textContent.includes('I heard you'), 'go on keeps everything');
    await hit('Open System'); await flick(); await until(() => note.textContent.includes('Friday, um, no'), 'raw words in the note'); await hit('Go on'); await step('tidykey'); await key(); await until(() => note.textContent.includes(SAID.clean), 'tidied in the note'); await hit('Go on');
    await step('ask'); await hold(); await until(() => card.textContent.includes('Added'), 'card'); dispatchEvent(new KeyboardEvent('keydown', { key: 'z', metaKey: true })); ok(S.task === null, 'undo'); await hit('Say it again'); await hold(true); await until(() => card.textContent.includes('Added'), 'card again'); await hit('Go on');
    await step('back'); await until(() => box.textContent.includes('Due in 10 min'), 'alert'); ok($('clock').textContent.includes('16:50'), 'a minute later'); await hit('Open Today'); inside(); card.querySelector('.tickb').click(); await until(() => box.textContent.includes('High five'), 'high five'); await hit('Go on'); await step('end'); await hit('Start'); await step('over'); ok(box.hidden, 'quiet at the end'); $('mb').click(); ok($('mGuide').textContent === 'Show the guide again' && $('mAgain').hidden, 'menu at the end'); $('mb').click();
    // 2. Refusals, without pasting, another service, the word, later and back.
    setEnabled('word', true); reset(); await hit('Later'); ok(paused, 'later'); await hit('OK'); ok(!box.hidden && box.textContent === 'Go on with the guide', 'a way back stays'); inside(); $('mb').click(); $('mGuide').click(); await step('hello'); await hit('Show me'); await step('carry'); await hit('Do it for me'); await hit('Go on'); await step('mic'); await hit('Allow the'); sims.querySelector('.b').click(); await until(() => box.textContent.includes('can’t hear'), 'refused'); ok(!box.textContent.includes('Try again'), 'no second ask'); await hit('Open System'); ok(!sims.querySelector('.ask') && sims.textContent.includes('System Settings'), 'goes to System Settings'); await flick();
    await step('notice'); await hit('Open System'); await flick(); await step('hearkey'); box.querySelector('[data-choose]').click(); ok(box.textContent.includes('cannot opt out of training'), 'the honest line'); ok(box.querySelector('[data-svc]').textContent.startsWith('Keep Speechmatics'), 'keep the current one'); inside(); box.querySelector('[data-svc]').click(); ok(box.textContent.includes('Get a key'), 'back to it'); box.querySelector('[data-choose]').click(); box.querySelector('[data-svc=openai]').click(); await key(); await step('dictate'); await hit('Finish later'); av.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); await step('dictate'); await hold(true); await step('paste'); await hit('Go on without'); await until(() => box.textContent.includes('Copied'), 'copied'); dispatchEvent(new KeyboardEvent('keydown', { key: 'v', metaKey: true })); ok(note.textContent.includes(SAID.clean), 'pasted by hand'); await hit('Go on');
    await step('tidykey'); await hit('Go on'); await step('word'); await hold(); await until(() => note.querySelector('.fix'), 'wrong name'); note.querySelector('.fix').click(); const i = note.querySelector('input'); i.value = 'Brightwell'; i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); await until(() => box.textContent.includes('got it'), 'remembered'); ok(note.textContent.includes('Tell Brightwell we'), 'fixed in the note'); await hit('Go on'); await step('ask'); await hit('Skip'); await step('back'); await until(() => box.textContent.includes('Due in'), 'alert'); ok(box.textContent.indexOf('esc Close') < box.textContent.indexOf('Open Today'), 'hint above the buttons'); await hit('Close'); await hit('Go on'); await step('end');
    // 3. Every skip, then every step alone, then switching off the one on screen.
    setEnabled('word', false); go('ask'); $('mb').click(); $('mAgain').click(); ok(GUIDE.current === 'hello' && !S.mic, 'start again'); await hit('Show me'); for (const id of ['carry', 'mic', 'notice', 'hearkey', 'dictate', 'paste', 'tidykey', 'ask', 'back']) { await step(id); if (id !== 'back') ok(box.querySelector('.count').textContent === `${steps.filter((s) => s.enabled).findIndex((s) => s.id === id) + 1} of 11`, 'count ' + id); await hit('Skip this'); } await step('end'); ok(!box.textContent.includes('Hold fn') && box.textContent.includes('Still missing: the microphone'), 'names what is missing'); await hit('Allow the'); await step('mic'); await hit('Allow the'); [...sims.querySelectorAll('.b')][1].click(); await until(() => GUIDE.current === 'end' && box.textContent.includes('Let me notice'), 'back at the end with the next one');
    for (const s of steps) { ok(go(s.id) && GUIDE.current === s.id, 'go ' + s.id); inside(); }
    for (const s of steps) { go(s.id); const was = s.enabled; setEnabled(s.id, false); ok(GUIDE.current !== s.id, 'live off ' + s.id); setEnabled(s.id, was); }
    steps.filter((s) => s.setup).forEach((s) => setEnabled(s.id, false)); reset(); await hit('Show me'); await step('carry'); await hit('Do it for me'); await hit('Go on'); await step('dictate'); await hold(); await until(() => note.textContent.includes(SAID.clean), 'tidy at once'); await hit('Go on'); await step('ask'); steps.forEach((s) => setEnabled(s.id, false)); ok(GUIDE.current === 'over', 'all off ends quietly'); reset(); ok(GUIDE.current === 'over', 'all off, reset');
    document.title = 'PASS';
  } catch (e) { document.title = 'FAIL ' + e.message; }
  const pre = document.createElement('pre'); pre.id = 'result'; pre.textContent = document.title + '\n' + log.length + ' checks'; document.body.append(pre);
})();

function copied() { onPaste = () => { onPaste = null; pasteWords(); cheer(); say({ t: 'There, in your note', p: 'I copy, you press ⌘V. It works in every app.', acts: [next], foot: 'later' }); };
  say({ t: 'Copied. Press ⌘V', p: 'Your cursor is in the note, so they land there.', acts: [{ l: 'Press ⌘V for me', main: true, f: () => onPaste && onPaste() }], foot: 'later' }); }
})();
