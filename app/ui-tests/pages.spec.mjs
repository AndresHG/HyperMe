// One screenshot per page per theme, compared with the approved image, and a layout check: no
// text runs past its box unless it is cut with an ellipsis, and no two pieces of text overlap.
// Run: npm test. Update the approved images after a change you mean: npm run update.
import { test, expect } from '@playwright/test';

// Text that runs out of its box or lies on other text, in the page `root`, inside the elements
// that `scope` selects (a sheet, over a page whose text it covers).
async function layoutProblems(root, scope = 'body') {
  return root.evaluate((scope) => {
    const problems = [];
    const leaves = [...document.querySelectorAll(`${scope} *`)].filter((el) => {
      if (!el.offsetParent && getComputedStyle(el).position !== 'fixed') return false;
      const own = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
      if (!own) return false;
      const r = el.getBoundingClientRect();
      return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== 'hidden';
    });
    for (const el of leaves) {
      const s = getComputedStyle(el);
      const cut = s.textOverflow === 'ellipsis' || s.overflow === 'hidden' || s.overflowX === 'hidden';
      if (!cut && el.scrollWidth > el.clientWidth + 1 && s.display !== 'inline') {
        problems.push(`runs past its box: "${el.textContent.trim().slice(0, 40)}"`);
      }
    }
    // Overlap of text lines, by their glyph boxes.
    const boxes = leaves.flatMap((el) => {
      const range = document.createRange();
      return [...el.childNodes].filter((n) => n.nodeType === 3 && n.textContent.trim()).flatMap((n) => {
        range.selectNodeContents(n);
        // Text cut by an ancestor (an ellipsis, a scroller) only shows inside that ancestor.
        let clip = { left: -1e9, top: -1e9, right: 1e9, bottom: 1e9 };
        for (let a = el; a && a !== document.body; a = a.parentElement) {
          if (getComputedStyle(a).overflow !== 'visible') {
            const c = a.getBoundingClientRect();
            clip = { left: Math.max(clip.left, c.left), top: Math.max(clip.top, c.top), right: Math.min(clip.right, c.right), bottom: Math.min(clip.bottom, c.bottom) };
          }
        }
        return [...range.getClientRects()].map((g) => ({
          r: { left: Math.max(g.left, clip.left), top: Math.max(g.top, clip.top), right: Math.min(g.right, clip.right), bottom: Math.min(g.bottom, clip.bottom) },
          el, text: n.textContent.trim().slice(0, 30),
        }));
      });
    });
    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i], b = boxes[j];
        if (a.el.contains(b.el) || b.el.contains(a.el)) continue;
        const x = Math.min(a.r.right, b.r.right) - Math.max(a.r.left, b.r.left);
        const y = Math.min(a.r.bottom, b.r.bottom) - Math.max(a.r.top, b.r.top);
        if (x > 2 && y > 2) problems.push(`"${a.text}" overlaps "${b.text}"`);
      }
    }
    return problems;
  }, scope);
}

async function open(page, url, size = { width: 900, height: 600 }) {
  await page.clock.setFixedTime(new Date('2026-11-27T09:30:00+01:00'));
  await page.setViewportSize(size);
  await page.goto(url);
  await page.waitForLoadState('networkidle');
}

const home = [
  ['home', 'home.html#home'],
  ['history', 'home.html#history'],
  ['dictionary', 'home.html#dictionary'],
];
for (const [name, url] of home) {
  test(name, async ({ page }) => {
    await open(page, url);
    await expect(page).toHaveScreenshot(`${name}.png`);
    expect(await layoutProblems(page)).toEqual([]);
  });
}

// The 0.2 preview switch (AC-4): off, Home is 0.1: no Today, no task list and no "Hyper, …"
// hint anywhere, and nothing asks for the day; History and the Dictionary are as before.
test('home-preview-off', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = { preview_v0_2: false };
  });
  await open(page, 'home.html#home');
  await expect(page.locator('#greeting')).toBeVisible();
  await expect(page.locator('#today-root')).toHaveCount(0);
  await expect(page.locator('nav .hint')).toHaveText(/^\s*Hold fn to dictate\.\s*$/);
  await expect(page.locator('body')).not.toContainText('Hyper,');
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('home_today');
  expect(await layoutProblems(page)).toEqual([]);
  await page.goto('home.html#history');
  await page.waitForLoadState('networkidle');
  await expect(page.locator('body')).not.toContainText('Hyper,');
  await expect(page.locator('nav a[data-id="history"]')).toHaveClass(/on/);
});

// AC-5: on, Home shows Today and both hints, as the approved home.png shows.
test('home-preview-on', async ({ page }) => {
  await open(page, 'home.html#home');
  await expect(page.locator('#today-root')).toBeVisible();
  await expect(page.locator('nav .hint')).toContainText('Say "Hyper, …" for a command.');
  await expect(page.locator('#home header')).toContainText('Say "Hyper, add a task…"');
});

// Spec 151, AC-16: with the 0.2 preview on, Privacy names the selected text, sent to the cleanup
// provider only when you ask Hyper to edit it; off, the 0.1 words.
for (const on of [true, false]) {
  test(`settings-privacy-voice-edits-${on ? 'on' : 'off'}`, async ({ page }) => {
    await page.addInitScript((value) => {
      window.__mockOverrides = { preview_v0_2: value };
      window.__mockSettingsPatch = { destinations: [{ role: 'cleanup', name: 'Groq', model: 'llama-3.3-70b-versatile', fallback_for: null, on_this_mac: false }] };
    }, on);
    await open(page, 'home.html#home');
    await page.evaluate(() => window.openSettings('privacy'));
    const rows = page.locator('#privacy');
    if (on) {
      await expect(rows).toContainText('the selected text when you ask Hyper to edit it go to');
    } else {
      await expect(rows).toContainText('The transcript, the app name and your dictionary go to');
      await expect(rows).not.toContainText('selected text');
    }
  });
}

// AC-6: Settings → Advanced has the switch, showing the config's value (on in the fixture), and
// switching it saves `[preview] v0_2` and says a restart applies it.
test('settings-preview-switch', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  await page.locator('#general .row[data-words="advanced"] input').check();
  await page.evaluate(() => window.openSettings('advanced'));
  const row = page.locator('#advanced .row[data-words^="preview"]');
  await expect(row).toContainText('0.2 preview');
  await expect(row).toContainText('Takes effect after a restart.');
  const box = row.locator('input[type="checkbox"]');
  await expect(box).toBeChecked();
  await box.uncheck();
  await box.check();
  const saved = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'settings_set').map((c) => c.args));
  expect(saved).toEqual([
    { section: 'preview', key: 'v0_2', value: false },
    { section: 'preview', key: 'v0_2', value: true },
  ]);
});

