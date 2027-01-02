  // ==================== The guide ====================
  // Facts about the services, checked on 25 December 2026. They change: they live here and nowhere else.
  const SERVICES = {
    speechmatics: { name: 'Speechmatics', site: 'portal.speechmatics.com', offer: 'Free to start: $100 of credit, lasts 12 months, no card.', path: ['Sign up', 'Open Projects > API keys', 'Create new key, and copy it'] },
    groq: { name: 'Groq', site: 'console.groq.com', offer: 'Free plan: about 100 dictations a day for now.', path: ['Sign up', 'Open API Keys', 'Create a key, and copy it'], limit: 'If you reach the limit, HyperMe can use another service.', second: 'openai' },
    assemblyai: { name: 'AssemblyAI', site: 'assemblyai.com', offer: '$50 of credit. Free accounts cannot opt out of training on your audio.', path: ['Sign up', 'Open API Keys', 'Copy your key'] },
    openai: { name: 'OpenAI', site: 'platform.openai.com', offer: 'Prepaid, from $5. One key does both jobs.', path: ['Sign up and add credit', 'Open API keys', 'Create a key, and copy it'], both: true },
  };
  const ROLES = { speech: { first: 'speechmatics', others: ['assemblyai', 'openai'] }, text: { first: 'groq', others: ['openai'] } };

  const html = (n, h) => { n.innerHTML = h; return n; };
  const make = (cls, h, parent) => { const n = document.createElement('div'); n.className = cls; n.innerHTML = h; if (parent) parent.append(n); return n; };
  const screen = $('screen'), guide = $('guide'), words = $('words'), scene = $('scene'), notes = $('notes'), pad = $('pad'), beside = $('beside'), veil = $('veil');
  const HOUSE = 96, LARGE = 196;
  const PHRASE = { ana: 'Hi Ana, Thursday works. I will bring the photos.', notes: 'Buy two, um, no, three tickets for Saturday.', tidy: 'Buy three tickets for Saturday.', task: 'Hyper, add a task: water the plants at eleven.', word: 'Brightwell opens at ten.' };
  const GLOBE = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2" aria-hidden="true"><circle cx="8" cy="8" r="6.6"/><ellipse cx="8" cy="8" rx="2.9" ry="6.6"/><path d="M1.6 8H14.4"/></svg>';
  const TIP = '<svg class="tip" viewBox="0 0 9 16" aria-hidden="true"><path d="M0 0L7.4 7.2Q8.4 8 7.4 8.8L0 16"/></svg>';
  const LOGO = '<svg class="logo" viewBox="100 100 824 824" aria-hidden="true"><defs><linearGradient id="appIcon" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9077FF"/><stop offset="1" stop-color="#6440F2"/></linearGradient></defs><rect x="102" y="102" width="820" height="820" rx="185" fill="url(#appIcon)"/><rect x="250" y="440" width="120" height="56" rx="28" fill="#fff" opacity=".4"/><rect x="300" y="528" width="90" height="56" rx="28" fill="#fff" opacity=".25"/><rect x="420" y="404" width="354" height="216" rx="108" fill="#fff"/><circle cx="666" cy="512" r="48" fill="#6440F2"/></svg>';

  let S, cur = null, W = 1280, H = 800, scale = 1, timers = [], talk = null, holding = null, clockAt = 540, clockRun = null, settled = false;
  const fresh = () => ({ skip: new Set(), done: new Set(), off: {}, place: null, back: null, second: null, clip: null, mic: false, im: false, ax: false, copyOnly: false, keys: {}, service: { speech: ROLES.speech.first, text: ROLES.text.first }, out: false, task: null, open: true });
  // What the person skipped is missing, and nothing that needs it is ever shown as done. A step switched off from outside counts as in place.
  const NAMES = { mic: ['the microphone', 'Turn on the microphone'], speech: ['a key for hearing you', 'Add the key for hearing you'], text: ['a key for understanding you', 'Add the key for understanding'], anywhere: ['a yes from macOS for your other apps', 'Allow it in every app'] };
  const missing = (ids) => ids.filter((id) => enabled[id] && S.skip.has(id));
  const listed = (ids) => ids.map((id) => NAMES[id][0]).join(', ').replace(/, ([^,]*)$/, ' and $1');
  const backTo = (id) => { S.back = cur.id; go(id); };
  const later = (ms, f) => { const id = setTimeout(f, ms); timers.push(id); return id; };
  const say = (t) => { $('live').textContent = t; };
  const hhmm = (m) => `${Math.floor(m / 60)}:${String(Math.floor(m % 60)).padStart(2, '0')}`;
  const setClock = (m) => { clockAt = m; $('clock').textContent = 'Tue ' + hhmm(m); $('now').textContent = hhmm(m); const b = scene.querySelector('.big'); if (b) b.textContent = hhmm(m); };

  // ---------- Hyper on the desktop ----------
  const hyper = new Hyper7(screen, HOUSE, { what: 'task' });
  hyper.div.tabIndex = 0; hyper.div.setAttribute('role', 'button'); hyper.div.setAttribute('aria-label', 'Hyper. Drag it, or move it with the arrow keys.');
  let size = HOUSE, wantSize = HOUSE, drag = null, glide = null;
  const put = (x, y) => { hyper.place(clamp(x, 0, W - size), clamp(y, 28, H - size)); placeBeside(); };
  const setSize = (s) => { size = s; hyper.div.style.setProperty('--s', s.toFixed(1) + 'px'); };
  const home = () => ({ x: W - HOUSE - 40, y: H - HOUSE - 32 });
  const spot = () => ({ x: guide.offsetLeft + 340 + (540 - LARGE) / 2, y: guide.offsetTop + 520 - 53 - LARGE - 22 });
  const inGuide = (x, y) => S.open && x > guide.offsetLeft && x < guide.offsetLeft + 880 && y > guide.offsetTop && y < guide.offsetTop + 520;
  function moveTo(p, s, ms, then) {
    if (reduce() || !ms) { glide = null; setSize(wantSize = s); put(p.x, p.y); if (then) then(); return; }
    glide = { from: { x: hyper.x, y: hyper.y, s: size }, to: { ...p, s }, t: 0, d: ms / 1000, then };
  }
  function calm() { hyper.clear(); hyper.speaking = false; hyper.fadeT = 1; hyper.div.style.opacity = ''; hyper.arriveT = 1e9; }
  const hop = () => { hyper.set('done'); later(1000, () => { if (hyper.state === 'done') hyper.set('idle'); }); };

  hyper.div.addEventListener('pointerdown', (e) => {
    if (holding || e.button) return;
    glide = null; hyper.set('idle'); if (hyper.act) hyper.stop();
    const p = local(e); drag = { gx: (p.x - hyper.x) / size, gy: (p.y - hyper.y) / size, v: 0, rv: 0, px: p.x, py: p.y, moved: false };
    try { hyper.div.setPointerCapture(e.pointerId); } catch { /* a scripted pointer */ }
    hyper.div.classList.add('held'); if (cur?.id === 'hello') $('landing').style.opacity = '1';
  });
  const local = (e) => ({ x: e.clientX / scale, y: e.clientY / scale });
  hyper.div.addEventListener('pointermove', (e) => {
    if (!drag) return; const p = local(e); if (!drag.moved && Math.hypot(p.x - drag.px, p.y - drag.py) < 4) return;
    drag.moved = true; if (!hyper.held) hyper.held = { rot: 0 };   // <!-- needs 1276: swing --> it hangs from the pointer while carried
    drag.v += p.x - (drag.lx ?? p.x); drag.lx = p.x; drag.p = p;
    if (cur?.id === 'hello' && !S.out) { wantSize = inGuide(p.x, p.y) ? LARGE : HOUSE; if (reduce()) setSize(wantSize); }
    put(p.x - drag.gx * size, p.y - drag.gy * size);
  });
  const drop = () => {
    if (!drag) return; const moved = drag.moved; drag = null; hyper.div.classList.remove('held'); hyper.held = null; $('landing').style.opacity = '';
    if (!moved) { hyper.hover(); return; }
    if (cur?.id === 'hello' && !S.out) {
      if (inGuide(hyper.x + size / 2, hyper.y + size / 2)) { moveTo(spot(), LARGE, 260); cue('A little further. All the way out of this window.'); return; }
      steppedOut();
    }
    if (!hyper.still) hyper.play('land');
  };
  hyper.div.addEventListener('pointerup', drop); hyper.div.addEventListener('pointercancel', drop);
  let hoverT = 0; hyper.div.addEventListener('pointerenter', () => { hoverT = setTimeout(() => { if (!drag) hyper.hover(); }, 250); }); hyper.div.addEventListener('pointerleave', () => clearTimeout(hoverT));
  hyper.div.addEventListener('keydown', (e) => {
    const d = { ArrowLeft: [-32, 0], ArrowRight: [32, 0], ArrowUp: [0, -32], ArrowDown: [0, 32] }[e.key]; if (!d) return; e.preventDefault();
    if (cur?.id === 'hello' && !S.out) { moveOut(); return; }
    put(hyper.x + d[0], hyper.y + d[1]);
  });
  function steppedOut() { S.out = true; wantSize = HOUSE; $('landing').hidden = true; finish('This is its place now.', 'It stays wherever you leave it. Move it any time.'); }
  function moveOut() { if (S.out) return; moveTo(home(), HOUSE, 620, () => { hop(); steppedOut(); }); }

  // ---------- What stands beside Hyper: today's card, or an alert's bubble ----------
  let card = null;
  function show(cls, h, keys = {}) { hush(); const n = make('card ' + cls, h, beside); n.setAttribute('role', 'dialog'); n.setAttribute('aria-label', n.querySelector('h2').textContent); card = { n, keys }; n.querySelectorAll('button').forEach((b) => { b.onclick = () => keys[b.dataset.k]?.(); }); placeBeside(); say(n.innerText); return n; }
  function hush() { if (card) { card.n.remove(); card = null; } }
  function placeBeside() {
    const a = words.querySelector('.point svg'); if (a) a.style.transform = `rotate(${(Math.atan2(hyper.y + size / 2 - guide.offsetTop - a.parentNode.offsetTop - 16, hyper.x + size / 2 - guide.offsetLeft - a.parentNode.offsetLeft - 16) * 180 / Math.PI).toFixed(0)}deg)`;
    if (!card) return; const n = card.n, w = n.offsetWidth, h = n.offsetHeight, left = hyper.x + size / 2 > W / 2;
    n.classList.toggle('left', !left); n.style.left = clamp(left ? hyper.x - w - 10 : hyper.x + size + 10, 8, W - w - 8) + 'px'; n.style.top = clamp(hyper.y + size - h - 4, 36, H - h - 8) + 'px';
  }

  // ---------- Hold to talk. The page has no microphone: the words are written beforehand. ----------
  const holdKey = (phrase) => `<div class="hold"><button class="fn" data-hold aria-label="Hold fn to talk">${GLOBE}<span>fn</span></button><p class="say" aria-label="Say: ${phrase}">${phrase.split(' ').map((w) => `<i>${w}</i>`).join(' ')}</p></div><p class="fine" data-cue>${cur?.id === 'ana' ? 'Or hold Space. This prototype has no ears: the words are ready-made.' : 'Or hold Space.'}</p>`;
  const cue = (t) => { const n = words.querySelector('[data-cue]'); if (n) n.textContent = t; say(t); };
  function listen(root, phrase, onDone) { talk = { root, phrase, onDone, key: root.querySelector('[data-hold]') }; const k = talk.key;
    k.onpointerdown = (e) => { if (e.button) return; e.preventDefault(); k.focus({ preventScroll: true }); try { k.setPointerCapture(e.pointerId); } catch { /* scripted */ } down(); }; k.onpointerup = k.onpointercancel = up; }
  function down() { if (!talk || holding || talk.busy) return; hush(); hyper.stop(); hyper.flag = false; hyper.set('listening'); hyper.speaking = true; holding = { t: 0 }; talk.key.classList.add('down'); scene.querySelector('.reply')?.classList.add('hot'); }
  function up() {
    if (!holding) return; const u = holding.t / span(); holding = null; hyper.speaking = false; if (!talk) return; talk.key.classList.remove('down');
    if (u < .45) { hyper.set('idle'); talk.root.querySelectorAll('.say i').forEach((n) => n.classList.remove('on')); cue('Keep it down while you talk, then let go.'); return; }
    const mine = talk; mine.busy = true; talk.root.querySelectorAll('.say i').forEach((n) => n.classList.add('on')); hyper.set('working');
    later(620, () => { mine.busy = false; hop(); mine.onDone(); });
  }
  const span = () => .9 + talk.phrase.length * .034;
  function heard(dt) { holding.t += dt; const u = holding.t / span(), ns = talk.root.querySelectorAll('.say i'); ns.forEach((n, i) => n.classList.toggle('on', i < u * ns.length)); if (u >= 1 && !holding.told) { holding.told = true; cue('Now let go.'); } }

  // Something it needs is missing: the words are played as an example, marked as one. Hyper itself does nothing.
  const TAG = '<span class="example">Example</span>';
  function example(h1, phrase, need, land, after, then) {
    view(h1, `Hyper still needs ${listed(need)}. Here is how it goes, only to show you.`, `<p class="say sample" aria-label="Example: ${phrase}">${phrase.split(' ').map((w) => `<i>${w}</i>`).join(' ')}</p><button class="btn main" data-main>Show me</button><button class="btn" data-fix>${NAMES[need[0]][1]}</button>`);
    words.querySelector('[data-fix]').onclick = () => backTo(need[0]);
    const b = words.querySelector('[data-main]'); b.onclick = () => { b.disabled = true; const ns = [...words.querySelectorAll('.say i')]; ns.forEach((n, i) => later(i * 110, () => n.classList.add('on'))); later(ns.length * 110 + 350, () => { land(); if (then) then(); else finish('That is how it goes.', after, { fix: need[0] }); }); };
  }

  // ---------- macOS's own windows, drawn ----------
  let behind = null;
  function over(h, onEsc) { behind = document.activeElement; html(veil, h); veil.hidden = false; veil._esc = onEsc; (veil.querySelector('[autofocus]') || veil.querySelector('button')).focus(); }
  function away() { veil.hidden = true; veil.innerHTML = ''; if (behind?.isConnected) behind.focus({ preventScroll: true }); else (words.querySelector('button'))?.focus({ preventScroll: true }); }
  const askMic = (yes, no) => { over(`<div class="sys" role="alertdialog" aria-label="macOS asks">${LOGO}<b>“HyperMe” would like to access the microphone.</b><p>Hyper listens only while you hold the fn key.</p><div class="two"><button class="btn" data-n>Don’t Allow</button><button class="btn" data-y autofocus>Allow</button></div></div>`, no);
    veil.querySelector('[data-y]').onclick = () => { away(); yes(); }; veil.querySelector('[data-n]').onclick = () => { away(); no(); }; };
  const askSwitch = (name, why, yes) => { over(`<div class="pref" role="dialog" aria-label="System Settings, ${name}"><div class="lights"><button class="r" aria-label="Close System Settings"></button><i class="y"></i><i class="g"></i></div><h2>${name}</h2><p>${why}</p><div class="line">${LOGO}<span>HyperMe</span><button class="switch" role="switch" aria-checked="false" aria-label="HyperMe" autofocus></button></div></div>`, away);
    veil.querySelector('.r').onclick = away; const s = veil.querySelector('.switch'); s.onclick = () => { s.setAttribute('aria-checked', 'true'); s.onclick = null; later(420, () => { away(); yes(); }); }; };
  const browse = (s, got) => { over(`<div class="web" role="dialog" aria-label="${s.name} in your browser"><div class="lights"><button class="r" aria-label="Close the browser"></button><i class="y"></i><i class="g"></i></div><div class="url">${s.site}</div><div class="in"><h2>API keys</h2><p>You signed up. ${s.name}’s page, drawn for this prototype.</p><div class="got"><button class="btn main" data-c autofocus>Create new key</button></div></div></div>`, away);
    veil.querySelector('.r').onclick = away; veil.querySelector('[data-c]').onclick = () => { html(veil.querySelector('.got'), '<code>example-key-0000</code><button class="btn main" data-c>Copy</button>'); const c = veil.querySelector('[data-c]'); c.focus(); c.onclick = () => { away(); got(); }; }; };

  // ---------- The steps ----------
  const view = (h1, lead, act = '') => { html(words, `<h1>${h1}</h1><p class="lead">${lead}</p><div id="act">${act}</div>`); restart(words); };
  const restart = (n) => { n.classList.remove('in'); void n.offsetWidth; n.classList.add('in'); };
  const stage = (h) => { html(scene, h); restart(scene); };
  const todayPane = (hot, sample) => { const row = (id, name, note) => `<div class="row${hot && id === 'plants' ? ' hot' : ''}${S.off[id] ? ' off' : ''}" data-${id}><button aria-label="Tick off: ${name}" aria-pressed="${!!S.off[id]}">${S.off[id] ? '✓' : ''}</button><span>${name}</span>${note}</div>`;
    return `<div class="pane today"><h2>Today${sample ? TAG : ''}</h2>${S.task || sample ? row('plants', 'Water the plants', '<em class="due">due 11:00</em>') : ''}${row('photos', 'Bring Ana the photos', '<em>Thursday</em>')}</div>`; };
  const armTicks = (then) => ['plants', 'photos'].forEach((id) => { const r = scene.querySelector(`[data-${id}]`); if (r) r.querySelector('button').onclick = (e) => { const b = e.currentTarget, off = S.off[id] = r.classList.toggle('off'); b.textContent = off ? '✓' : ''; b.setAttribute('aria-pressed', String(off)); if (off) { hyper.stop(); hop(); if (id === 'plants' && then) then(); } }; });
  // A step is over when the thing was done: the words change and one button goes on.
  function finish(h1, lead, more = {}) {
    settled = true; talk = null; holding = null; if (cur.setup) { S.done.add(cur.id); S.skip.delete(cur.id); }
    view(h1, lead, `<button class="btn main" data-main>Go on</button>${more.fix ? `<button class="btn" data-fix>${NAMES[more.fix][1]}</button>` : ''}${more.extra || ''}`); const b = words.querySelector('[data-main]'); b.onclick = next; const f = words.querySelector('[data-fix]'); if (f) f.onclick = () => backTo(more.fix);
    b.focus({ preventScroll: true }); $('skip').style.visibility = 'hidden'; say(h1 + ' ' + lead); }

  const VOICE_LINE = 'Say “good morning”.';
  function service(role) {
    const speech = role === 'speech', R = ROLES[role]; let stageOf = 'open', second = false, timer;
    const s = () => SERVICES[second ? S.second : S.service[role]], hears = () => !missing(['mic']).length;
    const paint = () => {
      stage(`<div class="pane service">${second ? '<span class="tag">Second, for when Groq is full</span>' : S.service[role] === R.first ? '<span class="tag">Recommended</span>' : ''}<h2>${s().name}</h2><p class="offer">${s().offer}</p>
        <ol class="path">${s().path.map((p) => `<li class="${stageOf === 'open' ? '' : 'done'}">${p}</li>`).join('')}</ol>
        <div class="slot ${stageOf === 'open' || stageOf === 'paste' ? '' : 'full'} ${stageOf === 'good' ? 'good' : ''}">${stageOf === 'open' ? '<span>Your key goes here</span>' : stageOf === 'paste' ? '<span>Copied. Ready to paste.</span>' : `<code>••••••••••••</code><span class="${stageOf === 'good' ? 'ok' : ''}">${stageOf === 'good' ? '✓ Works' : 'Testing…'}</span>`}</div></div>
        <p class="proof">${stageOf === 'good' ? (second ? '' : speech ? hears() ? 'Good morning.<small>Hyper heard this, through your own key</small>' : '' : `<s>${PHRASE.notes}</s><br>${PHRASE.tidy}${S.raw ? '' : `<small>${TAG}</small>`}`) : speech ? '' : second ? '' : `${PHRASE.notes}<small>${S.raw ? 'What you just said in Notes' : TAG}</small>`}</p>`);
      if (stageOf === 'open' || stageOf === 'paste') {
        const b = words.querySelector('[data-main]'); b.textContent = stageOf === 'open' ? `Open ${s().name} ↗` : 'Paste the key'; const o = words.querySelector('[data-other]'); if (o) o.hidden = stageOf !== 'open';
      }
    };
    const start = () => { stageOf = 'open';
      view(speech ? 'Who does the listening?' : 'And who tidies up?', speech ? 'HyperMe is open source and runs on your own accounts, so you choose who does the work. We like Speechmatics. It needs a key, which is a code from their site.' : `${S.raw ? 'Hyper wrote your “um” too. ' : ''}A second service tidies your words and understands what you ask Hyper to do. We like Groq. It has its own key.`,
        `<button class="btn main" data-main></button><button class="link" data-other>Choose another</button><p class="fine">${speech && enabled.text && S.service.speech === R.first && S.service.text === ROLES.text.first && !S.keys.text ? 'Two free sign-ups in all: this one now, one later. ' : ''}About two minutes. Your key stays in this Mac’s keychain.</p>`);
      words.querySelectorAll('[data-other]').forEach((b) => { b.onclick = choose; });
      press(); };
    const proud = () => {
      if (speech) return finish(hears() ? 'It heard you.' : 'The key works.', hears() ? 'That was the first key. Change the service any time in Settings.' : 'Hyper can use it as soon as the microphone is on.', hears() ? {} : { fix: 'mic' });
      if (second) return finish('Groq first, then OpenAI.', 'If you reach Groq’s limit, HyperMe goes on with OpenAI.');
      const more = s().limit && !S.second; finish('Said messy, written clean.', 'That was the last key. HyperMe has no servers: your words go straight to the services you chose.', { extra: more ? `<p class="fine">${s().limit} <button class="link" data-second>Add one</button></p>` : '' });
      if (more) words.querySelector('[data-second]').onclick = () => { S.second = s().second; second = true; settled = false; stageOf = 'open'; view('Add a second one.', 'Groq stays first. OpenAI takes over only when Groq is full.', `<button class="btn main" data-main></button><button class="btn" data-no>No, Groq is enough</button><p class="fine">About two minutes. Your key stays in this Mac’s keychain.</p>`); words.querySelector('[data-no]').onclick = () => { S.second = null; second = false; stageOf = 'good'; paint(); proud(); }; press(); }; };
    const press = () => { const b = words.querySelector('[data-main]'); b.onclick = () => { if (stageOf === 'open') browse(s(), () => { stageOf = 'paste'; paint(); b.focus({ preventScroll: true }); }); else if (stageOf === 'paste') test(); }; paint(); b.focus({ preventScroll: true }); };
    const test = () => { stageOf = 'test'; paint(); words.querySelector('[data-main]').textContent = 'Testing…'; clearTimeout(timer); timer = later(900, () => { S.keys[role] = true; if (s().both) { ['speech', 'text'].forEach((k) => { if (!S.keys[k]) { S.service[k] = 'openai'; S.keys[k] = true; } S.skip.delete(k); }); } stageOf = 'good'; paint(); hop();
proud(); }); };
    function choose() { stage(`<div class="pane service"><h2>Who else can do it</h2><p class="offer">Easy to change later, in Settings.</p><div class="others" style="margin-top:16px">${[R.first, ...R.others].map((k) => `<button class="btn" data-k="${k}"><b>${SERVICES[k].name}</b><span>${SERVICES[k].offer}</span></button>`).join('')}</div></div>`);
      scene.querySelectorAll('[data-k]').forEach((b) => { b.onclick = () => { S.service[role] = b.dataset.k; const again = b.dataset.k === R.first; start(); if (!again) words.querySelector('.lead').textContent = `You chose ${s().name}. ${speech ? 'It will hear you.' : 'It will tidy your words and understand what you ask.'}`; }; }); scene.querySelector('button').focus(); }
    if (S.keys[role]) { stageOf = 'good'; view('', '', '<button data-main></button><button data-other></button>'); paint(); { if (speech || !s().both) finish('This key is in place.', 'Change the service any time in Settings.'); else finish('One key does both.', `${s().name} also tidies your words and understands what you ask.`); }; } else start();
  }

  const DEFS = [
    { id: 'hello', title: 'Meet Hyper', seconds: 25, at: 540, enter() {
      S.out = false; $('landing').hidden = false; const h = home(); Object.assign($('landing').style, { left: h.x - 8 + 'px', top: h.y - 8 + 'px' });
      stage('<div class="spot" aria-hidden="true"></div>'); moveTo(spot(), LARGE, 0); later(500, () => hyper.hover());
      view('Good morning. This is Hyper.', 'Talk, and it writes. Ask, and it does. It lives on your screen, so let it out.', '<p class="say">Drag it onto your desktop.</p><p class="fine" data-cue>Anywhere you like.</p><button class="btn" data-move>Move it for me</button>'); words.querySelector('[data-move]').onclick = moveOut; } },

    { id: 'mic', title: 'Microphone', seconds: 15, setup: true, at: 542, enter() {
      const meter = (t, live) => stage(`<div class="pane meter"><div class="bars${live ? ' live' : ''}" aria-hidden="true">${'<i></i>'.repeat(24)}</div><p class="state">${t}</p></div>`);
      const go = () => { S.mic = true; view('Can it hear you?', VOICE_LINE); meter('Listening…', true); hyper.set('listening'); hyper.speaking = true; later(2100, () => { hyper.speaking = false; hop(); scene.querySelector('.bars').classList.remove('live'); html(scene.querySelector('.state'), '<span class="ok">✓ Hyper hears you</span>'); finish('Loud and clear.', 'It listens only while you hold the fn key. Never in between.'); }); };
      const ask = () => askMic(go, () => { const b = words.querySelector('[data-main]'); b.onclick = () => askSwitch('Microphone', 'So Hyper can hear you when you press the fn key.', go); html(scene.querySelector('.state'), 'The microphone is off'); b.textContent = 'Open System Settings'; cue('macOS does not ask twice, but you can switch it on there. Or skip this and look around first.'); });
      view('Can it hear you?', 'To hear you when you press the fn key. macOS asks once.', '<button class="btn main" data-main>Allow the microphone</button><p class="fine" data-cue></p>'); meter('Quiet for now', false); words.querySelector('[data-main]').onclick = ask; } },

    { id: 'speech', title: 'A key for hearing you', seconds: 150, setup: true, at: 545, enter() { service('speech'); } },

    { id: 'ana', title: 'Answer Ana by voice', seconds: 35, at: 551, needs: ['mic', 'speech'], enter() {
      stage(`<div class="pane chat"><header><span class="face" aria-hidden="true">A</span>Ana</header><div class="talk"></div><div class="reply hot"><p aria-label="Your answer"><span class="caret"></span></p><button class="btn" data-send disabled>Send</button></div></div>`);
      const box = scene.querySelector('.talk'), field = scene.querySelector('.reply p'), msg = (c, h) => make('msg ' + c, h, box);
      msg('', 'Morning! Still on for Thursday? And could you bring the photos?');
      const need = missing(this.needs); if (need.length) { scene.querySelector('.chat header').insertAdjacentHTML('beforeend', TAG);
        example('Ana wrote. You would talk.', PHRASE.ana, need, () => { html(field, `<span class="sample">${PHRASE.ana}</span>`); scene.querySelector('.reply').classList.remove('hot'); }, 'You hold the fn key, talk, and your words appear. This one was an example: nothing was heard.'); return; }
      view('Ana wrote. Answer her.', 'Hold the fn key, talk, let go.', holdKey(PHRASE.ana));
      listen(words, PHRASE.ana, () => { html(field, `<span class="lit">${PHRASE.ana}</span><span class="caret"></span>`); talk = null; view('There it is.', 'Hyper wrote it where you were typing. Sending is up to you.', '<button class="btn main" data-main>Send it</button>'); const b = words.querySelector('[data-main]'), send = () => {
        html(field, ''); scene.querySelector('.reply').classList.remove('hot'); scene.querySelector('[data-send]').disabled = true; msg('me', PHRASE.ana); b.remove(); later(500, () => { const d = msg('dots', '<i></i><i></i><i></i>'); later(1000, () => { d.remove(); msg('', 'Perfect! That was quick.'); finish('You did not type a word.', 'You held the fn key and talked.'); }); }); };
        b.onclick = send; const sb = scene.querySelector('[data-send]'); sb.disabled = false; sb.onclick = send; b.focus({ preventScroll: true }); }); } },

    { id: 'word', title: 'Fix a name once', seconds: 50, optional: true, off: true, at: 553, needs: ['mic', 'speech'], enter() {
      const need = missing(this.needs), row = (t) => stage(`<div class="pane chat"><header><span class="face" aria-hidden="true">A</span>Ana${need.length ? TAG : ''}</header><div class="talk"><div class="msg">Where do we print them?</div></div><div class="reply hot"><p aria-label="Your answer">${t}</p></div></div>`);
      const fix = () => { talk = null; row('<input id="fix" value="Bright well" size="10" aria-label="The name, as it should be" autocomplete="off" spellcheck="false"> opens at ten.<button class="btn" data-save>Save</button>');
        view('Not quite its name.', 'The shop is Brightwell. Type it the right way, and press Return.', '<p class="fine" data-cue></p>'); const n = scene.querySelector('#fix'); n.focus({ preventScroll: true }); n.select();
        const save = () => { const v = n.value.trim(); if (v !== 'Brightwell') { cue('Almost: Brightwell, in one word.'); n.focus(); return; } S.word = true; row('<span class="lit">Brightwell</span> opens at ten.'); hop();
          if (need.length) return finish('Every name you fix stays fixed.', `Brightwell is in your dictionary, ready for when Hyper has ${listed(need)}.`, { fix: need[0] });
          view('Now say it again.', 'Brightwell is in your dictionary.', holdKey(PHRASE.word)); later(1100, () => { if (!talk?.busy && !settled) row('<span class="caret"></span>'); }); listen(words, PHRASE.word, () => { row(`<span class="lit">${PHRASE.word}</span><span class="caret"></span>`); finish('Right this time.', 'Every name you fix stays fixed.'); }); talk.key.focus({ preventScroll: true }); };
        n.onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); save(); } }; scene.querySelector('[data-save]').onclick = save; };
      row('<span class="caret"></span>');
      if (need.length) return example('Some names are hard.', PHRASE.word, need, () => {}, '', fix);
      view('Some names are hard.', 'Ana asks which shop. Tell her.', holdKey(PHRASE.word)); listen(words, PHRASE.word, fix); } },

    { id: 'anywhere', title: 'Let it work in every app', seconds: 60, setup: true, at: 555, enter() {
      stage(''); front(true); pad.value = 'Weekend\n\n';
      const paint = () => { view('Now in every app.', 'Ana was in this window. For the rest of your Mac, macOS wants two yeses.', [['im', 'Input Monitoring', 'To notice the fn key'], ['ax', 'Accessibility', 'To paste where you type']].map(([k, n, why]) => `<div class="perm"><div><b>${n}</b><span>${why}</span></div>${S[k] ? '<span class="ok">✓ On</span>' : `<button class="btn" data-p="${k}" aria-label="Allow ${n}">Allow</button>`}</div>`).join('') + (S.im && !S.ax ? '<button class="link" data-without>Go on without it: Hyper copies, you press ⌘V</button>' : ''));
        $('act').style.gap = '0'; words.querySelectorAll('[data-p]').forEach((b) => { b.onclick = () => { const im = b.dataset.p === 'im'; askSwitch(im ? 'Input Monitoring' : 'Accessibility', im ? 'So Hyper notices when you hold the fn key.' : 'So Hyper can paste your words where you type.', () => { S[b.dataset.p] = true; if (!im) S.copyOnly = false; hyper.set('done'); later(700, () => hyper.set('idle')); if (S.im && S.ax) speak(); else paint(); }); }; });
        const w = words.querySelector('[data-without]'); if (w) { w.style.marginTop = '12px'; w.onclick = () => { S.copyOnly = true; speak(); }; } words.querySelector('[data-p]')?.focus({ preventScroll: true }); };
      const tidied = () => S.keys.text || !enabled.text;
      const landed = () => { hush(); S.raw = !tidied(); type(S.raw ? PHRASE.notes : PHRASE.tidy); finish('It works anywhere.', S.raw ? 'Word for word, even the “um”. Something can be done about that.' : 'Mail, notes, chat: wherever the cursor is.'); };
      const speak = () => { const need = missing(['mic', 'speech']); if (need.length) { finish(S.copyOnly ? 'Then you paste.' : 'macOS says yes.', `Hyper still needs ${listed(need)}. After that it writes here too.`, { fix: need[0] }); return; } view('Try it in Notes.', 'The fn key again, in another app.', holdKey(PHRASE.notes)); listen(words, PHRASE.notes, () => { if (!S.copyOnly) return landed();
        talk = null; view('Copied.', 'Your words are ready. Press ⌘V to paste them in Notes.', '<button class="btn main" data-main>⌘V</button>'); cur.paste = landed; const b = words.querySelector('[data-main]'); b.onclick = landed; b.focus({ preventScroll: true }); }); talk.key.focus({ preventScroll: true }); };
      if (S.im && S.ax) speak(); else paint(); }, leave() { front(false); this.paste = null; } },

    { id: 'text', title: 'A key for tidying and understanding', seconds: 120, setup: true, at: 558, enter() { service('text'); } },

    { id: 'task', title: 'Ask Hyper to do something', seconds: 25, at: 564, needs: ['mic', 'speech', 'text'], enter() {
      S.task = null; S.off.plants = false; const clock = () => `<div class="big" aria-hidden="true">${hhmm(clockAt)}</div>`, need = missing(this.needs);
      if (need.length) { stage(clock() + todayPane()); armTicks(); scene.querySelector('.today h2').insertAdjacentHTML('beforeend', TAG); example('You would call it by name.', PHRASE.task, need, () => { stage(clock() + todayPane(true, true)); armTicks(); }, 'Start with “Hyper” and it acts. This one was an example: nothing was added.'); return; }
      const start = (lead) => { stage(`<div class="big" aria-hidden="true">${hhmm(clockAt)}</div>${todayPane()}`); armTicks(); view('Now call it by name.', lead, holdKey(PHRASE.task));
        listen(words, PHRASE.task, () => { S.task = true; stage(`<div class="big" aria-hidden="true">${hhmm(clockAt)}</div>${todayPane(true)}`); armTicks(); hyper.fadeT = 1; hyper.set('idle'); hyper.play('jot');   // <!-- needs 1276: note -->
          const undo = () => { hush(); S.task = null; calm(); start('Undone, as if you never said it. Say it again, or skip this.'); talk.key.focus({ preventScroll: true }); };
          show('', '<h2>Added</h2><p>Water the plants · today 11:00</p><div class="keys"><button data-k="undo">Undo<kbd>⌘Z</kbd></button><button data-k="close">Close<kbd>esc</kbd></button></div>', { undo, close: hush }); finish('Done, not written down.', 'Start with “Hyper” and it acts. If it was wrong, Undo is right there.'); }); };
      start('It starts with “Hyper”, so it does it instead of typing it.'); } },

    { id: 'alert', title: 'Hyper speaks first', seconds: 20, at: 565, enter() {
      S.off.plants = false; const sample = !S.task; stage(`<div class="big" aria-hidden="true">${hhmm(clockAt)}</div>${todayPane(false, sample)}`); view('Now do nothing.', sample ? 'As an example, say Hyper has “water the plants” on your list, for eleven. Get on with your morning.' : 'Get on with your morning.'); armTicks();
      later(1300, () => { clockRun = { a: 565, b: 650, t: 0, d: reduce() ? .01 : 2.4, then: ring }; });
      const ring = () => { hyper.o.what = 'task'; hyper.play('bell');   // <!-- needs 1276: bell --> and the bubble that comes with it
        later(hyper.still ? 0 : 550, () => { const open = () => { hush(); calm(); scene.innerHTML = `<div class="big" aria-hidden="true">10:50</div>${todayPane(true, sample)}`; armTicks(() => finish('One thing less.', 'Hyper kept an eye on it, so you did not have to.')); finish('Hyper kept an eye on it.', 'Watered them already? Tick it off.'); };
          const n = show('says', `<h2>Due in 10\u00a0min · 11:00</h2><p>Water the plants</p><small>↵ Open · esc Close</small><div class="keys"><button class="go" data-k="go">Open Today</button><button data-k="close">Close</button></div><div class="strip"><i></i></div>${TIP}`, { go: open, close: () => { hush(); hyper.stop(); hyper.flag = true; hyper.arrive(); finish('Hyper kept an eye on it.', 'Leave it for later, and a small mark stays on Hyper.'); } });
          view('Ten to eleven.', `You did not look at the clock. Hyper did. Answer it, right beside it.${sample ? ' It is only an example.' : ''}`, '<p class="point"><svg viewBox="0 0 32 32" aria-hidden="true"><path d="M4 16H27M18 7l9 9-9 9" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/></svg>Hyper is waiting</p>'); placeBeside(); n.querySelector('.go').focus({ preventScroll: true }); }); }; } },

    { id: 'end', title: 'The rest of the day', seconds: 15, at: 652, needs: ['mic', 'speech', 'text', 'anywhere'], enter() {
      $('icon').classList.add('ping');
      const need = missing(this.needs), mute = need.some((k) => k !== 'anywhere'), tryIt = mute ? '' : '<span class="try" aria-hidden="true">Try it</span>', waits = '<p class="fine">This guide waits in the menu bar, up there.</p>';
      if (need.length) { view('Almost ready.', `Hyper still needs ${listed(need)}.`, `<button class="btn main" data-main>${NAMES[need[0]][1]}</button><button class="btn" data-day>Leave it for later</button>${waits}`); words.querySelector('[data-main]').onclick = () => backTo(need[0]); words.querySelector('[data-day]').onclick = () => shut(); }
      else { view('The rest of the day is yours.', S.copyOnly ? 'Hold the fn key in any app and talk, then press ⌘V. Hyper stays where you left it.' : 'Hold the fn key in any app and talk. Hyper stays where you left it.', `<button class="btn main" data-main>Start my day</button>${waits}`); words.querySelector('[data-main]').onclick = () => shut(); }
      stage(`<div class="pane next">${mute ? '<p>What you can say then</p>' : ''}<button data-t="0">${tryIt}“Hyper, what’s on today?”<small>Ask about your day</small></button><button data-t="1">${tryIt}“Hyper, make this shorter”<small data-long><mark>Could you maybe let me know at some point if Thursday still works?</mark></small></button><button data-t="2">${tryIt}“Hyper, remind me to call the dentist tomorrow at 10”<small>It tells you when the time comes</small></button></div>`);
      const run = (b, f) => { b.classList.add('used'); hush(); calm(); hyper.set('listening'); hyper.speaking = true; later(900, () => { hyper.speaking = false; hyper.set('working'); }); later(1500, () => { hop(); f(b); }); };
      const does = [() => show('', `<h2>What’s on today?</h2><p>${[S.task && !S.off.plants && 'Water the plants, at 11:00.', !S.off.photos && 'Bring Ana the photos, Thursday.'].filter(Boolean).join('<br>') || 'Nothing left on your list.'}</p><div class="keys"><button data-k="close">Close<kbd>esc</kbd></button></div>`, { close: hush }),
        (b) => html(b.querySelector('small'), '<span class="lit">Does Thursday still work?</span>'),
        () => show('', '<h2>Added</h2><p>Call the dentist · tomorrow 10:00</p><div class="keys"><button data-k="undo">Undo<kbd>⌘Z</kbd></button><button data-k="close">Close<kbd>esc</kbd></button></div>', { undo: hush, close: hush })];
      scene.querySelectorAll('[data-t]').forEach((b) => { b.disabled = mute; b.onclick = () => { timers.forEach(clearTimeout); timers = []; run(b, does[+b.dataset.t]); }; }); settled = true; }, leave() { $('icon').classList.remove('ping'); } },
  ];
  const enabled = Object.fromEntries(DEFS.map((d) => [d.id, !d.off]));
  const flow = () => DEFS.filter((d) => enabled[d.id] || d === cur);

  function front(on) { notes.inert = S.open && !on; notes.classList.toggle('front', on); guide.classList.toggle('behind', on); $('appname').textContent = on ? 'Notes' : 'HyperMe'; notes.style.transform = on ? `translate(${Math.min(guide.offsetLeft + 340 + 252, W - 448) - 32}px, ${guide.offsetTop + 44 - 60}px)` : ''; }
  const type = (t) => { pad.value = pad.value.replace(/\s*$/, '\n') + '\n' + t + '\n'; pad.scrollTop = 1e4; };

  function leave() { timers.forEach(clearTimeout); timers = []; clockRun = null; talk = null; holding = null; if (glide) glide.then = null; hush(); if (!veil.hidden) { veil.hidden = true; veil.innerHTML = ''; } $('landing').hidden = true; drag = null; hyper.held = null; hyper.div.classList.remove('held'); calm(); cur?.leave?.(); }
  function go(id) {
    const d = DEFS.find((x) => x.id === id); if (!d) return false; leave(); html($('padfoot'), '').hidden = true; cur = d; settled = false; S.open = true; guide.classList.remove('gone'); guide.inert = false; $('appname').textContent = 'HyperMe'; S.clip = null; $('sun').hidden = id !== 'hello';
    if (id !== 'hello') { if (!S.out) { S.out = true; moveTo(home(), HOUSE, size > HOUSE + 4 && S.shown ? 520 : 0); } else setSize(wantSize = HOUSE); }
    S.shown = true; setClock(d.at); $('skip').style.visibility = id === 'end' ? 'hidden' : ''; notes.inert = true; d.enter(); timeline();
    if (veil.hidden) words.querySelector('[data-hold], [data-main]')?.focus({ preventScroll: true }); return true;
  }
  // After a detour for something missing: the next missing thing, or back to where they were.
  function next() {
    if (S.back) { const b = DEFS.find((d) => d.id === S.back), m = settled ? missing(b.needs || [])[0] : null; if (m) return go(m); S.back = null; if (enabled[b.id]) return go(b.id); }
    const n = after(); if (n) go(n.id); else shut(); }
  const after = () => DEFS.slice(DEFS.indexOf(cur) + 1).find((d) => enabled[d.id]);
  const skip = () => { if (!settled && cur.setup) S.skip.add(cur.id); next(); };
  function timeline() {
    const f = flow(), n = f.length, i = f.indexOf(cur), at = (k) => (n < 2 ? 100 : 1 + (k / (n - 1)) * 98);
    html($('day'), `<span class="run" style="width:${at(Math.max(0, i))}%"></span>` + f.map((d, k) => `<span class="tick ${k < i ? 'done' : k === i ? 'on' : ''}" style="left:${at(k)}%" title="${d.title}"></span>`).join('')); $('day').setAttribute('aria-label', `${cur.title}, part ${i + 1} of ${n}`);
  }
  // The guide goes up to its place in the menu bar and the Mac is theirs: Notes is there to keep talking.
  function shut() {
    // The place is kept: closing in the middle of a step comes back to it, closing at its end comes back to the next one.
    if (cur) { S.place = cur.id === 'end' ? null : S.back || (settled ? after()?.id : cur.id) || null; S.back = null; }
    const from = S.place ? DEFS.findIndex((d) => d.id === S.place) : DEFS.length, lack = ['mic', 'speech', 'anywhere'].filter((k) => enabled[k] && (S.skip.has(k) || (!S.done.has(k) && DEFS.findIndex((d) => d.id === k) >= from)));
    leave(); if (!S.out) { S.out = true; moveTo(home(), HOUSE, 420); } cur = null; S.open = false; notes.inert = false; guide.classList.add('gone'); guide.inert = true; $('appname').textContent = 'Notes'; const f = $('padfoot'); f.hidden = false;
    pad.focus({ preventScroll: true }); pad.setSelectionRange(1e4, 1e4);
    if (lack.length) { html(f, `<span>Hyper still needs ${listed(lack)}. ${S.place ? 'The guide can go on from here or the menu bar.' : 'The guide is in the menu bar.'}</span><button class="btn" data-fix>${S.place ? 'Go on with the guide' : NAMES[lack[0]][1]}</button>`); f.querySelector('button').onclick = () => { if (S.place) resume(); else { S.back = 'end'; go(lack[0]); } }; return; }
    let k = 0; const more = ['Ask Ana about the train.', 'Brunch on Sunday, somewhere quiet.', 'Find the camera.'];
    const arm = () => { S.clip = null; html(f, '<button class="fn small" data-hold aria-label="Hold fn to talk"><span>fn</span></button><span>Hold it, here or in any app, and talk.</span>'); listen(f, more[k % more.length], () => { const t = more[k++ % more.length]; if (!S.copyOnly) { type(t); arm(); return; }
      talk = null; S.clip = () => { type(t); arm(); }; html(f, '<button class="btn" data-paste>⌘V</button><span>Copied. Press ⌘V to paste.</span>'); f.querySelector('button').onclick = S.clip; }); }; arm(); }
  function resume() { const at = DEFS.findIndex((d) => d.id === S.place), n = DEFS.slice(at).find((d) => enabled[d.id]); S.place = null; go(n ? n.id : 'end'); }

  $('skip').onclick = skip; $('close').onclick = shut;
  const menu = (on) => { $('menu').hidden = !on; $('icon').setAttribute('aria-expanded', String(on)); if (on) { $('resume').hidden = S.open || !S.place; $('menu').style.left = Math.min($('icon').offsetLeft, W - 224) + 'px'; ($('resume').hidden ? $('again') : $('resume')).focus(); } };
  $('icon').onclick = () => menu($('menu').hidden); $('resume').onclick = () => { menu(false); resume(); }; $('again').onclick = () => { menu(false); reset(); }; document.addEventListener('pointerdown', (e) => { if (!e.target.closest('#menu, #icon')) menu(false); });

  document.addEventListener('keydown', (e) => {
    const t = e.target, typing = t === pad || t.tagName === 'INPUT', onButton = t.closest?.('button') && !('hold' in t.dataset);
    if (e.key === 'Escape') { if (!$('menu').hidden) { menu(false); $('icon').focus(); } else if (!veil.hidden) { const f = veil._esc; away(); if (f && f !== away) f(); } else if (card) card.keys.close?.(); return; }
    if (!veil.hidden) { if (e.key === 'Tab') { const b = [...veil.querySelectorAll('button')], i = b.indexOf(document.activeElement); e.preventDefault(); b[(i + (e.shiftKey ? -1 : 1) + b.length) % b.length].focus(); } return; }
    if ((e.metaKey || e.ctrlKey) && e.key === 'z' && card?.keys.undo && !typing) { e.preventDefault(); card.keys.undo(); return; }
    if ((e.metaKey || e.ctrlKey) && e.key === 'v' && S.clip) { e.preventDefault(); S.clip(); return; }
    if ((e.metaKey || e.ctrlKey) && e.key === 'v' && cur?.paste) { e.preventDefault(); cur.paste(); return; }
    if (e.code === 'Space' && talk && !typing && !onButton) { e.preventDefault(); if (!e.repeat) down(); return; }
    if (e.key === 'Enter' && !e.repeat && !typing && !onButton) { const b = words.querySelector('[data-main], [data-move]'); if (card?.keys.go) { e.preventDefault(); card.keys.go(); } else if (b && S.open) { e.preventDefault(); b.click(); } }
  });
  document.addEventListener('keyup', (e) => { if (e.code === 'Space' && holding) { e.preventDefault(); up(); } });
  window.addEventListener('blur', () => { up(); drop(); });

  function layout() {
    scale = Math.min(1, innerWidth / 1180, innerHeight / 720); W = innerWidth / scale; H = innerHeight / scale; Object.assign(screen.style, { width: W + 'px', height: H + 'px', transform: scale === 1 ? '' : `scale(${scale})` });
    guide.style.left = Math.round((W - 880) / 2 - 40) + 'px'; guide.style.top = Math.round(clamp((H - 520) / 2 - 76, 44, 200)) + 'px';
    if (cur?.id === 'hello' && !S.out) { moveTo(spot(), LARGE, 0); const h = home(); Object.assign($('landing').style, { left: h.x - 8 + 'px', top: h.y - 8 + 'px' }); } else if (hyper.x !== undefined) put(hyper.x, hyper.y); if (cur?.id === 'anywhere') front(true);
  }
  window.addEventListener('resize', layout);
  function setTheme(t) { document.documentElement.dataset.theme = t === 'dark' ? 'dark' : 'light'; }
  function setEnabled(id, on) { if (!(id in enabled)) return; enabled[id] = !!on; if (!cur) return; if (id === cur.id && !on) next(); else if (cur.needs?.includes(id) && S.skip.has(id) && !(settled && cur.id !== 'end')) go(cur.id); else timeline(); }
  function reset() { leave(); cur = null; const was = S.shown; S = fresh(); S.shown = was; pad.value = 'Weekend\n'; setSize(wantSize = HOUSE); const f = flow(); const h = home(); put(h.x, h.y); if (f.length) go(f[0].id); else shut(); }

  let last = performance.now(), lastK = -1;
  function frame(now) {
    const dt = clamp((now - last) / 1000, 0, .05); last = now; tNow += dt; const k = Math.floor(tNow * 30); if (k !== lastK) { lastK = k; lvl = voice(tNow); lvlTick++; const live = scene.querySelector('.bars.live'); if (live) [...live.children].forEach((b, i) => { b.style.height = Math.max(6, 72 * lvl * (.35 + .65 * Math.sin(Math.PI * (i + .5) / 24)) * (reduce() ? .8 : .7 + .3 * Math.abs(Math.sin(tNow * 11 + i * 1.7)))) + 'px'; }); }
    if (holding) heard(dt);
    if (glide) { const g = glide; g.t += dt; const u = 1 - Math.pow(1 - clamp(g.t / g.d), 3); setSize(lerp(g.from.s, g.to.s, u)); wantSize = g.to.s; put(lerp(g.from.x, g.to.x, u), lerp(g.from.y, g.to.y, u)); if (g.t >= g.d) { glide = null; g.then?.(); } }
    else if (Math.abs(size - wantSize) > .3) { setSize(lerp(size, wantSize, 1 - Math.exp(-dt * 16))); if (drag?.p) put(drag.p.x - drag.gx * size, drag.p.y - drag.gy * size); else put(hyper.x, hyper.y); } else if (size !== wantSize) setSize(wantSize);
    if (hyper.held && drag) { const s = hyper.held, target = clamp(-drag.v * 2.2, -26, 26); drag.v *= Math.exp(-dt * 9); drag.rv += (target - s.rot) * 90 * dt; drag.rv *= Math.exp(-dt * 5); s.rot += drag.rv * dt; }
    if (clockRun) { const c = clockRun; c.t += dt; setClock(lerp(c.a, c.b, smooth(clamp(c.t / c.d)))); if (c.t >= c.d) { clockRun = null; c.then(); } }
    hyper.tick(dt); if (location.hash !== '#selftest') requestAnimationFrame(frame);
  }

  window.GUIDE = { steps: DEFS.map(({ id, title, seconds, optional, setup }) => ({ id, title, seconds, optional: !!optional, setup: !!setup })), go, setEnabled, setTheme, reset, get current() { return cur ? cur.id : "over"; } };
  const hash = new URLSearchParams(location.hash.slice(1));
  setTheme(hash.get('theme') || (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'));
  S = fresh(); layout(); reset();
  if (location.hash === '#selftest') setInterval(() => frame(performance.now()), 16); else requestAnimationFrame(frame);
  if (hash.get('step')) go(hash.get('step'));
  window.addEventListener('hashchange', () => { const h = new URLSearchParams(location.hash.slice(1)); if (h.get('theme')) setTheme(h.get('theme')); if (h.get('step')) go(h.get('step')); });

  // ---------- #selftest: plays the whole flow as a person would, and #step=x&do=n for pictures ----------
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const until = async (f, what, ms = 9000) => { const t = performance.now(); while (!f()) { if (performance.now() - t > ms) throw new Error(`${cur?.id}: waited for ${what}`); await wait(30); } };
  const q = (s) => screen.querySelector(s), title = () => words.querySelector('h1')?.textContent || '';
  const click = (s) => { const n = typeof s === 'string' ? q(s) : s; if (!n || n.hidden) throw new Error(`${cur?.id}: no ${s}`); n.click(); };
  const ptr = (n, type, x, y) => n.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, clientX: x * scale, clientY: y * scale }));
  const hold = async (ms) => { ptr(q('[data-hold]'), 'pointerdown', 0, 0); if (ms) await wait(ms); else await until(() => holding?.told, 'the whole phrase'); ptr(q('[data-hold]'), 'pointerup', 0, 0); };
  const holdSpace = async () => { document.body.dispatchEvent(new KeyboardEvent('keydown', { code: 'Space', key: ' ', bubbles: true })); await until(() => holding?.told, 'the whole phrase'); document.body.dispatchEvent(new KeyboardEvent('keyup', { code: 'Space', key: ' ', bubbles: true })); };
  const carry = async (x, y) => { const a = { x: hyper.x + size / 2, y: hyper.y + size / 2 }; ptr(hyper.div, 'pointerdown', a.x, a.y); for (let i = 1; i <= 12; i++) { ptr(hyper.div, 'pointermove', lerp(a.x, x, i / 12), lerp(a.y, y, i / 12)); await wait(16); } ptr(hyper.div, 'pointerup', x, y); };
  const main = () => click('#words [data-main]'), ready = () => until(() => settled && q('#words [data-main]'), 'the way on');
  const key = async () => { main(); click('[data-c]'); click('[data-c]'); main(); await ready(); };
  const eq2 = (a, b) => { if (a !== b) throw new Error(`${cur?.id}: ${a}, not ${b}`); };
  const typeFix = async () => { await until(() => q('#fix'), 'the wrong name'); const n = q('#fix'); eq2(n.value, 'Bright well'); click('[data-save]'); if (!q('#fix')) throw new Error('word: saved the wrong name'); n.value = 'Brightwell'; n.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); };
  const PLAY = {
    hello: async () => { await carry(guide.offsetLeft + 500, guide.offsetTop + 200); if (S.out) throw new Error('hello: a drop inside the window counted'); await wait(500); await carry(W - 90, H - 200); await ready(); if (!S.out) throw new Error('hello: not out'); await until(() => Math.abs(size - HOUSE) < 1, 'real size'); },
    mic: async () => { main(); click('[data-n]'); eq2(q('#words [data-main]').textContent, 'Open System Settings'); main(); click('.switch'); await ready(); }, speech: key,
    ana: async () => { await hold(150); if (settled) throw new Error('ana: a short press counted'); await hold(); await until(() => title() === 'There it is.', 'the text'); main(); await ready(); },
    word: async () => { await hold(); await typeFix(); await hold(); await ready(); },
    anywhere: async () => { click('[data-p=im]'); click('.switch'); await until(() => q('[data-without]'), 'the way without it'); click('[data-without]'); await holdSpace(); await until(() => title() === 'Copied.', 'the copy'); document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'v', metaKey: true, bubbles: true })); await ready(); if (!pad.value.includes(S.keys.text ? PHRASE.tidy : PHRASE.notes)) throw new Error('anywhere: nothing in Notes'); },
    text: key,
    task: async () => { await hold(); await until(() => card, 'the card'); click('.card [data-k=undo]'); if (S.task || q('[data-plants]')) throw new Error('task: undo left it'); await hold(); await until(() => card, 'the card'); await ready(); if (!q('[data-plants]')) throw new Error('task: not in Today'); },
    alert: async () => { await until(() => card, 'the alert'); click('.card [data-k=go]'); click('[data-plants] button'); await ready(); }, end: async () => { click('[data-t="0"]'); await until(() => card, 'the answer'); click('[data-t="1"]'); await until(() => q('.next .lit'), 'the shorter text'); },
  };
  async function selftest() {
    const errors = []; window.addEventListener('error', (e) => errors.push(e.message)); const eq = (a, b, m) => { if (a !== b) throw new Error(`${m}: ${a}, not ${b}`); };
    let result; try {
      setEnabled('word', true); reset(); for (const d of DEFS) { eq(cur?.id, d.id, 'order'); await PLAY[d.id](); if (scene.scrollWidth > scene.clientWidth + 1 || words.scrollHeight > words.clientHeight + 1) throw new Error(`${d.id}: text runs past its place`); main(); }
      eq(S.open, false, 'closed'); await hold(); await until(() => S.clip, 'the copy, with no permission to paste'); click('[data-paste]'); await until(() => pad.value.includes('train'), 'words after the guide'); click('#icon'); click('#again'); eq(cur.id, 'hello', 'open again'); const seenOpen = async (m) => { await wait(300); if (guide.classList.contains('gone') || guide.inert || getComputedStyle(guide).visibility !== 'visible' || getComputedStyle(guide).opacity !== '1') throw new Error(`${m}: no window`); }; await seenOpen('again after the end'); click('#close'); await wait(300); click('#icon'); click('#again'); await seenOpen('again after closing');
      DEFS.forEach((d) => { if (d.setup || d.optional) setEnabled(d.id, false); }); const seen = []; while (cur) { seen.push(cur.id); if (cur.id === 'end') main(); else click('#skip'); } eq(seen.join(), 'hello,ana,task,alert,end', 'short version by skipping'); await wait(700); eq(Math.round(size), HOUSE, 'Hyper at its real size after skipping');
      // AC of the gate, 1: nothing works that could not. Skip all four, look at each step, then mend them from the end.
      DEFS.forEach((d) => setEnabled(d.id, !d.off)); setEnabled('word', true); reset(); click('#skip'); click('#skip'); await key(); eq(title(), 'The key works.', 'a key with no microphone'); reset(); click('#skip'); click('#skip'); click('#skip');
      for (const id of ['ana', 'word', 'anywhere', 'text', 'task']) { eq(cur.id, id, 'skipping'); if (cur.setup) { click('#skip'); continue; } if (talk || q('[data-hold]') || !scene.querySelector('.example')) throw new Error(`${id}: works without what it needs`);
        main(); if (id === 'word') await typeFix(); await ready(); if (hyper.state === 'listening' || card || S.task) throw new Error(`${id}: Hyper did what it could not`); if (id === 'ana') { click('[data-fix]'); eq(cur.id, 'mic', 'the way to what is missing'); click('#skip'); eq(cur.id, 'ana', 'and back'); click('#skip'); } else main(); }
      eq(cur.id, 'alert', 'after the task'); if (!words.innerText.includes('example')) throw new Error('alert: not said to be an example: ' + words.innerText); await PLAY.alert(); main(); eq(title(), 'Almost ready.', 'the end with things missing'); if (q('[data-t]').disabled !== true) throw new Error('end: phrases that cannot work');
      main(); for (const id of ['mic', 'speech', 'anywhere', 'text']) { if (id === 'anywhere') continue; eq(cur.id, id, 'mending'); await PLAY[id](); main(); } eq(cur.id, 'anywhere', 'mending'); await PLAY.anywhere(); main(); eq(title(), 'The rest of the day is yours.', 'all mended');
      click('[data-t="0"]'); await until(() => card, 'the answer'); if (card.n.innerText.includes('plants') || !card.n.innerText.includes('photos')) throw new Error('end: the answer is not the list');
      reset(); click('#skip'); setEnabled('mic', false); eq(cur.id, 'speech', 'mic switched off'); await key(); eq(title(), 'It heard you.', 'switched off counts as in place'); setEnabled('mic', true);
      // 8: closing keeps the place, and says what is missing.
      reset(); await PLAY.hello(); click('#close'); if (talk || !q('#padfoot [data-fix]')) throw new Error('close: dictation before the microphone'); click('#icon'); if (q('#resume').hidden) throw new Error('menu: no way to go on'); click('#resume'); eq(cur?.id, 'mic', 'going on'); await seenOpen('going on'); if (hyper.x < 1) throw new Error('going on: Hyper moved');
      await PLAY.mic(); main(); await key(); main(); eq(cur.id, 'ana', 'on the way'); click('#close'); click('#icon'); click('#resume'); eq(cur.id, 'ana', 'going on in the middle'); if (!talk) throw new Error('going on: ana lost what was done');
      reset(); go('ana'); setEnabled('ana', false); eq(cur.id, 'word', 'switching off the step on screen'); DEFS.forEach((d) => { if (d.setup || d.optional) setEnabled(d.id, false); }); eq(cur.id, 'task', 'and the ones after'); setEnabled('ana', true); setEnabled('mic', true); go('mic'); main(); click('[data-y]'); setEnabled('mic', false); eq(cur.id, 'ana', 'leaving in the middle'); await wait(2500); eq(title(), 'Ana wrote. Answer her.', 'nothing late from the step before');
      click('#close'); eq(S.open, false, 'close'); setTheme('dark'); eq(document.documentElement.dataset.theme, 'dark', 'theme'); setEnabled('speech', true); go('speech'); click('[data-other]'); click('[data-k=openai]'); await key(); go('text'); eq(title(), 'One key does both.', 'one key for both'); setEnabled('text', true); reset(); go('text'); await key(); click('[data-second]'); await key(); eq(title(), 'Groq first, then OpenAI.', 'a second service'); eq(S.service.text, 'groq', 'Groq stays');
      go('anywhere'); click('[data-p=im]'); click('.switch'); await until(() => q('[data-p=ax]') && veil.hidden, 'the second switch'); click('[data-p=ax]'); click('.switch'); await until(() => talk, 'the key again'); await hold(); await ready();
      if (errors.length) throw new Error(errors[0]); result = 'PASS';
    } catch (e) { result = 'FAIL ' + e.message; }
    document.title = result; const p = document.createElement('pre'); p.id = 'result'; p.textContent = result; document.body.append(p);
  }
  if (location.hash === '#selftest') selftest(); else if (hash.get('done')) PLAY[cur.id]?.();
})();