// Spec 271, slice 1 (R-19, R-19a, AC-10): with the 0.2 preview on, Privacy has Keep chats, its
// days and Clear chats beside the history settings; Clear chats asks once, then calls
// `chat_clear`. Off, none of it shows.
for (const on of [false, true]) {
  test(`privacy-chats-preview-${on ? 'on' : 'off'}`, async ({ page }) => {
    await page.addInitScript((on) => {
      window.__mockOverrides = { preview_v0_2: on };
    }, on);
    await open(page, 'home.html#home');
    await page.evaluate(() => window.openSettings('privacy'));
    const rows = page.locator('#privacy .row[data-words^="chats"]');
    if (!on) {
      await expect(page.locator('#privacy .row[data-words^="history dictation"]')).toBeVisible();
      await expect(rows).toHaveCount(0);
      return;
    }
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(0)).toContainText('Keep chats');
    await expect(rows.nth(0).locator('input[type="checkbox"]')).toBeChecked();
    await expect(rows.nth(1).locator('select')).toHaveValue('30');
    await rows.nth(1).locator('select').selectOption('unlimited');
    const clear = rows.nth(2);
    await expect(clear).toContainText('Clearing history leaves chats');
    await clear.getByRole('button', { name: 'Clear chats' }).click();
    expect(await page.evaluate(() => window.__mockCalls)).not.toContain('chat_clear');
    await clear.getByRole('button', { name: 'Clear all chats' }).click();
    expect(await page.evaluate(() => window.__mockCalls)).toContain('chat_clear');
    const saved = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'settings_set').map((c) => c.args));
    expect(saved).toEqual([{ section: 'history', key: 'chats_retention_days', value: 'unlimited' }]);
    expect(await layoutProblems(page, '.settings')).toEqual([]);
  });
}

// AC-8: the connect dialog's "Hyper, what's on my … calendar?" example is a 0.2 command, so it
// shows only with the switch on.
for (const on of [false, true]) {
  test(`connect-dialog-preview-${on ? 'on' : 'off'}`, async ({ page }) => {
    await page.addInitScript((on) => {
      window.__mockOverrides = {
        preview_v0_2: on,
        connectors_view: {
          rows: [], setup: [], pages: [], privacy: null,
          choices: [{ id: 'google', name: 'Google', note: 'Mail and calendar', ready: true }],
          sheets: [{
            connector: 'google', name: 'Google', client_saved: true, client_id: 'id', commands: [],
            features: [{ id: 'calendar', label: 'Calendar', on_by_default: true }],
          }],
        },
      };
    }, on);
    await open(page, 'home.html#home');
    await page.evaluate(() => window.openSettings('connectors'));
    await page.getByRole('button', { name: '+ Add connector' }).click();
    await page.getByRole('button', { name: 'Set up' }).click();
    const dialog = page.locator('#connectors-oauth');
    await expect(dialog).toContainText('Step 2 of 2');
    await dialog.getByLabel('Personal').check();
    const say = dialog.locator('.say');
    if (on) await expect(say).toHaveText('You’ll say it: “Hyper, what’s on my personal calendar?”');
    else await expect(say).toHaveText('');
    if (!on) await expect(dialog).not.toContainText('Hyper,');
  });
}

// Spec 267, AC-10 (R-4, R-6), as amended for #370 (AC-1, AC-3): Correct (⌘E) opens the
// dictation's details with the whole text selected in an editor, never in the list row; Esc
// cancels; ⌘↵ saves, the first save asks once, in a modal, before anything is kept; the details
// then close and the row shows the corrected text and its mark.
test('history-correct', async ({ page }) => {
  await open(page, 'home.html#history');
  const row = page.locator('.row[data-id="3"]');
  const sheet = page.locator('#details');
  // A click opens the details sheet; the arrows select without it.
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Meta+e');
  await expect(sheet).toBeVisible();
  const editor = sheet.locator('textarea');
  await expect(editor).toBeFocused();
  expect(await editor.evaluate((t) => t.selectionEnd - t.selectionStart)).toBe('Send the weekly update to the team before lunch.'.length);
  await expect(row.locator('textarea')).toHaveCount(0);
  // Esc in the editor cancels the edit and leaves the details open.
  await page.keyboard.press('Escape');
  await expect(editor).toHaveCount(0);
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('button', { name: 'Correct for ground truth' })).toBeFocused();
  // The details offer the action themselves (#370, AC-1).
  await sheet.getByRole('button', { name: 'Correct for ground truth' }).click();
  await expect(editor).toBeFocused();
  await editor.fill('Send the weekly update to the whole team before lunch.');
  await page.keyboard.press('Meta+Enter');
  // The one-time modal (R-6): Esc closes it and keeps nothing; the next save asks again.
  const modal = page.locator('#agree');
  await expect(modal).toBeVisible();
  expect(await layoutProblems(page, '.sheet.alert')).toEqual([]);
  await page.keyboard.press('Escape');
  await expect(modal).toHaveCount(0);
  await expect(editor).toBeVisible();
  await expect(editor).toHaveValue('Send the weekly update to the whole team before lunch.');
  await editor.press('Meta+Enter');
  await expect(modal).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(modal).toHaveCount(0);
  await expect(sheet).toHaveCount(0);
  await expect(row.locator('.say')).toHaveText('Saved as ground truth. Press ↵ to paste it again');
  await expect(row.locator('.truth')).toHaveText('Ground truth');
  await expect(row.locator('.text')).toHaveText('Send the weekly update to the whole team before lunch.');
  // The row's own Correct button also opens the details (#370, AC-1).
  await row.hover();
  await row.locator('button[aria-label="Correct for ground truth"]').click();
  await expect(sheet.locator('textarea')).toBeFocused();
});

// #370, AC-2: while the text is in the editor, the audio bar works by mouse and by keys that never
// type (⌥Space play/pause, ⌥⌘← ⌥⌘→ 5 s back/forward), and the edit, caret and selection stay.
test('history-correct-audio', async ({ page }) => {
  // No audio is served here: a stand-in element plays silently from wherever it is told.
  await page.addInitScript(() => {
    const P = HTMLMediaElement.prototype;
    Object.defineProperty(P, 'paused', { get() { return !this.__on; } });
    P.play = function () { this.__on = true; this.dispatchEvent(new Event('play')); return Promise.resolve(); };
    P.pause = function () { this.__on = false; this.dispatchEvent(new Event('pause')); };
  });
  await open(page, 'home.html#history');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Meta+e');
  const sheet = page.locator('#details');
  const editor = sheet.locator('textarea');
  const play = sheet.locator('.player button');
  const clock = sheet.locator('.clock');
  await expect(sheet.locator('.player')).toBeVisible();
  await expect(sheet.locator('.hint')).toContainText('⌥Space');
  await expect(sheet.locator('.hint')).toContainText('⌥⌘←');
  await editor.fill('Send the weekly update to the team before lunch, please.');
  await editor.evaluate((t) => t.setSelectionRange(9, 15));
  const kept = async () => {
    await expect(editor).toBeFocused();
    await expect(editor).toHaveValue('Send the weekly update to the team before lunch, please.');
    expect(await editor.evaluate((t) => [t.selectionStart, t.selectionEnd])).toEqual([9, 15]);
  };

  await page.keyboard.press('Alt+Space');
  await expect(play).toHaveAttribute('aria-label', 'Pause');
  await kept();
  await page.keyboard.press('Alt+Meta+ArrowRight');
  await expect(clock).toHaveText('0:05 / 0:12');
  await page.keyboard.press('Alt+Meta+ArrowRight');
  await expect(clock).toHaveText('0:10 / 0:12');
  await page.keyboard.press('Alt+Meta+ArrowLeft');
  await expect(clock).toHaveText('0:05 / 0:12');
  await kept();
  await page.keyboard.press('Alt+Space');
  await expect(play).toHaveAttribute('aria-label', 'Play');
  await kept();

  // The mouse: the play button and a click on the bar leave the editor as it was.
  await play.click();
  await expect(play).toHaveAttribute('aria-label', 'Pause');
  await kept();
  const bar = await sheet.locator('input[type="range"]').boundingBox();
  await page.mouse.click(bar.x + bar.width * 0.25, bar.y + bar.height / 2);
  await expect(clock).toHaveText(/^0:0[2-4] \/ 0:12$/);
  await kept();
  await expect(page).toHaveScreenshot('history-correct.png');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
});

// #370, AC-4: a changed correction is only ever dropped by Discard or replaced by a save. Every
// way out asks first (Keep editing is the default, Esc); unchanged, it goes at once.
async function startCorrect(page, text = 'Send the weekly update to everyone.') {
  await open(page, 'home.html#history');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Meta+e');
  const editor = page.locator('#details textarea');
  await editor.fill(text);
  return editor;
}

test('history-correct-discard', async ({ page }) => {
  const editor = await startCorrect(page);
  const row = page.locator('.row[data-id="3"]');
  const sheet = page.locator('#details');
  const ask = page.locator('#discard');
  const keep = async () => {
    await expect(ask.getByRole('button', { name: 'Keep editing' })).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(ask).toHaveCount(0);
    await expect(editor).toHaveValue('Send the weekly update to everyone.');
    await expect(editor).toBeFocused();
  };
  // Esc in the editor, and Cancel.
  await page.keyboard.press('Escape');
  await expect(ask).toBeVisible();
  expect(await layoutProblems(page, '.sheet.alert')).toEqual([]);
  await keep();
  await sheet.getByRole('button', { name: 'Cancel' }).click();
  await expect(ask).toBeVisible();
  await keep();
  // Esc away from the editor, and a click outside the sheet.
  await sheet.locator('.player button').focus();
  await page.keyboard.press('Escape');
  await expect(ask).toBeVisible();
  await keep();
  await page.mouse.click(5, 300);
  await expect(ask).toBeVisible();
  await keep();
  // Discard after Cancel ends the edit and keeps the sheet, the focus in it.
  await sheet.getByRole('button', { name: 'Cancel' }).click();
  await ask.getByRole('button', { name: 'Discard' }).click();
  await expect(editor).toHaveCount(0);
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('button', { name: 'Correct for ground truth' })).toBeFocused();
  // Discard after a click outside closes the sheet.
  await sheet.getByRole('button', { name: 'Correct for ground truth' }).click();
  await editor.fill('Send the weekly update to everyone.');
  await page.mouse.click(5, 300);
  await ask.getByRole('button', { name: 'Discard' }).click();
  await expect(sheet).toHaveCount(0);
  await expect(row.locator('.text')).toHaveText('Send the weekly update to the team before lunch.');
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('home_correct');
  // Unchanged: Esc cancels at once, and a click outside closes at once.
  await page.keyboard.press('Meta+e');
  await expect(editor).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(editor).toHaveCount(0);
  await expect(ask).toHaveCount(0);
  await sheet.getByRole('button', { name: 'Correct for ground truth' }).click();
  await page.mouse.click(5, 300);
  await expect(sheet).toHaveCount(0);
  await expect(ask).toHaveCount(0);
});

// #370, AC-4: leaving History (⌘1, or Rust setting the hash as Open Home does) keeps a changed
// correction; History opens it again on its dictation.
test('history-correct-leave', async ({ page }) => {
  let editor = await startCorrect(page);
  await editor.evaluate((t) => t.setSelectionRange(4, 4));
  await page.keyboard.press('Meta+1');
  await expect(page.locator('#details')).toHaveCount(0);
  await page.keyboard.press('Meta+2');
  editor = page.locator('#details textarea');
  await expect(editor).toHaveValue('Send the weekly update to everyone.');
  // Opened again, it keeps the caret: the text is not selected again for typing over.
  await expect(editor).toBeFocused();
  expect(await editor.evaluate((t) => t.selectionStart === t.selectionEnd)).toBe(true);
  await page.evaluate(() => (location.hash = 'home'));
  await expect(page.locator('#details')).toHaveCount(0);
  await page.evaluate(() => (location.hash = 'history'));
  await expect(editor).toHaveValue('Send the weekly update to everyone.');
  // Saving still works on the kept correction.
  await editor.press('Meta+Enter');
  await page.keyboard.press('Enter');
  await expect(page.locator('#details')).toHaveCount(0);
  expect(await page.evaluate(() => window.__mockCalls)).toContain('home_correct');
});

// #370, AC-4: closing the window with a changed correction asks first, through Tauri's
// close-requested event; Discard then closes it (destroy), Keep editing keeps it. Unchanged, or
// with no correction, the window closes as it always has (no listener).
test('history-correct-close-window', async ({ page }) => {
  const destroyed = () => page.evaluate(() => window.__mockCalls.filter((c) => c === 'plugin:window|destroy').length);
  const ask = page.locator('#discard');
  await startCorrect(page);
  await page.evaluate(() => window.__mockEmit('tauri://close-requested', null));
  await expect(ask).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(ask).toHaveCount(0);
  expect(await destroyed()).toBe(0);
  // From another section, the close brings History back to ask.
  await page.keyboard.press('Meta+1');
  await page.evaluate(() => window.__mockEmit('tauri://close-requested', null));
  await expect(ask).toBeVisible();
  expect(await page.evaluate(() => location.hash)).toBe('#history');
  await expect(page.locator('#details textarea')).toHaveValue('Send the weekly update to everyone.');
  await ask.getByRole('button', { name: 'Discard' }).click();
  expect(await destroyed()).toBe(1);
  // No changed correction: nothing listens, so the close is the app's own.
  await page.evaluate(() => window.__mockEmit('tauri://close-requested', null));
  await expect(ask).toHaveCount(0);
  expect(await destroyed()).toBe(1);
});

// #370: a kept correction whose dictation was deleted meanwhile leaves nothing open: History's
// keys work, and closing the window asks nothing.
test('history-correct-gone', async ({ page }) => {
  await startCorrect(page);
  await page.keyboard.press('Meta+1');
  await page.evaluate(() => {
    const page = window.__fixtureHomePage.filter((i) => i.id !== 3);
    window.__mockOverrides = { home_page: page, home_item: () => null };
  });
  await page.keyboard.press('Meta+2');
  await expect(page.locator('.row[data-id="4"]')).toBeVisible();
  await expect(page.locator('#details')).toHaveCount(0);
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press(' ');
  await expect(page.locator('#details')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.evaluate(() => window.__mockEmit('tauri://close-requested', null));
  // Nothing listens any more: the close is the app's own, with no question and no destroy here.
  await expect(page.locator('#discard')).toHaveCount(0);
  expect(await page.evaluate(() => window.__mockCalls.filter((c) => c === 'plugin:window|destroy').length)).toBe(0);
});

// #370: the close question is always the one on top. Settings opened over the details closes;
// the one-time agreement steps aside (nothing kept); a close that comes while the question is
// already open is honoured by Discard.
test('history-correct-close-on-top', async ({ page }) => {
  const destroyed = () => page.evaluate(() => window.__mockCalls.filter((c) => c === 'plugin:window|destroy').length);
  const ask = page.locator('#discard');
  const close = () => page.evaluate(() => window.__mockEmit('tauri://close-requested', null));
  const editor = await startCorrect(page);
  // Settings over the details.
  await page.keyboard.press('Meta+,');
  await expect(page.locator('.settings')).toBeVisible();
  await close();
  await expect(ask).toBeVisible();
  await expect(page.locator('.settings')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(ask).toHaveCount(0);
  await expect(editor).toHaveValue('Send the weekly update to everyone.');
  expect(await destroyed()).toBe(0);
  // The one-time agreement.
  await editor.press('Meta+Enter');
  await expect(page.locator('#agree')).toBeVisible();
  await close();
  await expect(ask).toBeVisible();
  await expect(page.locator('#agree')).toHaveCount(0);
  await expect(page.locator('.sheet.alert')).toHaveCount(1);
  await page.keyboard.press('Escape');
  // Nothing was kept: the agreement was never given.
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'home_correct' && c.args.agreed).length)).toBe(0);
  // A close while Cancel's question is open: Discard closes the window.
  await page.locator('#details').getByRole('button', { name: 'Cancel' }).click();
  await expect(ask).toBeVisible();
  await close();
  await ask.getByRole('button', { name: 'Discard' }).click();
  expect(await destroyed()).toBe(1);
});

// #370, AC-3: a save that fails says so plainly in the sheet (the detail goes to the log), the
// edit stays, and the message goes once the text changes. A second ⌘↵ while saving is ignored.
test('history-correct-failed', async ({ page }) => {
  await page.addInitScript(() => {
    // home_correct's plain message for a store or disk failure (its detail goes to the log).
    window.__mockOverrides = { home_correct: () => { throw 'Could not save it as ground truth. Your text is still here.'; } };
  });
  const editor = await startCorrect(page);
  const sheet = page.locator('#details');
  await editor.press('Meta+Enter');
  const error = sheet.locator('#correct-error');
  await expect(error).toHaveText('Could not save it as ground truth. Your text is still here.');
  await expect(editor).toHaveValue('Send the weekly update to everyone.');
  await editor.press('End');
  await editor.type('!');
  await expect(error).toHaveCount(0);
});

test('history-correct-once', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      home_correct: ({ text }) => new Promise((done) => setTimeout(() => done({ outcome: 'saved', text, changed: true }), 300)),
    };
  });
  const editor = await startCorrect(page);
  await editor.press('Meta+Enter');
  await editor.press('Meta+Enter');
  await expect(page.locator('#details')).toHaveCount(0);
  expect(await page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_correct').length)).toBe(1);
});

// #370, AC-5 (spec 267, R-3): a dictation without audio is not offered Correct, on the row, in
// the details or by ⌘E.
test('history-correct-no-audio', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const actions = [
      { id: 'details', label: 'Details', key: 'Space' },
      { id: 'copy', label: 'Copy', key: '⌘C' },
      { id: 'paste', label: 'Paste again', key: '↵' },
      { id: 'delete', label: 'Delete', key: '⌘⌫' },
    ];
    const quiet = { id: 8, started_ms: now - 60000, app: 'Notes', language: 'en', text: 'A dictation whose audio is gone.', state: 'done', message: null, has_audio: false, sample: false, audio_ms: 0, heard: null, actions };
    window.__mockOverrides = { home_page: [quiet], home_item: () => quiet };
  });
  await open(page, 'home.html#history');
  const row = page.locator('.row[data-id="8"]');
  await page.keyboard.press('ArrowDown');
  await expect(row.locator('button[aria-label="Correct for ground truth"]')).toHaveCount(0);
  await page.keyboard.press('Meta+e');
  await expect(page.locator('textarea')).toHaveCount(0);
  await page.keyboard.press(' ');
  const sheet = page.locator('#details');
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('button', { name: 'Correct for ground truth' })).toHaveCount(0);
  await page.keyboard.press('Meta+e');
  await expect(sheet.locator('textarea')).toHaveCount(0);
});

// History as Wispr Flow lays it out (owner, 28 November 2026): on hover a row shows Play, Copy,
// Correct and ⋯; the menu leaves out Copy, which is on the row; never a flag (kept for Send
// feedback, #295).
test('history-menu', async ({ page }) => {
  await open(page, 'home.html#history');
  const row = page.locator('.row[data-id="4"]');
  await row.hover();
  expect(await row.locator('.tools button').evaluateAll((b) => b.map((x) => x.getAttribute('aria-label')))).toEqual(['Play', 'Copy', 'Correct for ground truth', 'More actions']);
  await row.locator('button[aria-label="More actions"]').click();
  const menu = page.getByRole('menu');
  await expect(menu).toBeVisible();
  await expect(menu.getByRole('menuitem', { name: 'Copy' })).toHaveCount(0);
  await expect(page).toHaveScreenshot('history-menu.png');
});

// Spec 151, AC-15 (R-28): a voice edit's row names its instruction; its menu offers Copy original
// (Copy result is the row's own Copy), and no Correct, Fix a word or Retry. Synthetic texts only.
test('history-voice-edit', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const actions = [
      { id: 'details', label: 'Details', key: 'Space' },
      { id: 'copy', label: 'Copy result', key: '⌘C' },
      { id: 'copy-original', label: 'Copy original', key: '' },
      { id: 'paste', label: 'Paste again', key: '↵' },
      { id: 'save-audio', label: 'Save audio…', key: '⌘S' },
      { id: 'delete', label: 'Delete', key: '⌘⌫' },
    ];
    const edit = { id: 9, started_ms: now - 60000, app: 'Notes', language: 'en', text: 'A short sentence.', state: 'done', message: null, has_audio: true, sample: false, audio_ms: 2000, heard: 'hyper make this shorter', actions, instruction: 'make this shorter' };
    window.__mockOverrides = { home_page: [edit], home_item: () => edit };
  });
  await open(page, 'home.html#history');
  const row = page.locator('.row[data-id="9"]');
  await expect(row.locator('.edit')).toHaveText('Edit · make this shorter');
  await row.hover();
  expect(await row.locator('.tools button').evaluateAll((b) => b.map((x) => x.getAttribute('aria-label')))).toEqual(['Play', 'Copy', 'More actions']);
  await row.locator('button[aria-label="More actions"]').click();
  const menu = page.getByRole('menu');
  await expect(menu.getByRole('menuitem', { name: /Copy original/ })).toBeVisible();
  await expect(menu.getByRole('menuitem', { name: /Correct|Fix a word|Retry/ })).toHaveCount(0);
  await menu.getByRole('menuitem', { name: /Copy original/ }).click();
  expect(await page.evaluate(() => window.__mockCalls)).toContain('home_copy_original');
  expect(await layoutProblems(page)).toEqual([]);
});

// The whole text shows, never cut, and a long row pushes the next one down (no overlap).
test('history-full-text', async ({ page }) => {
  await open(page, 'home.html#history');
  const text = page.locator('.row[data-id="4"] .text');
  expect(await text.evaluate((t) => t.scrollHeight <= t.clientHeight + 1 && getComputedStyle(t).whiteSpace)).toBe('pre-wrap');
  const a = await page.locator('.row[data-id="4"]').boundingBox();
  const b = await page.locator('.row[data-id="3"]').boundingBox();
  expect(b.y).toBeGreaterThanOrEqual(a.y + a.height - 1);
});

// A click on a row opens its details in a sheet: the player, the text, what was heard and the
// stage bars; Esc closes it.
test('history-details', async ({ page }) => {
  await open(page, 'home.html#history');
  await page.locator('.row[data-id="4"] time').click();
  const sheet = page.locator('#details');
  await expect(sheet).toBeVisible();
  await expect(sheet.locator('.stages')).toBeVisible();
  await expect(page).toHaveScreenshot('history-details.png');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);
});

test('settings', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  await expect(page.locator('#general')).toBeVisible();
  // The sidebar's words, checked as text: a short change in light grey on dark slips under the
  // screenshot's tolerance (PR 266, where settings-dark.png passed still showing "Providers").
  await expect(page.locator('.settings nav')).toHaveText(
    /Setup check\s*Everyday\s*General\s*Shortcuts\s*AI models\s*Speech to text\s*Language model\s*Setup\s*Connectors\s*Privacy\s*Diagnostics\s*About/i,
  );
  await expect(page).toHaveScreenshot('settings.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  // Regressions (27 November 2026): the section opened scrolled down to its anchor, and the
  // microphone rows (#221) sat outside General's grouped card.
  const layout = await page.evaluate(() => {
    const box = (el) => el.getBoundingClientRect();
    const card = box(document.querySelector('#general .card-rows'));
    const mics = [...document.querySelectorAll('#mic-list .row')].map(box);
    return {
      scrollTop: document.querySelector('.settings > main').scrollTop,
      mics: mics.length,
      inside: mics.every((m) => m.left >= card.left && m.right <= card.right && m.top >= card.top && m.bottom <= card.bottom),
    };
  });
  expect(layout).toEqual({ scrollTop: 0, mics: 2, inside: true });
});

// The AI models pages (spec 257, R-16 to R-20), after docs/ux/settings-models/.
for (const name of ['speech', 'language']) {
  test(`settings-${name}`, async ({ page }) => {
    await open(page, 'home.html#home');
    await page.evaluate((place) => window.openSettings(place), name);
    await expect(page.locator(`#${name} .model`).first()).toBeVisible();
    await expect(page).toHaveScreenshot(`settings-${name}.png`);
    expect(await layoutProblems(page, '.settings')).toEqual([]);
  });
}

test('onboarding', async ({ page }) => {
  await open(page, 'onboarding.html#keys', { width: 640, height: 620 });
  await expect(page.locator('#choices button').first()).toBeVisible();
  await expect(page).toHaveScreenshot('onboarding.png');
  expect(await layoutProblems(page)).toEqual([]);
});

// The shared controls (app/web/src/lib/ui), in a gallery built only for these checks.
for (const [name, query] of [['controls', ''], ['controls-menu', '?menu'], ['controls-sheet', '?sheet']]) {
  test(name, async ({ page }) => {
    await open(page, `gallery.html${query}`, { width: 760, height: 720 });
    await expect(page.locator('main')).toBeVisible();
    await expect(page).toHaveScreenshot(`${name}.png`);
    // The sheet is modal and covers the gallery on purpose, so only the gallery is checked.
    if (!query) expect(await layoutProblems(page)).toEqual([]);
  });
}

// Spec 271, slice 5 (AC-5, AC-6, AC-9 render half, AC-10 page line): Chat in Home, second with
// the preview. Threads by day, newest first; search ignores case and accents; an answer is
// plain text, never HTML; a full thread asks for a new question; Keep chats off says so.
test('home-chat', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const threads = [
      { id: 2, started_ms: now - 60000, updated_ms: now - 60000, question: '¿Cuándo es el dentista?', turns: 1 },
      { id: 1, started_ms: now - 26 * 3600000, updated_ms: now - 26 * 3600000, question: 'What is the capital of Peru?', turns: 20 },
    ];
    const turn = (id, question, answer) => ({ id, asked_ms: now, question, answer, state: 'answered', message: null, model: 'fake', has_audio: false });
    const fold = (t) => t.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
        { id: 'history', title: 'History', page: 'home.html', shortcut: '⌘3' },
      ],
      chat_info: { keep_chats: false, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: threads,
      chat_search: ({ query }) => threads.filter((t) => fold(query).split(/\s+/).every((w) => fold(t.question + ' mañana a las 10').includes(w)) && t.id === 2),
      chat_turns: ({ thread }) => thread === 2
        ? [turn(21, '¿Cuándo es el dentista?', 'Mañana a las 10. <img src=x onerror="window.__xss=1"> https://example.com/cita')]
        : Array.from({ length: 20 }, (_, i) => turn(i + 1, `Question ${i + 1}`, `Answer ${i + 1}`)),
      chat_ask: 2,
      chat_delete: null,
    };
  });
  // Review of PR 348: opening Chat asks nothing of the network; only the local test server.
  const outside = [];
  page.on('request', (r) => {
    if (!r.url().startsWith('http://localhost:4173/')) outside.push(r.url());
  });
  await open(page, 'home.html#chat');
  await expect(page.locator('nav a[data-id="chat"]')).toContainText('Chat');
  const list = page.locator('#chat nav.threads');
  await expect(list.locator('h2').first()).toHaveText(/Today/);
  await expect(list.locator('.thread').first()).toContainText('¿Cuándo es el dentista?');
  // Plain text, never HTML: the tag shows as text and nothing runs; the link is a link.
  const answer = page.locator('#chat .answer').first();
  await expect(answer).toContainText('<img src=x onerror=');
  await expect(answer.locator('img')).toHaveCount(0);
  await expect(answer.locator('a')).toHaveText('https://example.com/cita');
  expect(await page.evaluate(() => window.__xss)).toBeUndefined();
  // Review of PR 348: a link opens through Chat's own command (web links only).
  await answer.locator('a').click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_open_link').map((c) => c.args.url))).toEqual(['https://example.com/cita']);
  await expect(page.locator('#chat-not-kept')).toContainText('Chats are not kept');
  // Search folds case and accents.
  await page.locator('#chat-search input').fill('DENTISTA manana');
  await expect(list.locator('.thread')).toHaveCount(1);
  await page.locator('#chat-search input').fill('');
  // A thread of 20 turns takes no more.
  await list.locator('.thread', { hasText: 'Peru' }).click();
  await expect(page.locator('#chat .ask .note')).toHaveText('Start a new question to keep going');
  await expect(page.locator('#chat textarea')).toHaveCount(0);
  await expect(page).toHaveScreenshot('home-chat.png');
  expect(await layoutProblems(page)).toEqual([]);
  expect(outside).toEqual([]);
  // Leaving the page lets go of the open thread (with Keep chats off it goes, R-20).
  await page.locator('nav a[data-id="history"]').click();
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_close').map((c) => c.args.thread))).toContain(1);
});

// The Commands page (#231, docs/ux/commands-page.md), with the 0.2 preview: AC-1 rows by day with
// what was said, what Hyper did and the outcome, an edit with no Undo; AC-2 the filter; AC-5
// Edited since. Undo anyway?; AC-6 Open for an outside action; AC-7 the details sheet; AC-8 the
// History-is-off line.
test('home-commands', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const row = (id, minutes, said, label, field, cls, outcome, extra = {}) => ({
      id, started_ms: now - minutes * 60000, history_id: null, said, tool: 'add_tasks', label, field,
      class: cls, outcome, link: null, can_undo: cls === 'local' && outcome === 'done', fields: null, steps: [], retry_of: null, ...extra,
    });
    const rows = [
      row(4, 5, 'remind me to call the dentist tomorrow at 10', 'Task', 'Call the dentist · Fri 10:00', 'local', 'done', {
        fields: '{"tasks":[{"title":"Call the dentist","due":"tomorrow at 10"}]}',
        steps: ['Read as a task (keywords)', 'Added "Call the dentist", due Friday 27 at 10:00'],
        history_id: 7,
        retry_of: 1,
      }),
      row(3, 30, 'open an issue for the login bug', 'GitHub issue', 'hyperme#312', 'outside', 'confirmed', { link: 'https://github.com/x/hyperme/issues/312' }),
      row(2, 60, 'make this shorter', 'Edit', 'Make this shorter', 'edit', 'done'),
      row(1, 26 * 60, 'add buy milk', 'Task', 'Buy milk', 'local', 'took_too_long'),
    ];
    let undos = 0;
    window.__mockOverrides = {
      home_info: { history: false, dictionary: true },
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'history', title: 'History', page: 'home.html', shortcut: '⌘2' },
        { id: 'commands', title: 'Commands', page: 'home.html', shortcut: '⌘3' },
      ],
      commands_page: ({ filter }) => rows.filter((r) => filter === 'done' ? ['done', 'confirmed'].includes(r.outcome)
        : filter === 'needs_look' ? ['failed', 'took_too_long', 'dropped'].includes(r.outcome) : true),
      command_undo: () => ['edited_since', 'undone', 'nothing_left'][undos++] ?? 'undone',
      command_delete: null,
      command_retry: null,
      command_trace: { bars: [{ stage: 'router', start_ms: 0, duration_ms: 1 }, { stage: 'fields', start_ms: 1, duration_ms: 420 }], speech: '', cleanup: '', outcome: 'acted' },
    };
  });
  await open(page, 'home.html#commands');
  const rows = page.locator('#commands .row');
  await expect(page.locator('#commands h2').first()).toHaveText(/Today/);
  await expect(rows).toHaveCount(4);
  await expect(rows.nth(0)).toContainText('remind me to call the dentist');
  await expect(rows.nth(0)).toContainText('Task · Call the dentist');
  await expect(rows.nth(0).locator('.tag')).toHaveText('Done');
  await expect(rows.nth(2)).toContainText('Edit · Make this shorter');
  await expect(rows.nth(2).getByRole('button', { name: 'Undo' })).toHaveCount(0);
  await expect(rows.nth(3).locator('.tag')).toHaveText('Took too long');
  await expect(page.locator('#commands-history-off')).toBeVisible();
  await expect(page).toHaveScreenshot('home-commands.png');
  expect(await layoutProblems(page)).toEqual([]);
  // AC-6: Retry on a command that did not go through (#284).
  await rows.nth(3).getByRole('button', { name: 'Retry' }).click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'command_retry').map((c) => c.args.id))).toEqual([1]);
  // A refresh for another section leaves this page as it is; one for Commands reloads it (#284).
  const loads = () => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'commands_page').length);
  const before = await loads();
  await page.evaluate(() => window.__mockEmit('home://refresh', 'history'));
  expect(await loads()).toBe(before);
  await page.evaluate(() => window.__mockEmit('home://refresh', 'commands'));
  await expect.poll(loads).toBeGreaterThan(before);
  // AC-6: an outside action opens its link.
  await rows.nth(1).getByRole('button', { name: 'Open' }).click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_open_link').map((c) => c.args.url))).toEqual(['https://github.com/x/hyperme/issues/312']);
  // AC-5: Edited since. Undo anyway?
  await rows.nth(0).getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(rows.nth(0)).toContainText('Edited since. Undo anyway?');
  await rows.nth(0).getByRole('button', { name: 'Undo anyway' }).click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'command_undo').map((c) => c.args.anyway))).toEqual([false, true]);
  // Undo anyway that finds nothing to change says so (review of PR 358).
  await rows.nth(0).getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(rows.nth(0)).toContainText('Nothing left to undo');
  // AC-2: Needs a look.
  await page.getByRole('radio', { name: 'Needs a look' }).check({ force: true });
  await expect(rows).toHaveCount(1);
  await page.getByRole('radio', { name: 'All' }).check({ force: true });
  await expect(rows).toHaveCount(4);
  // AC-7: the details sheet, steps in plain words, the raw call behind Show details, the timing.
  await rows.nth(0).click();
  const sheet = page.locator('#command-details');
  await expect(sheet).toContainText('Title: Call the dentist');
  await expect(sheet).toContainText('Added "Call the dentist", due Friday 27 at 10:00');
  await expect(sheet.locator('.raw')).toHaveCount(0);
  await sheet.getByRole('button', { name: 'Show details' }).click();
  await expect(sheet.locator('.raw')).toContainText('add_tasks');
  await expect(sheet.locator('.bar')).toHaveCount(2);
  await expect(sheet.locator('.bar').first()).toContainText('Keywords');
  await expect(sheet.locator('#command-retry-of')).toBeVisible();
  // The command's own trace, by its row (review of PR 365), not the history id's.
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'command_trace').map((c) => c.args.id))).toEqual([4]);
});

// Card keys (owner, 29 November 2026, "Keys until you type"): while the card holds its keys its
// buttons show them; once the user types, or when keys cannot be held, it says to click.
test('pill-card-keys', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 300 });
  const morning = { kind: 'morning', title: 'Good morning · Friday 27', yesterday: null, meetings: null,
    tasks: [{ title: 'Send the weekly update', tone: '', mark: '' }], footer: null, mail: null, stale: null };
  await page.evaluate((c) => window.__mockEmit('card', c), morning);
  const main = page.locator('#card button.main');
  await expect(main).toHaveText('Open Today');
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(main).toHaveText('Open Today↵');
  await expect(page.locator('#card .hint')).toHaveCount(0);
  await page.evaluate(() => window.__mockEmit('card-keys', 'click'));
  await expect(main).toHaveText('Open Today');
  await expect(page.locator('#card .hint')).toHaveText('Click to confirm');
  await page.evaluate(() => window.__mockEmit('card-keys', 'unavailable'));
  await expect(page.locator('#card .hint')).toHaveText('Keys need Accessibility · click');
  // A new card starts unknown again until Rust says.
  await page.evaluate((c) => window.__mockEmit('card', c), morning);
  await expect(page.locator('#card .hint')).toHaveCount(0);
  expect(await layoutProblems(page)).toEqual([]);
});

// Spec 271, AC-1 and AC-2 (page half): the answer card shows its question and up to four lines,
// "More in Chat ⌘O" when the answer runs longer, and the keys as buttons; Copy and Paste wait
// for the whole answer; a failure offers Retry and Paste as text.
test('pill-answer-card', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 206 });
  const twelve = Array.from({ length: 12 }, (_, i) => `Line ${i + 1} of the answer`).join('\n');
  const card = (over) => ({ kind: 'answer', thread: 7, title: 'What do I need for the trip?', text: twelve, more: true, done: true, failed: null, ...over });
  await page.evaluate((c) => window.__mockEmit('card', c), card({}));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  const answer = page.locator('#card .answer');
  await expect(page.locator('#card h1')).toHaveText('What do I need for the trip?');
  const lines = await answer.evaluate((el) => Math.round(el.clientHeight / parseFloat(getComputedStyle(el).lineHeight)));
  expect(lines).toBe(4);
  await expect(page.locator('#card .more')).toHaveText('More in Chat ⌘O');
  await expect(page).toHaveScreenshot('pill-answer-card.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.locator('#card button', { hasText: 'Copy' }).click();
  await page.locator('#card button', { hasText: 'Paste' }).click();
  await page.locator('#card .more').click();
  const calls = await page.evaluate(() => window.__mockCalls);
  for (const cmd of ['answer_copy', 'answer_paste', 'answer_open']) expect(calls).toContain(cmd);

  // Review of PR 338: a paste refused because another app is in front says so on the card.
  await page.evaluate((c) => window.__mockEmit('card', c), card({ note: 'Copied, not pasted: another app is in front' }));
  await expect(page.locator('#card .more-row .note')).toHaveText('Copied, not pasted: another app is in front');

  await page.evaluate((c) => window.__mockEmit('card', c), card({ text: 'Thinking…', more: false, done: false }));
  await expect(page.locator('#card .more')).toHaveCount(0);
  await expect(page.locator('#card button', { hasText: 'Copy' })).toBeDisabled();

  await page.evaluate((c) => window.__mockEmit('card', c), card({ text: '', more: false, done: false, failed: 'Took too long' }));
  await expect(page.locator('#card .answer')).toHaveText('Took too long');
  await page.locator('#card button', { hasText: 'Retry' }).click();
  await expect(page.locator('#card button', { hasText: 'Paste as text' })).toBeVisible();
  expect(await page.evaluate(() => window.__mockCalls)).toContain('answer_retry');
});

test('pill', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 300 });
  await page.evaluate(() => window.__mockEmit('card', {
    title: 'Good morning', yesterday: 'Yesterday: 4 done, 1 rolled over', meetings: '3 meetings · first at 09:30',
    tasks: [
      { title: 'Review the tokens pull request', tone: 'due', mark: 'due today' },
      { title: 'Send the weekly update', tone: 'unblocked', mark: 'unblocked' },
      { title: 'Book the offsite room', tone: null, mark: null },
    ],
    footer: null, mail: null, stale: null,
  }));
  await expect(page).toHaveScreenshot('pill-card.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.setViewportSize({ width: 200, height: 32 });
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'done', label: 'Pasted · 42 words' }));
  await expect(page).toHaveScreenshot('pill.png');
});

// Spec 151, R-18, R-19, R-19a (review of PR 324): an edit that could not be pasted shows whole in
// the card, on several lines, with Copy and Close; Copy calls the card's action.
test('pill-edited-card', async ({ page }) => {
  // 2 × 20 pt padding, the title, six lines and the keys (pill.rs `Card::size`).
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 6 * 20 + 42 });
  const text = 'First line of the edited text.\nSecond line, which is long enough to wrap onto another line in the card.\nThird.';
  await page.evaluate((detail) => window.__mockEmit('card', { kind: 'alert', title: 'Edited text', detail, action: 'Copy', link: null, copy: detail }), text);
  const body = page.locator('#card .text');
  await expect(body).toBeVisible();
  await expect(body).toHaveText(text);
  expect(await body.evaluate((b) => b.clientHeight > 40)).toBe(true);
  await expect(page.locator('#card .keys button').nth(1)).toHaveText('Close');
  await page.locator('#card .keys button.main').click();
  expect(await page.evaluate(() => window.__mockCalls)).toContain('card_action');
  expect(await layoutProblems(page)).toEqual([]);
});

// Spec 151, R-19a (amended with card keys): while the edited-text card holds its keys, Copy shows
// ↵ and Close shows esc; once the user types, they are clicks again.
test('pill-edited-card-keys', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 20 + 42 });
  await page.evaluate(() => window.__mockEmit('card', { kind: 'alert', title: 'Edited text', detail: 'Shorter text.', action: 'Copy', link: null, copy: 'Shorter text.' }));
  const buttons = page.locator('#card .keys button');
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(buttons.nth(0)).toHaveText('Copy↵');
  await expect(buttons.nth(1)).toHaveText('Closeesc');
  expect(await layoutProblems(page)).toEqual([]);
  await page.evaluate(() => window.__mockEmit('card-keys', 'click'));
  await expect(buttons.nth(0)).toHaveText('Copy');
  await expect(page.locator('#card .hint')).toHaveText('Click to confirm');
});

// #327: keys a newer HyperMe wrote show in the Setup check, one line each, as kept and ignored;
// with none, the row is absent.
test('setup-config-warnings', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockSettingsPatch = { config_warnings: ['config.toml, line 120: meetings is not a setting this version knows; it is kept in the file and ignored'] };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('setup'));
  const row = page.locator('#setup .row[data-words^="config settings file"]');
  await expect(row).toContainText("Settings this version doesn't know");
  await expect(row).toContainText('line 120: meetings');
  await expect(row).toContainText('Kept, ignored');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

test('setup-no-config-warnings', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('setup'));
  await expect(page.locator('#setup .row[data-words^="config settings file"]')).toHaveCount(0);
});

// #327 (review of PR 333): Home says when config.toml holds settings this version ignores, and
// Show opens the Setup check that lists them; with none, nothing shows.
test('home-config-note', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = { home_info: { history: true, dictionary: true, unknown_settings: 2 } };
  });
  await open(page, 'home.html#home');
  const note = page.locator('#config-note');
  await expect(note).toContainText("config.toml has 2 settings this version doesn't know");
  expect(await layoutProblems(page)).toEqual([]);
  await note.getByRole('button', { name: 'Show' }).click();
  await expect(page.locator('#setup')).toBeVisible();
});

test('home-no-config-note', async ({ page }) => {
  await open(page, 'home.html#home');
  await expect(page.locator('#config-note')).toHaveCount(0);
});

// Spec 235: the Insights page, as the owner's copy shows it with the 0.2 preview on: Insights
// listed after the Dictionary with its key by position.
const withInsights = [
  { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
  { id: 'history', title: 'History', page: 'home.html', shortcut: '⌘2' },
  { id: 'dictionary', title: 'Dictionary', page: 'home-dictionary.html', shortcut: '⌘3' },
  { id: 'insights', title: 'Insights', page: 'home.html', shortcut: '⌘4' },
];

test('insights', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = { home_sections: sections };
  }, withInsights);
  await open(page, 'home.html#insights', { width: 1100, height: 900 });
  await expect(page.locator('#insights-title')).toBeVisible();
  await expect(page.locator('nav a[data-id="insights"]')).toHaveClass(/on/);
  await expect(page).toHaveScreenshot('insights.png');
  expect(await layoutProblems(page)).toEqual([]);
  // R-14, R-15: the line under the tiles; the page asked for nothing but insights.
  await expect(page.locator('.note')).toHaveText('Counted on this Mac. Nothing is sent.');
  const calls = await page.evaluate(() => window.__mockCalls);
  expect(calls.filter((c) => c.startsWith('insights'))).toEqual(['insights']);
});

// AC-6a (R-8): six segments with the Commands page's words; the commands open Commands with no
// filter, the questions open Chat; AC-8: every grid cell carries a label.
test('insights-blocks', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = { home_sections: sections };
  }, withInsights);
  await open(page, 'home.html#insights', { width: 1100, height: 900 });
  await expect(page.locator('.bar .seg')).toHaveCount(6);
  await expect(page.locator('.legend li')).toHaveText(['Done 131', 'Confirmed 44', 'Dropped 17', 'Undone 9', 'Failed 8', 'Took too long 3']);
  const cells = page.locator('.grid .cell');
  await expect(cells).toHaveCount(182);
  const unlabelled = await cells.evaluateAll((all) => all.filter((c) => !c.getAttribute('aria-label')).length);
  expect(unlabelled).toBe(0);
  await expect(cells.last()).toHaveAttribute('aria-label', /^Sun, 29 Nov 2026, 0 words$/);
  // The keyboard reads a day out.
  await page.locator('.grid').focus();
  await page.keyboard.press('ArrowLeft');
  await expect(page.locator('.detail')).toContainText('Sun, 22 Nov 2026');
  // Arrows move 26 weeks; the later arrow is off on the latest page.
  await expect(page.getByRole('button', { name: '26 weeks later' })).toBeDisabled();
  await page.getByRole('button', { name: '26 weeks earlier' }).click();
  await expect(cells.last()).toHaveAttribute('aria-label', /^Sun, 31 May 2026/);
  await page.locator('#open-commands').click();
  await expect(page).toHaveURL(/#commands$/);
  await page.goto('home.html#insights');
  await page.locator('#open-chat').click();
  await expect(page).toHaveURL(/#chat$/);
});

// Review of PR 340: a refresh of page 0 that answers after ‹ moved to page 1 does not bring
// page 0 back.
test('insights-stale-answer', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__insightsCalls = 0;
    window.__mockOverrides = { home_sections: sections };
  }, withInsights);
  await open(page, 'home.html#insights', { width: 1100, height: 900 });
  await page.evaluate(() => {
    const base = (args) => window.__fixtureInsights(args);
    window.__mockOverrides.insights = (args) =>
      args.page === 0 ? new Promise((done) => setTimeout(() => done(base(args)), 1500)) : base(args);
  });
  const cells = page.locator('.grid .cell');
  await page.evaluate(() => window.__mockEmit('home://changed', null));
  await page.waitForTimeout(1100);
  await page.getByRole('button', { name: '26 weeks earlier' }).click();
  await expect(cells.last()).toHaveAttribute('aria-label', /^Sun, 31 May 2026/);
  await page.waitForTimeout(1600);
  await expect(cells.last()).toHaveAttribute('aria-label', /^Sun, 31 May 2026/);
});

// AC-7 (R-11, R-12): under 200 words no speed; every block with nothing yet says so in a line.
test('insights-empty', async ({ page }) => {
  await page.addInitScript((sections) => {
    const day = (i) => new Date(Date.UTC(2026, 10, 29) - i * 86400000).toISOString().slice(0, 10);
    window.__mockOverrides = {
      home_sections: sections,
      insights: () => ({
        words_week: 0, words_all: 0, seconds_saved_week: 0, seconds_saved_all: 0, speaking_speed: null,
        streak_current: 0, streak_longest: 0, earlier: false,
        grid: Array.from({ length: 182 }, (_, i) => ({ day: day(181 - i), words: 0, commands: 0, top_app: null })),
        outcomes: ['Done', 'Confirmed', 'Dropped', 'Undone', 'Failed', 'Took too long'].map((label) => ({ label, week: 0, all: 0 })),
        questions_week: 0, questions_all: 0, tasks_week: 0, tasks_all: 0, replacements_week: 0, cleanup_words_week: 0, top_apps: [],
      }),
    };
  }, withInsights);
  await open(page, 'home.html#insights', { width: 1100, height: 900 });
  await expect(page.locator('#tile-speed')).toContainText('Shows after 200 words');
  await expect(page.locator('#commands-block')).toContainText('Your first command shows here');
  await expect(page.locator('#commands-block')).toContainText('Your first question shows here');
  await expect(page.locator('#tasks-block')).toContainText('Your first done task shows here');
  await expect(page.locator('#apps-block')).toContainText('The apps you dictate into show here');
  await expect(page.locator('.bar')).toHaveCount(0);
  await expect(page.getByRole('button', { name: '26 weeks earlier' })).toBeDisabled();
  expect(await layoutProblems(page)).toEqual([]);
});

// AC-7 (R-12): with the 0.2 preview off, Insights is not listed and its address opens Home.
test('insights-preview-off', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = { preview_v0_2: false };
  });
  await open(page, 'home.html#insights');
  await expect(page.locator('nav a[data-id="insights"]')).toHaveCount(0);
  await expect(page.locator('#insights')).toHaveCount(0);
  await expect(page.locator('#greeting')).toBeVisible();
});

// R-3: Reset stats asks once, then empties the counts.
test('insights-reset', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = { home_sections: sections };
  }, withInsights);
  await open(page, 'home.html#insights', { width: 1100, height: 900 });
  await page.locator('#reset-stats').click();
  await expect(page.locator('.reset')).toContainText('History and chats stay.');
  await page.getByRole('button', { name: 'Reset stats' }).click();
  expect(await page.evaluate(() => window.__mockCalls)).toContain('insights_reset');
});
