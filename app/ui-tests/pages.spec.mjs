// One screenshot per page per theme, compared with the approved image, and a layout check: no
// text runs past its box unless it is cut with an ellipsis, and no two pieces of text overlap.
// Run: npm test. Update the approved images after a change you mean: npm run update.
import { readFileSync } from 'node:fs';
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

// Text and controls in the open sheet on top that sit closer to its edges than the sheet's own
// inset (--space-5, Sheet's `medium` and `alert`), or outside it, and content whose nearest text
// is not at that inset (padding twice). The command details sheet once drew everything flush
// against its edges because nothing gave it that inset (5 December 2026). Words are measured,
// not whole text runs: a space that ends a wrapped `pre-wrap` line hangs past the line's end on
// some fonts (Linux), and is not ink.
async function edgeProblems(page) {
  return page.locator('[role="dialog"][aria-modal="true"]').last().evaluate((sheet) => {
    const inset = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--space-5'));
    const box = sheet.getBoundingClientRect();
    const below = sheet.scrollHeight - sheet.clientHeight - sheet.scrollTop;
    const problems = [];
    const nearest = { left: Infinity, top: Infinity };
    const range = document.createRange();
    const words = (n) => [...n.textContent.matchAll(/\S+/g)].flatMap((m) => {
      range.setStart(n, m.index);
      range.setEnd(n, m.index + m[0].length);
      return [...range.getClientRects()];
    });
    for (const el of sheet.querySelectorAll('*')) {
      const control = el.matches('button, input, textarea, select, pre');
      const text = [...el.childNodes].filter((n) => n.nodeType === 3 && n.textContent.trim());
      const rects = control ? [el.getBoundingClientRect()] : text.flatMap(words);
      for (const r of rects) {
        if (r.width === 0 || r.height === 0) continue;
        const gap = Math.min(r.left - box.left, box.right - r.right, r.top - box.top + sheet.scrollTop, box.bottom - r.bottom + below);
        nearest.left = Math.min(nearest.left, r.left - box.left);
        nearest.top = Math.min(nearest.top, r.top - box.top + sheet.scrollTop);
        if (gap < inset - 0.5) problems.push(`${Math.round(gap)}px from the sheet's edge: "${(el.textContent || el.tagName).trim().slice(0, 30)}"`);
      }
    }
    // The nearest ink sits at the inset, give or take a line's leading: not twice as far in.
    if (Math.abs(nearest.left - inset) > 1 || Math.abs(nearest.top - inset) > 4) {
      problems.push(`content starts ${Math.round(nearest.left)}px, ${Math.round(nearest.top)}px in, not ${inset}px`);
    }
    return problems;
  });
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

// AC-5: Home shows Today and both hints, as the approved home.png shows.
test('home-today-and-hints', async ({ page }) => {
  await open(page, 'home.html#home');
  await expect(page.locator('#today-root')).toBeVisible();
  await expect(page.locator('nav .hint')).toContainText('Say "Hyper, …" for a command.');
  await expect(page.locator('#page-home header')).toContainText('Say "Hyper, add a task…"');
});

// #1029 AC-1, AC-4, AC-6, AC-7, AC-8 (as the owner picked on #1048): Today's rows in Home at the
// default size (900 × 600). A mail task reads "Sender · Subject" with no "Reply:", every row says
// its source, and at rest every row is one line of the same height with no button but its check.
// On hover, or keyboard focus inside the row, Reply, Draft and "⋯" show on a line under the text:
// the text never moves and nothing covers it. "⋯" holds Remind me later and Drop; there is no Rename
// button, and Enter on the focused title renames.
// A row's actions line is open (it folds to no height at rest, its buttons still reachable).
const opened = (row) => row.locator('.actions').evaluate((a) => a.clientHeight > 0);
// Hover a row and wait until it is open. The pointer leaves the rows first and every row folds:
// a row the pointer leaves folds and lifts the rows below it (#1048, the owner's accepted trade),
// so a pointer sent straight from an open row above lands on the row under the target. Under heavy
// local load WebKit left a hovered row closed for 5 s (3 runs in 3150; 0 in 4200 since, cause not
// found), so the pointer leaves and comes back, as a person's would. This cannot hide a hover bug:
// the page's hover is CSS alone, a broken rule fails every try, and home-today-rows, sheet and
// home-today-reply each hover once with no retry.
const hoverOpen = async (page, row) => {
  await expect(async () => {
    await page.mouse.move(1, 1);
    await expect.poll(() => page.evaluate(() => [...document.querySelectorAll('[data-piece="task-row"] .actions')].every((a) => a.clientHeight === 0)), { timeout: 2000 }).toBe(true);
    await row.hover();
    await expect.poll(() => opened(row), { timeout: 2000 }).toBe(true);
  }).toPass({ timeout: 15000 });
};

// Linux's WebKit gives a clicked button the focus, and a key pressed then makes it visible, which holds
// its row open, as for anyone on the keyboard. The Mac's does not. Before going to a row again, let it go.
const letFocusGo = (page) => page.evaluate(() => document.activeElement?.blur());

test('home-today-rows', async ({ page }) => {
  await open(page, 'home.html#home');
  const rows = page.locator('#today-root .tasks [data-piece="task-row"]');
  await expect(rows).toHaveCount(4);
  const mail = rows.last();
  await expect(mail.locator('.sender')).toHaveText('Alexandra Moreno-Villanueva');
  await expect(mail.locator('.title')).toHaveText('Slides for the quarterly planning review');
  await expect(page.locator('#today-root')).not.toContainText('Reply:');
  await expect(rows.locator('.source')).toHaveText(['GitHub', 'Linear', 'You', 'Mail']);
  await expect(page.locator('#today-root').getByRole('button', { name: 'Rename', exact: true })).toHaveCount(0);
  expect(await layoutProblems(page)).toEqual([]);

  // At rest: one height for every row, and no Reply, Draft or ⋯.
  await page.mouse.move(0, 0);
  const heights = await rows.evaluateAll((all) => all.map((r) => r.getBoundingClientRect().height));
  expect(new Set(heights).size).toBe(1);
  const reply = mail.getByRole('button', { name: 'Reply', exact: true });
  const draft = mail.getByRole('button', { name: 'Draft', exact: true });
  const more = mail.getByRole('button', { name: /^More actions/ });
  expect(await opened(mail)).toBe(false);
  // Folded, yet in VoiceOver's tree and the tab order: focusing Reply itself opens the row.
  await expect(reply).toHaveCount(1);
  await reply.focus();
  await expect.poll(() => opened(mail)).toBe(true);
  await expect(reply).toBeFocused();
  await page.evaluate(() => document.activeElement.blur());
  expect(await opened(mail)).toBe(false);

  // Hover: the actions under the text, the text where it was, nothing overlapping.
  const text = await mail.locator('.text').boundingBox();
  await mail.hover();
  await expect(reply).toBeVisible();
  await expect(draft).toBeVisible();
  await expect(more).toBeVisible();
  expect(await mail.locator('.text').boundingBox()).toEqual(text);
  expect((await reply.boundingBox()).y).toBeGreaterThanOrEqual(text.y + text.height - 1);
  expect(Math.abs((await reply.boundingBox()).x - text.x)).toBeLessThan(8);
  expect(await layoutProblems(page)).toEqual([]);

  // Keyboard focus on the title shows them too, and they stay while focus moves onto them.
  await page.mouse.move(0, 0);
  expect(await opened(mail)).toBe(false);
  await mail.locator('.title').focus();
  await expect.poll(() => opened(mail)).toBe(true);
  await reply.focus();
  await expect(reply).toBeFocused();
  await expect(draft).toBeVisible();
  await page.evaluate(() => document.activeElement.blur());
  expect(await opened(mail)).toBe(false);

  // AC-7: the "⋯" menu holds Remind me later (specs/1291-alerts AC-12, R-26: in Tomorrow's place)
  // and Drop, and they act on the row.
  await mail.hover();
  await more.click();
  await expect(page.getByRole('menuitem')).toHaveText(['Remind me later', 'Drop']);
  await page.getByRole('menuitem', { name: 'Drop' }).click();
  await expect.poll(async () => (await invokes(page, 'tasks_act')).at(-1)).toEqual({ id: 4, action: 'drop', value: null });

  // AC-8: the title renames from the keyboard.
  await rows.nth(2).locator('.title').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('textbox', { name: 'Rename Book the team offsite room' })).toBeFocused();
  await page.keyboard.press('Escape');
});

// #1093: a row's "⋯" menu stays inside the window when the row sits at its bottom edge; it opened
// past the edge, where no click reaches Drop. With no room under its button, it opens above it, so
// the button and the task stay in sight (design pass on #1096, default and veto).
test('home-today-menu-in-window', async ({ page }) => {
  await open(page, 'home.html#home', { width: 900, height: 2000 });
  const last = () => page.locator('#today-root .tasks [data-piece="task-row"]').last();
  // A window that ends just under the last row of Today, once the row has opened.
  await hoverOpen(page, last());
  const bottom = Math.ceil((await last().boundingBox()).y + (await last().boundingBox()).height);
  await open(page, 'home.html#home', { width: 900, height: bottom + 8 });
  await hoverOpen(page, last());
  const more = last().getByRole('button', { name: /^More actions/ });
  const button = await more.boundingBox();
  await more.click();
  const menu = page.getByRole('menu');
  const box = await menu.boundingBox();
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.y + box.height).toBeLessThanOrEqual(button.y);
  expect(box.y + box.height).toBeLessThanOrEqual(page.viewportSize().height);
  expect(box.x + box.width).toBeLessThanOrEqual(page.viewportSize().width);
  await page.getByRole('menuitem', { name: 'Drop' }).click({ timeout: 5000 });
  await expect.poll(async () => (await invokes(page, 'tasks_act')).at(-1)?.action).toBe('drop');
});

// #1099: a row's "⋯" menu opens inside the content area, under its button, never over the
// sidebar. It was placed 200 px left of the button's right edge, which in a narrow column at
// 900×355 fell across the sidebar's edge (about x 207).
test('home-today-menu-beside-its-button', async ({ page }) => {
  await open(page, 'home.html#home', { width: 900, height: 355 });
  const last = page.locator('#today-root .tasks [data-piece="task-row"]').last();
  await last.scrollIntoViewIfNeeded();
  await hoverOpen(page, last);
  const more = last.getByRole('button', { name: /^More actions/ });
  const button = await more.boundingBox();
  await more.click();
  const box = await page.getByRole('menu').boundingBox();
  const sidebar = await page.locator('nav[aria-label="Sections"]').boundingBox();
  expect(box.x).toBeGreaterThanOrEqual(sidebar.x + sidebar.width);
  // Under or over its button, overlapping it sideways.
  expect(box.x).toBeLessThanOrEqual(button.x + button.width);
  expect(box.x + box.width).toBeGreaterThanOrEqual(button.x);
  expect(box.x + box.width).toBeLessThanOrEqual(page.viewportSize().width);
  // It leaves its button in sight, under or over it.
  expect(box.y >= button.y + button.height || box.y + box.height <= button.y).toBe(true);
  await page.keyboard.press('Escape');
});

// #1029 AC-2, AC-6, AC-7: rows keep one height at rest on a wide and on the smallest window, a
// hovered row moves none of its text, and nothing overlaps; the sender has more room in Home than
// in the quick panel.
test('home-today-rows-wide-and-small', async ({ page }) => {
  for (const size of [{ width: 1400, height: 700 }, { width: 720, height: 480 }]) {
    await open(page, 'home.html#home', size);
    const rows = page.locator('#today-root .tasks [data-piece="task-row"]');
    await page.mouse.move(0, 0);
    expect(new Set(await rows.evaluateAll((all) => all.map((r) => r.getBoundingClientRect().height))).size, JSON.stringify(size)).toBe(1);
    // Every title keeps a few readable letters: the design pass on #1033 saw a title 0 px wide at
    // 720 (layoutProblems skips empty boxes).
    expect(await rows.evaluateAll((all) => all.filter((r) => r.querySelector('.title').clientWidth < 32).map((r) => r.textContent.trim())), JSON.stringify(size)).toEqual([]);
    const mail = rows.last();
    // The text's place within its row, read in one go: the row itself may move between the two
    // readings (the page scrolled or settled, #1113), which is not what this checks.
    const inRow = () => mail.evaluate((row) => {
      const r = row.getBoundingClientRect();
      const t = row.querySelector('.text').getBoundingClientRect();
      return { x: t.x - r.x, y: t.y - r.y, width: t.width, height: t.height };
    });
    const text = await inRow();
    await mail.hover();
    await expect(mail.getByRole('button', { name: 'Reply', exact: true })).toBeVisible();
    expect(await inRow(), JSON.stringify(size)).toEqual(text);
    // The opened actions stay inside their row (they spilled past it at 720, design pass on #1033).
    const box = await mail.boundingBox();
    for (const act of await mail.locator('.act').all()) {
      const a = await act.boundingBox();
      expect(a.x + a.width, JSON.stringify(size)).toBeLessThanOrEqual(box.x + box.width);
    }
    expect(await layoutProblems(page)).toEqual([]);
  }

  await open(page, 'home.html#home');
  const inHome = await page.locator('#today-root [data-piece="task-row"][data-source="mail"] .sender').evaluate((el) => el.clientWidth);
  await openSheet(page);
  const inSheet = await page.locator('#sheet [data-piece="task-row"][data-source="mail"] .sender').evaluate((el) => el.clientWidth);
  expect(inSheet).toBeLessThan(inHome);
});

// Specs/1291-alerts AC-12, AC-13 (R-20, R-21, R-23, R-26): "Remind me later" in a row's ⋯ shows the
// five choices with their times and Pick a day and time; a digit, the arrows or a click picks one.
// 6 opens a field for words and a day: a time refused says why and keeps what was typed. ⌘Z takes
// back the last one, but not while a field has the keyboard.
test('home-today-remind-me-later', async ({ page }) => {
  await page.addInitScript(() => {
    const past = 'That time has already passed';
    window.__mockOverrides = { tasks_act: ({ value }) => (value === 'today at 1' ? Promise.reject(past) : null) };
  });
  await open(page, 'home.html#home', { width: 900, height: 700 });
  const row = page.locator('#today-root .tasks [data-piece="task-row"]').nth(2);
  const acts = () => invokes(page, 'tasks_act');
  const choices = async () => {
    await letFocusGo(page);
    await hoverOpen(page, row);
    await row.getByRole('button', { name: /^More actions/ }).click();
    await page.getByRole('menuitem', { name: 'Remind me later' }).click();
    await expect(page.getByRole('menuitem')).toHaveCount(6);
  };
  await choices();
  await expect(page.getByRole('menuitem')).toHaveText([
    '1In 30 minutes10:00', '2In 1 hour10:30', '3In 3 hours12:30', '4TomorrowSat 28, 09:00', '5MondayMon 30, 09:00', '6Pick a day and time',
  ]);
  await expect(page.getByRole('menu')).toBeInViewport({ ratio: 1 });
  await page.keyboard.press('4');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect.poll(acts).toEqual([{ id: 3, action: 'remind', value: '4' }]);
  await choices();
  await page.getByRole('menuitem', { name: 'In 1 hour' }).click();
  await expect.poll(async () => (await acts()).at(-1)).toEqual({ id: 3, action: 'remind', value: '2' });

  // The field: refused with its words, then taken.
  await choices();
  await page.keyboard.press('6');
  const words = row.getByRole('textbox', { name: 'When to remind you of Book the team offsite room' });
  await expect(words).toBeFocused();
  await words.fill('today at 1');
  await page.keyboard.press('Enter');
  await expect(row.getByRole('alert')).toHaveText('That time has already passed');
  await expect(words).toHaveValue('today at 1');
  expect(await layoutProblems(page)).toEqual([]);
  // ⌘Z here is the field's own.
  const before = (await acts()).length;
  await page.keyboard.press('Meta+z');
  expect((await acts()).length).toBe(before);
  await words.fill('jueves a las 5');
  await page.keyboard.press('Enter');
  await expect(words).toHaveCount(0);
  expect((await acts()).at(-1)).toEqual({ id: 3, action: 'remind_words', value: 'jueves a las 5' });
  // A day of the calendar, and Esc closes the field with nothing done.
  await choices();
  await page.keyboard.press('6');
  await row.getByLabel('Day to remind you of Book the team offsite room').fill('2026-12-03');
  await expect.poll(async () => (await acts()).at(-1)).toEqual({ id: 3, action: 'remind_day', value: '2026-12-03' });
  await choices();
  await page.keyboard.press('6');
  await page.keyboard.press('Escape');
  await expect(words).toHaveCount(0);

  // Four were put off; ⌘Z takes them back one by one, then does nothing.
  for (let i = 0; i < 5; i++) await page.keyboard.press('Meta+z');
  await expect.poll(async () => (await acts()).filter((a) => a.action === 'put_back')).toEqual(Array(4).fill({ id: 3, action: 'put_back', value: null }));
});

// Specs/1291-alerts AC-12 (R-23): a ⌘Z the store refused is not lost: the next one tries the same
// to-do again. One that can never work, since the to-do changed, goes on to the one before it.
test('today tries a failed undo again', async ({ page }) => {
  await page.addInitScript(() => {
    const answers = ['The list is busy', null, 'Changed since, so it stays as it is now', null];
    window.__mockOverrides = {
      tasks_act: ({ action }) => {
        const why = action === 'put_back' ? answers.shift() : null;
        return why ? Promise.reject(why) : null;
      },
    };
  });
  await open(page, 'home.html#home', { width: 900, height: 700 });
  const acts = () => invokes(page, 'tasks_act');
  const row = (n) => page.locator('#today-root .tasks [data-piece="task-row"]').nth(n);
  const ids = [];
  for (const n of [0, 1, 2]) {
    await letFocusGo(page);
    await hoverOpen(page, row(n));
    await row(n).getByRole('button', { name: /^More actions/ }).click();
    await page.getByRole('menuitem', { name: 'Remind me later' }).click();
    await page.keyboard.press('2');
    await expect.poll(async () => (await acts()).length).toBe(n + 1);
    ids.push((await acts()).at(-1).id);
  }
  for (let i = 1; i <= 5; i++) {
    await page.keyboard.press('Meta+z');
    await expect.poll(async () => (await acts()).length).toBe(3 + Math.min(i, 4));
  }
  expect((await acts()).slice(3).map((a) => a.id)).toEqual([ids[2], ids[2], ids[1], ids[0]]);
});

// Specs/1291-alerts AC-16 (R-33, R-9): a to-do that comes back joins the open list where it is: the
// new task being typed and another row's open field stay, and the page does not say again that it
// was looked at, which would let go of the alert that has just risen.
test('today takes a to-do that comes back in place', async ({ page }) => {
  await page.addInitScript(() => {
    window.__back = false;
    window.__mockOverrides = {
      home_today: () => {
        const day = window.__fixtureHomeToday;
        const line = { ...day.lines[0], id: 21, title: 'Call the bank', marks: [], source: { key: 'you', label: 'You' } };
        return window.__back ? { ...day, lines: [{ ...line, returned: true }, ...day.lines] } : { ...day, later: [{ ...line, back: '15:30' }] };
      },
    };
  });
  await open(page, 'home.html#home', { width: 900, height: 1000 });
  const looks = () => page.evaluate(() => window.__mockEmitted.filter((e) => e.event === 'home://block-viewed' && e.payload === 'today').length);
  await expect.poll(looks).toBe(1);
  const row = page.locator('#today-root .tasks [data-piece="task-row"]').nth(2);
  await hoverOpen(page, row);
  await row.getByRole('button', { name: /^More actions/ }).click();
  await page.getByRole('menuitem', { name: 'Remind me later' }).click();
  await page.keyboard.press('6');
  const words = page.getByRole('textbox', { name: /^When to remind you of/ });
  await words.fill('thurs');
  const adder = page.getByRole('textbox', { name: 'New task for today' });
  await adder.fill('Order the pa');
  await page.evaluate(() => { window.__back = true; window.__mockEmit('home://refresh', 'today'); });
  await expect(page.locator('#today-root .tasks .title').first()).toHaveText('Call the bank');
  await expect(page.locator('#later')).toHaveCount(0);
  await expect(words).toHaveValue('thurs');
  await expect(adder).toHaveValue('Order the pa');
  await expect(adder).toBeFocused();
  expect(await looks()).toBe(1);
});

// Specs/1291-alerts AC-6 (R-9): a sync redraws an open Home, and that is not a look at Today, which would
// let go of an alert that is up. Going to the page is one, also after a redraw.
test('today redrawn by the app is not a look', async ({ page }) => {
  await open(page, 'home.html#home');
  const looks = () => page.evaluate(() => window.__mockEmitted.filter((e) => e.event === 'home://block-viewed').map((e) => e.payload));
  await expect.poll(looks).toEqual(['today']);
  await page.evaluate(() => window.__mockEmit('home://refresh', 'home'));
  await expect.poll(looks).toEqual(['today', 'today-redrawn']);
  await page.evaluate(() => { location.hash = 'history'; });
  await expect(page.locator('#page-home')).toHaveCount(0);
  await page.evaluate(() => { location.hash = 'home'; });
  await expect.poll(looks).toEqual(['today', 'today-redrawn', 'today']);
});

// Specs/391-dot-quick-sheet R-13, spec 1293 AC-28: Home asked for where it is already open on its own page is
// a look, or the mark on Hyper and the dot would stay on beside the page being read: the sidebar's Home, ⌘1,
// and the app's own call (the menu, a Dock click). Elsewhere, or under Settings, the call is not one.
test('home asked for again is a look', async ({ page }) => {
  await open(page, 'home.html#home');
  const looks = () => page.evaluate(() => window.__mockEmitted.filter((e) => e.event === 'home://block-viewed').map((e) => e.payload));
  const again = async () => (await looks()).filter((look) => look === 'today-again').length;
  const asked = () => page.evaluate(() => window.homeAsked());
  await expect.poll(looks).toEqual(['today']);
  // Behind another app, redrawn by itself: not a look.
  await page.evaluate(() => { window.dispatchEvent(new Event('blur')); window.__mockEmit('home://refresh', 'home'); });
  await expect.poll(looks).toEqual(['today', 'today-redrawn']);
  await page.locator('#sections a[data-id="home"]').click();
  await expect.poll(again).toBe(1);
  await page.keyboard.press('Meta+1');
  await expect.poll(again).toBe(2);
  await asked();
  await expect.poll(again).toBe(3);
  await page.evaluate(() => window.openSettings('general'));
  await asked();
  await page.evaluate(() => window.closeSettings());
  await page.locator('#sections a[data-id="history"]').click();
  await expect(page.locator('#page-home')).toHaveCount(0);
  await asked();
  expect(await again()).toBe(3);
  // From another page, going to Home is one look: its opening.
  const before = (await looks()).length;
  await page.locator('#sections a[data-id="home"]').click();
  await expect(page.locator('#page-home')).toBeVisible();
  await expect.poll(async () => (await looks()).slice(before)).toEqual(['today']);
});

// Specs/1291-alerts AC-15 (R-30 to R-32, R-34; #531 AC-5, AC-6): the to-dos that are not for now sit
// under a thin line below today's, with no heading, the next to come back first, three of them and
// "Show n more"; today's number leaves them out. Such a row is quieter, with when it returns at its
// end; a click or ↵ on it offers Bring back now and the choices, with Rename and Drop. With none
// there is no line.
test('today with put-off to-dos', async ({ page }) => {
  // Tall enough that the list needs no scroll: when a row folds under load, Playwright's retries
  // scroll the target into view at another alignment and the pointer ends off the row (seen on
  // the macos-26 image run of #1033).
  const tall = { width: 900, height: 1000 };
  const row = (id, title, back, marks = []) => ({ id, title, marks, back, stale: false, rolled: 0, reply: false, source: { key: 'you', label: 'You' } });
  await open(page, 'home.html#home', tall);
  await expect(page.locator('#today-root .tasks-title')).toBeVisible();
  await expect(page.locator('#later')).toHaveCount(0);
  await page.addInitScript((later) => {
    window.__mockOverrides = { home_today: () => ({ ...window.__fixtureHomeToday, later }) };
  }, [
    row(11, 'Call the bank', '15:30', ['by 16:00']),
    row(12, 'Water the plants', 'Sat 28, 09:00'),
    row(13, 'Send Ana the numbers', 'Monday', ['after Call the insurance']),
    row(14, 'Renew the passport', 'Mon 14 Dec'),
    row(15, 'Book the offsite', 'Mon 14 Dec'),
  ]);
  await open(page, 'home.html#home', tall);
  await expect(page.locator('.tasks-title')).toHaveText('Today · 2 done, 4 to go');
  const later = page.locator('#later');
  const rows = later.locator('[data-piece="task-row"]');
  await expect(later.locator('h2, h3')).toHaveCount(0);
  await expect(rows.locator('.title')).toHaveText(['Call the bank', 'Water the plants', 'Send Ana the numbers']);
  await expect(rows.locator('.back')).toHaveText(['15:30', 'Sat 28, 09:00', 'Monday']);
  await expect(rows.locator('.tag')).toHaveText(['by 16:00', 'after Call the insurance']);
  // Below the active ones, after the line; quieter than they are.
  const adder = await page.locator('#today-root .adder').boundingBox();
  expect((await later.boundingBox()).y).toBeGreaterThanOrEqual(adder.y + adder.height);
  expect(await later.evaluate((l) => getComputedStyle(l).borderTopWidth)).toBe('1px');
  const colour = (of) => of.locator('.title').first().evaluate((t) => getComputedStyle(t).color);
  expect(await colour(rows)).not.toBe(await colour(page.locator('#today-root .tasks').first()));
  await page.mouse.move(0, 0);
  await expect(page.locator('#today-root .today > div')).toHaveScreenshot('today-put-off.png');

  const more = later.getByRole('button', { name: 'Show 2 more' });
  await expect(more).toHaveAttribute('aria-expanded', 'false');
  await more.click();
  await expect(rows).toHaveCount(5);
  await expect(later.getByRole('button', { name: 'Show less' })).toHaveAttribute('aria-expanded', 'true');
  expect(await layoutProblems(page)).toEqual([]);
  expect((await later.boundingBox()).y + (await later.boundingBox()).height + 40).toBeLessThanOrEqual(page.viewportSize().height);

  // A click anywhere on the row's line, or ↵ on its title, opens the choices; never a rename.
  const last = async () => (await invokes(page, 'tasks_act')).at(-1);
  await rows.nth(0).locator('.back').click();
  await expect(page.getByRole('menuitem')).toHaveText([
    'Bring back now', '1In 30 minutes10:00', '2In 1 hour10:30', '3In 3 hours12:30', '4TomorrowSat 28, 09:00', '5MondayMon 30, 09:00', '6Pick a day and time', 'Rename', 'Drop',
  ]);
  await page.getByRole('menuitem', { name: 'Bring back now' }).click();
  await expect.poll(last).toEqual({ id: 11, action: 'bring_back', value: null });
  await rows.nth(1).locator('.title').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menu')).toBeVisible();
  await page.keyboard.press('5');
  await expect.poll(last).toEqual({ id: 12, action: 'remind', value: '5' });
  // The keyboard leaves that row: while it is there the row stays open and a click below it moves.
  await page.evaluate(() => document.activeElement.blur());

  // Done, Drop and Rename as on any row; the day is read again after each.
  const reads = (await invokes(page, 'home_today')).length;
  await rows.nth(3).getByRole('button', { name: 'Done: Renew the passport' }).click();
  await expect.poll(async () => (await invokes(page, 'home_today')).length).toBe(reads + 1);
  expect(await last()).toEqual({ id: 14, action: 'done', value: null });
  await rows.nth(4).locator('.title').click();
  await page.getByRole('menuitem', { name: 'Drop' }).click();
  await expect.poll(last).toEqual({ id: 15, action: 'drop', value: null });
  await rows.nth(0).locator('.title').click();
  await page.getByRole('menuitem', { name: 'Rename' }).click();
  await later.getByRole('textbox', { name: 'Rename Call the bank' }).fill('Call the bank about the card');
  await page.keyboard.press('Enter');
  await expect.poll(last).toEqual({ id: 11, action: 'rename', value: 'Call the bank about the card' });
  await later.getByRole('button', { name: 'Show less' }).click();
  await expect(rows).toHaveCount(3);
});

// Spec 151, AC-16: Privacy names the selected text, sent to the cleanup provider only when you
// ask Hyper to edit it.
test('settings-privacy-voice-edits', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockSettingsPatch = { destinations: [{ role: 'cleanup', name: 'Groq', model: 'llama-3.3-70b-versatile', fallback_for: null, on_this_mac: false }] };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('privacy'));
  await expect(page.locator('#privacy')).toContainText('when Hyper takes your words as an edit, the selected text go to');
});

// #1567 AC-4: what each provider gets, with the lines on the selected text, whole in their rows.
test('settings-privacy-providers', async ({ page }) => {
  await page.addInitScript(() => {
    const groq = { name: 'Groq', model: 'openai/gpt-oss-20b', fallback_for: null, on_this_mac: false };
    const speech = { ...groq, role: 'speech', name: 'Speechmatics', model: 'melia-1' };
    window.__mockSettingsPatch = { destinations: [speech, { ...groq, role: 'cleanup' }, { ...groq, role: 'commands' }] };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('privacy'));
  const providers = page.locator('#privacy [data-words^="providers speech"]');
  await expect(providers.locator('.row')).toHaveCount(3);
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await expect(providers).toHaveScreenshot('settings-privacy-providers.png');
});

// #1043: AssemblyAI is the one speech provider that also gets the dictionary's words. Its
// row says so, as the main provider or the fallback; the others get the audio alone.
test('settings-privacy-dictionary-words', async ({ page }) => {
  await page.addInitScript(() => {
    const speech = { role: 'speech', name: 'Speechmatics', model: 'melia-1', fallback_for: null, on_this_mac: false };
    const words = { ...speech, name: 'AssemblyAI', model: 'assemblyai-stt-3-7-realtime', fallback_for: 'Speechmatics' };
    window.__mockSettingsPatch = { destinations: [speech, words] };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('privacy'));
  const providers = page.locator('#privacy [data-words^="providers speech"]');
  await expect(providers.getByText('Your audio goes to Speechmatics', { exact: true })).toBeVisible();
  await expect(providers.getByText('Your audio and words from your dictionary go to AssemblyAI', { exact: true })).toBeVisible();
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await expect(providers).toHaveScreenshot('settings-privacy-dictionary-words.png');
});

// #231: the log of commands follows the dictations' switch and days, not the size limit (spec 27, R-28;
// the store's `cleanup_commands`), and holds the tool's arguments: a ticket's body can carry selected
// text. With History off, rows kept before go at 30 days. The page says so beside the dictations.
test('settings-privacy-commands-kept', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('privacy'));
  const kept = page.locator('#privacy [data-words^="history dictation audio"]');
  await expect(kept).toContainText(
    "Your commands are kept on this Mac too, with what HyperMe understood, such as a ticket's text, for the time set in “Keep for”. If you turn this off, the ones already kept stay for up to 30 days.",
  );
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await expect(kept).toHaveScreenshot('settings-privacy-commands-kept.png');
});

// #1578: Privacy names the service that writes the notes of a meeting, and says what it gets. With the
// notes off, as HyperMe comes, it says who gets the text if Make notes is pressed.
test('settings-privacy-meetings', async ({ page }) => {
  await page.addInitScript(() => {
    const groq = { name: 'Groq', model: 'openai/gpt-oss-20b', fallback_for: null, on_this_mac: false };
    const speech = { ...groq, role: 'speech', name: 'Speechmatics', model: 'melia-1' };
    window.__mockSettingsPatch = { destinations: [speech, { ...groq, role: 'cleanup' }, { ...groq, role: 'commands' }] };
  });
  await openMeetingSettings(page, { notes_go_to: 'Anthropic', who_reads: 'After the call, the full text goes to Anthropic, which writes the notes.' });
  await page.evaluate(() => window.openSettings('privacy'));
  const providers = page.locator('#privacy [data-words^="providers speech"]');
  await expect(providers.locator('.row')).toHaveCount(4);
  const line = page.locator('#privacy-meetings');
  await expect(line).toContainText('Anthropic');
  await expect(line).toContainText('After the call, the full text goes to Anthropic, which writes the notes.');
  await expect(line).toContainText("If a service writes a meeting's notes, it gets the meeting's text, never its sound.");
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await expect(providers).toHaveScreenshot('settings-privacy-meetings.png');
});

test('settings-privacy-meetings-off', async ({ page }) => {
  const who_reads = 'No service gets the text unless you press Make notes. Then Groq does.';
  await openMeetingSettings(page, { cleanup: 'off', by_itself: false, notes_go_to: '', who_reads });
  await page.evaluate(() => window.openSettings('privacy'));
  const line = page.locator('#privacy-meetings');
  await expect(line).toContainText('Meeting notes');
  await expect(line).toContainText(`${who_reads} If a service writes a meeting's notes, it gets the meeting's text, never its sound.`);
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await expect(line).toHaveScreenshot('settings-privacy-meetings-off.png');
});

// A Mac too old for Meetings sends nothing of one.
test('settings-privacy-no-meetings', async ({ page }) => {
  await openMeetingSettings(page, { too_old: true, notes_go_to: '' });
  await page.evaluate(() => window.openSettings('privacy'));
  await expect(page.locator('#privacy')).toContainText('Audio and text go only to the providers listed here');
  await expect(page.locator('#privacy-meetings')).toHaveCount(0);
});

// #1567 AC-4: Privacy says what a command and a question to Hyper send, as the code does today: a
// command takes any selected text, whatever its words. A question may go to the commands provider
// first, as a command does; the answer's provider gets no selection, but the chat's earlier
// messages, and the titles of the day when the chat is about it.
test('settings-privacy-commands-and-questions', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockSettingsPatch = { destinations: [{ role: 'commands', name: 'Groq', model: 'openai/gpt-oss-20b', fallback_for: null, on_this_mac: false }] };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('privacy'));
  const privacy = page.locator('#privacy');
  await expect(privacy).toContainText('Your command, the date, time and time zone, the app name, your dictionary, the names of your connected accounts, and the text you have selected if your words seem to refer to it or you choose “Include the selected text”, go to Groq');
  await expect(privacy).not.toContainText('when you say');
  // The classifier is the cleanup model, and a commands model that fails hands over to another.
  const others = privacy.locator('.row[data-words^="voice commands cleanup"]');
  await expect(others).toContainText('The words of a command or a question may also go to your cleanup provider, to tell what you are asking for.');
  await expect(others).toContainText('If the Voice commands provider fails or has no key, everything meant for it may go to your cleanup fallback or, if you have none, to your cleanup provider.');
  const questions = privacy.locator('.row[data-words^="chat question"]');
  await expect(questions).toContainText('HyperMe may first send a question to the Voice commands provider, as it does a command, to tell what you are asking for.');
  await expect(questions).toContainText('To answer it, HyperMe sends your question, the earlier messages of that chat, the date, time and time zone, and your dictionary to the provider config.toml sets for Chat under [models]: Groq, unless you changed it.');
  await expect(questions).toContainText('In a chat about your day or week, it also sends the titles and times of your meetings and to-dos, the names of the people invited to those meetings, never their email addresses, and which to-dos are done or dropped.');
  await expect(questions).toContainText('A chat about a mail goes to the provider set there for Email instead: also Groq, unless you changed it.');
  const searches = privacy.locator('.row[data-words^="searches connected"]');
  await expect(searches).toContainText("When a ticket's card opens, HyperMe searches that GitHub or Linear account for similar issues with the ticket's title, before you press Enter.");
  await expect(searches).toContainText("When an event's card opens, HyperMe may ask your Google Calendar for that day's events, to find clashes.");
  await expect(searches).toContainText('If you ask for a mail summary and no mail on this Mac matches, HyperMe searches your Gmail with your words.');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

// #675 AC-6a: the preview switches are gone. Advanced has no preview row and says "preview"
// nowhere: the 0.2 switch was removed on 4 December 2026, the 0.3 one on 8 December 2026.
test('settings-no-preview-row', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  await page.locator('#general .row[data-words="advanced"] input').check();
  await page.evaluate(() => window.openSettings('advanced'));
  await expect(page.locator('#advanced .row')).not.toHaveCount(0);
  await expect(page.locator('#advanced .row[data-words*="preview"]')).toHaveCount(0);
  await expect(page.locator('#advanced')).not.toContainText(/preview/i);
});

// Spec 1037 AC-13 (R-10, R-10a, R-11, R-14): Advanced shows "Voice commands model" with the line
// that says what Automatic chose; its menu has Automatic first, then each provider's models with
// the level each is picked at; no level control under Automatic. A pick sends its provider, model
// and level; Automatic sends no provider.
test('settings-advanced-commands', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  await page.locator('#general .row[data-words="advanced"] input').check();
  await page.evaluate(() => window.openSettings('advanced'));
  const row = page.locator('#commands-model');
  await expect(row).toContainText('Voice commands model');
  await expect(row.locator('#commands-model-line')).toHaveText(
    "Automatic: Anthropic claude-haiku-5-5, the most accurate of your providers on HyperMe's command test (December 2026)",
  );
  const menu = row.getByRole('combobox', { name: 'Voice commands model' });
  await expect(menu.locator('option')).toHaveText(['Automatic', 'openai/gpt-oss-120b · default', 'claude-haiku-5-5 · low', 'claude-sonnet-5-5 · default']);
  await expect(menu.locator('optgroup')).toHaveCount(2);
  await expect(menu).toHaveValue('');
  await expect(row.getByRole('combobox', { name: 'Voice commands reasoning' })).toHaveCount(0);
  await expect(page).toHaveScreenshot('settings-advanced-commands.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await menu.selectOption({ label: 'claude-haiku-5-5 · low' });
  await menu.selectOption({ label: 'Automatic' });
  const set = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'commands_model_set').map((c) => c.args));
  expect(set).toEqual([
    { provider: 'anthropic', model: 'claude-haiku-5-5', level: 'low' },
    { provider: null, model: '', level: null },
  ]);
});

// Spec 1037 R-10, R-10a (#1086's default): a pick shows its model and its level control.
test('settings-advanced-commands-picked', async ({ page }) => {
  await page.addInitScript(() => {
    // Read when Settings asks, after the fixture is set.
    Object.defineProperty(window, '__mockSettingsPatch', {
      get: () => ({ commands: { ...window.__fixtureSettings.commands, automatic: false, line: '', provider: 'groq', provider_name: 'Groq', model: 'openai/gpt-oss-120b', reasoning: null, levels: ['low', 'high'] } }),
    });
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('advanced'));
  const row = page.locator('#commands-model');
  await expect(row.locator('#commands-model-line')).toHaveText('Groq openai/gpt-oss-120b');
  await expect(row.getByRole('combobox', { name: 'Voice commands model' })).toHaveValue('groq\topenai/gpt-oss-120b');
  await expect(row.getByRole('combobox', { name: 'Voice commands reasoning' }).locator('option')).toHaveText(['Provider default', 'low', 'high']);
});

// Spec 1037 R-10 (review of PR 1105): a pick the menu does not offer still shows in it.
test('settings-advanced-commands-unlisted', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, '__mockSettingsPatch', {
      get: () => ({ commands: { ...window.__fixtureSettings.commands, automatic: false, line: '', provider: 'openai', provider_name: 'OpenAI', model: 'gpt-5-mini', reasoning: null, levels: [] } }),
    });
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('advanced'));
  const menu = page.getByRole('combobox', { name: 'Voice commands model' });
  await expect(menu).toHaveValue('openai\tgpt-5-mini');
  await expect(menu.locator('option:checked')).toHaveText('OpenAI gpt-5-mini (not in the list)');
});

// Spec 1037 R-10 (#1086's default): the Voice commands page keeps the key and the tools; its model
// menu is one line that opens Advanced.
test('settings-commands-points-to-advanced', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, '__mockSettingsPatch', {
      get: () => {
        const roles = window.__fixtureSettings.roles;
        return { roles: [...roles, { ...roles[1], role: 'commands', label: 'Voice commands', fallback: null }] };
      },
    });
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('commands'));
  const here = page.locator('#commands-model-here');
  await expect(here).toHaveText('Model: Automatic (Anthropic claude-haiku-5-5) · Change in Advanced');
  await expect(page.locator('#commands [role="radiogroup"]')).toHaveCount(0);
  await here.getByRole('link', { name: 'Change in Advanced' }).click();
  await expect(page.locator('#commands-model')).toBeVisible();
  await expect(page.locator('.settings nav a[href="#advanced"]')).toBeVisible();
});

// Spec 922 R-7, R-18, R-48 (AC-11, AC-13): Voice commands has the one switch, off by default. It
// says that it does nothing with no model for it; with one, who gets what Hyper reads, there and,
// once it is on, in Privacy.
test('settings-work-it-out', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, '__mockSettingsPatch', {
      get: () => {
        const { roles, commands, config } = window.__fixtureSettings;
        const patch = { roles: [...roles, { ...roles[1], role: 'commands', label: 'Voice commands', fallback: null }] };
        if (!window.__fit) return patch;
        const why_not = window.__fit === 'unscored' ? 'New requests do not reach it: HyperMe has not measured your voice commands model. Pick another in Advanced. Chats it already started still use Anthropic.' : null;
        const agent = { provider_name: 'Anthropic', model: 'claude-sonnet-5-5', on_this_mac: window.__fit === 'mac', why_not };
        return { ...patch, commands: { ...commands, agent }, config: { ...config, work_it_out: true } };
      },
    });
  });
  const show = async (section) => {
    await open(page, 'home.html#home');
    await page.evaluate((id) => window.openSettings(id), section);
  };
  await show('commands');
  const row = page.locator('#commands .row[data-words^="let hyper work things out"]');
  const toggle = row.locator('input[type="checkbox"]');
  await expect(toggle).not.toBeChecked();
  await expect(toggle).toHaveAccessibleName('Let Hyper work things out');
  await expect(toggle).toHaveAccessibleDescription(/shows the words it searches for/);
  await expect(row).toContainText('Hyper searches your Google Calendar and Gmail and reads your to-dos');
  // Spec 922 AC-23 (slice 7): the changes it may prepare, that they wait for a yes, and who gets the mail.
  await expect(row).toContainText('It can also prepare a new to-do, a new event in your Google Calendar or a Gmail draft that replies to a mail, each only if you confirm it on its card. To write that draft, the last messages of that thread and your messages in the chat go to the model that writes your emails.');
  await expect(row).toContainText('It does nothing yet: no model');
  await expect(row).not.toContainText('your words, the date and time zone');
  await row.scrollIntoViewIfNeeded();
  await expect(page).toHaveScreenshot('settings-work-it-out.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await toggle.check();
  const saved = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'settings_set').map((c) => c.args));
  expect(saved).toEqual([{ section: 'commands', key: 'work_it_out', value: true }]);
  const inPrivacy = page.locator('#privacy .row', { hasText: 'Let Hyper work things out' });
  await page.evaluate(() => window.openSettings('privacy'));
  await expect(inPrivacy).toHaveCount(0);

  await page.addInitScript(() => (window.__fit = 'cloud'));
  await show('commands');
  await expect(toggle).toBeChecked();
  await expect(row).toContainText('The mails Hyper opens go to Anthropic (claude-sonnet-5-5) with their text: who wrote them and to whom, their dates and subjects, the other messages of the thread and the names of attachments, not the attachments. A very long thread is cut. Of the mails it only finds, the sender, date, subject and first lines go. So do your words, the date and time zone, the titles and times of the events it finds, with the names of the people invited but not their email addresses, and the titles, state and dates of your open to-dos, those from meetings, GitHub, Linear and mail included. A meeting\'s notes and text do not go. All this is for that request and its follow-ups only.');
  await row.scrollIntoViewIfNeeded();
  await expect(page).toHaveScreenshot('settings-work-it-out-ready.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await page.evaluate(() => window.openSettings('privacy'));
  await expect(inPrivacy).toContainText('The mails Hyper opens go to Anthropic with their text: who wrote them and to whom, their dates and subjects, the other messages of the thread and the names of attachments, not the attachments. A very long thread is cut. Of the mails it only finds, the sender, date, subject and first lines go. So do your words, the date and time zone, the titles and times of the events it finds, with the names of the people invited but not their email addresses, and the titles, state and dates of your open to-dos, those from meetings, GitHub, Linear and mail included. A meeting\'s notes and text do not go. The search words and days go to Google. A to-do it prepares is added to your list, an event to your Google Calendar and a reply to your Gmail drafts, only if you confirm it. To write a reply, the last messages of that thread and your messages in the chat go to the model that writes your emails');

  // Review of PR 1430: with a voice commands model not measured, a chat Hyper started still sends, so
  // Privacy keeps its row.
  await page.addInitScript(() => (window.__fit = 'unscored'));
  await show('commands');
  await expect(row).toContainText('Chats it already started still use Anthropic.');
  await page.evaluate(() => window.openSettings('privacy'));
  await expect(inPrivacy).toContainText('go to Anthropic');
  expect(await layoutProblems(page, '.settings')).toEqual([]);

  await page.addInitScript(() => (window.__fit = 'mac'));
  await show('commands');
  await expect(row).toContainText('runs on this Mac, so the events, to-dos and other mails stay here; only the search words and days go to Google');
});

// Spec 391, R-6, AC-1, AC-17 (QS-4, owner, 4 December 2026): Settings → Shortcuts has the
// quick-sheet shortcut, ⌥Space by default, None, or a chord; a chord the config check refuses (it
// clashes with the dictation key) says why; a default that clashes says so on the row.
test('settings-sheet-shortcut', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      settings_set: ({ key, value }) => {
        if (key === 'sheet_hotkey' && value === 'fn+ctrl+k') throw new Error('dictation.sheet_hotkey is "fn+ctrl+k": overlaps the dictation key, so both would start');
        return null;
      },
    };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('shortcuts'));
  const row = page.locator('#shortcuts .row[data-words^="quick sheet"]');
  await expect(row).toContainText('Quick sheet (press)');
  const choice = row.locator('select');
  await expect(choice).toHaveValue('default');
  await expect(row.locator('option[value="default"]')).toHaveText('⌥Space');
  await expect(row.locator('input')).toBeHidden();
  await choice.selectOption('chord');
  const chord = row.locator('input');
  await expect(chord).toBeVisible();
  await chord.fill('fn+ctrl+k');
  await chord.press('Enter');
  await expect(page.locator('#error')).toContainText('overlaps the dictation key');
  await choice.selectOption('chord');
  await row.locator('input').fill('cmd+shift+k');
  await row.locator('input').press('Enter');
  await choice.selectOption('off');
  await choice.selectOption('default');
  const saved = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'settings_set').map((c) => c.args));
  expect(saved).toEqual([
    { section: 'dictation', key: 'sheet_hotkey', value: 'fn+ctrl+k' },
    { section: 'dictation', key: 'sheet_hotkey', value: 'cmd+shift+k' },
    { section: 'dictation', key: 'sheet_hotkey', value: 'off' },
    { section: 'dictation', key: 'sheet_hotkey', value: '' },
  ]);
});

// AC-17: a default shortcut that clashes with the dictation key (Right Option) is not listened
// to, and the row says so.
test('settings-sheet-shortcut-clash', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockSettingsPatch = { config: { hotkey: 'right_option', sheet_hotkey: null, sheet_hotkey_clash: 'dictation key' } };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('shortcuts'));
  await expect(page.locator('#shortcuts .row[data-words^="quick sheet"] .bad')).toHaveText('Shares a key with your dictation key, so it is off: choose another chord.');
});

// Spec 271, slice 1 (R-19, R-19a, AC-10): Privacy has Keep chats, its days and Clear chats
// beside the history settings; Clear chats asks once, then calls `chat_clear`.
test('privacy-chats', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('privacy'));
  const rows = page.locator('#privacy .row[data-words^="chats"]');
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

// AC-8: the connect dialog shows the "Hyper, what's on my … calendar?" example.
test('connect-dialog-example', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      connectors_view: {
        rows: [], setup: [], pages: [], privacy: null,
        choices: [{ id: 'google', name: 'Google', note: 'Mail and calendar', ready: true }],
        sheets: [{
          connector: 'google', name: 'Google', client_saved: true, client_id: 'id', commands: [],
          features: [{ id: 'calendar', label: 'Calendar', on_by_default: true }],
        }],
      },
    };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('connectors'));
  await page.getByRole('button', { name: '+ Add connector' }).click();
  await page.getByRole('button', { name: 'Set up' }).click();
  const dialog = page.locator('#connectors-oauth');
  await expect(dialog).toContainText('Step 2 of 2');
  await dialog.getByLabel('Personal').check();
  const say = dialog.locator('.say');
  await expect(say).toHaveText('You’ll say it: “Hyper, what’s on my personal calendar?”');
});

// #1191 (feedback 49): History with 2,000 dictations in one page, of lengths that make many rows
// taller or shorter than their estimate, and counters on what a scroll may cost: reads of the
// list's `offsetTop` and of the scroller's `scrollHeight` (each can force a layout), and day labels
// formatted (Intl). Counted in the page, before it loads; nothing in the app is there for the test.
async function openLongHistory(page, opener = open, say = 'send the weekly update to the team before lunch and mention the release moved to thursday', at = '') {
  await page.addInitScript((say) => {
    const counts = { offsetTop: 0, scrollHeight: 0, dayLabels: 0 };
    window.__counts = counts;
    // Reads are also counted per animation frame (`perFrame[key]` holds the most in any one frame).
    let frame = 0;
    const tick = () => { frame += 1; requestAnimationFrame(tick); };
    requestAnimationFrame(tick);
    const inFrame = {};
    counts.perFrame = {};
    const count = (proto, name, key, when) => {
      const d = Object.getOwnPropertyDescriptor(proto, name);
      Object.defineProperty(proto, name, { ...d, get() {
        if (when(this)) {
          counts[key] += 1;
          const at = inFrame[key]?.frame === frame ? inFrame[key] : (inFrame[key] = { frame, n: 0 });
          at.n += 1;
          counts.perFrame[key] = Math.max(counts.perFrame[key] ?? 0, at.n);
        }
        return d.get.call(this);
      } });
    };
    count(HTMLElement.prototype, 'offsetTop', 'offsetTop', (el) => el.id === 'list');
    count(Element.prototype, 'scrollHeight', 'scrollHeight', (el) => el.tagName === 'MAIN');
    // Only the day label's formatter names the weekday; a row's time does not. Wrapped where the
    // page reads Intl.DateTimeFormat, whichever one the clock's stand-in put there.
    let Current = Intl.DateTimeFormat;
    function Counted(...args) {
      const f = new Current(...args);
      if (!f.resolvedOptions().weekday) return f;
      return new Proxy(f, {
        get(t, k) {
          if (k === 'format') return (d) => { counts.dayLabels += 1; return t.format(d); };
          const v = Reflect.get(t, k);
          return typeof v === 'function' ? v.bind(t) : v;
        },
      });
    }
    Object.defineProperty(Intl, 'DateTimeFormat', { configurable: true, get: () => Counted, set: (v) => { Current = v; } });
    const words = say.split(' ');
    const now = Date.now();
    const all = Array.from({ length: 2000 }, (_, i) => {
      const n = 3 + ((i * 37) % 60);
      const text = Array.from({ length: n }, (_, k) => words[(i + k) % words.length]).join(' ') + '.';
      return { id: 2000 - i, started_ms: now - i * 17 * 60000, app: 'Notes', language: 'en', text, state: 'done', message: null, has_audio: true, sample: false, audio_ms: 4000, heard: text, actions: [{ id: 'copy', label: 'Copy', key: '⌘C' }] };
    });
    // Given once the styles are loaded: WebKit can run the page before them (#1116), where nothing
    // scrolls yet and all 2,000 rows are drawn at once, which holds the page for a minute or more.
    // The app asks for 50 at a time.
    window.__mockOverrides = { home_page: ({ before }) => {
      const page = before ? [] : all;
      const late = [...document.querySelectorAll('link[rel="stylesheet"]')].filter((l) => !l.sheet);
      return late.length ? Promise.all(late.map((l) => new Promise((r) => l.addEventListener('load', r)))).then(() => page) : page;
    } };
  }, say);
  await opener(page, 'home.html#history' + (at && '/' + at));
  await expect(page.locator(`.row[data-id="${at || 2000}"]`)).toBeVisible();
}
const frames = (page, n = 2) => page.evaluate((n) => new Promise((done) => { const step = (k) => (k ? requestAnimationFrame(() => step(k - 1)) : done()); step(n); }), n);
const resetCounts = (page) => page.evaluate(() => { for (const k in window.__counts) window.__counts[k] = k === 'perFrame' ? {} : 0; });

// #1203: Home opens a section by its hash, and no element may carry that hash as its id. When
// History's section was `id="history"`, WebKit kept the scroll on the fragment's target, on each
// layout, until the page finished loading: under CPU load the wheel and ↓ were put back at the
// section's top while the list measured its rows. An image that takes 20 s holds the page's load
// open here, as the load did: the wheels must land while it is still loading, so the test never
// waits for the load to end. On the hosted Mac (approval run 50967102137) a wheel scrolled main to
// 500 with no write from our code, but more than 1.5 s after it was sent: each wheel now has 5 s,
// three times the longest seen, and the image outlasts three such waits and the ↓ steps.
test('history-hash-scrolls', async ({ page }) => {
  await page.route('**/slow-load.png', async (route) => {
    await new Promise((r) => setTimeout(r, 20000));
    await route.fulfill({ status: 404 }).catch(() => {});
  });
  await page.addInitScript(() => {
    document.addEventListener('DOMContentLoaded', () => { const img = document.createElement('img'); img.src = '/slow-load.png'; img.alt = ''; img.hidden = true; document.body.append(img); });
    // What a failed wheel did (#1203): whether main scrolled at all, and every write to main's
    // scrollTop with the code that made it. No wheel listener: even a passive one sends WebKit's
    // wheels another way, and with it the old id="history" passes this test.
    const seen = { scrolls: 0, writes: [] };
    window.__wheelSeen = seen;
    document.addEventListener('scroll', (e) => { if (e.target.tagName === 'MAIN') seen.scrolls += 1; }, { capture: true, passive: true });
    const d = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollTop');
    Object.defineProperty(Element.prototype, 'scrollTop', { ...d, set(v) {
      if (this.tagName === 'MAIN') seen.writes.push({ to: Math.round(v), by: (new Error().stack ?? '').split('\n')[1] ?? '' });
      d.set.call(this, v);
    } });
  });
  await openLongHistory(page, async (p, url) => {
    await p.clock.setFixedTime(new Date('2026-11-27T09:30:00+01:00'));
    await p.setViewportSize({ width: 900, height: 600 });
    await p.goto(url, { waitUntil: 'domcontentloaded' });
  });
  // A row counts as visible once it is laid out, which can be before WebKit has drawn it. On the
  // hosted Mac (run 50917608546) a wheel sent that early scrolled nothing: 0 after the first wheel,
  // where the old bug gives the section's top, 32. So the list is drawn first, as the other History
  // scroll tests do, and the mouse is over a list that can scroll.
  await frames(page, 2);
  expect(await page.evaluate(() => document.readyState)).not.toBe('complete');
  const main = page.locator('main');
  const box = await main.boundingBox();
  const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  expect(await main.evaluate((m, at) => m.scrollHeight > m.clientHeight + 1500 && m.contains(document.elementFromPoint(at.x, at.y)), at), 'the mouse is over a list that can scroll').toBe(true);
  await page.mouse.move(at.x, at.y);
  for (let i = 1; i <= 3; i++) {
    const from = await main.evaluate((m) => m.scrollTop);
    await page.mouse.wheel(0, 500);
    const seen = () => page.evaluate(() => ({ ...window.__wheelSeen, top: document.querySelector('main').scrollTop, readyState: document.readyState }));
    await expect.poll(() => main.evaluate((m) => m.scrollTop), { message: `wheel ${i}`, timeout: 5000 }).toBeGreaterThan(from + 400)
      .catch(async (e) => { throw new Error(`wheel ${i} from ${from}: ${JSON.stringify(await seen())}`, { cause: e }); });
    // And it stays there through the next layouts, where the old fragment bug put it back.
    await frames(page, 3);
    expect(await main.evaluate((m) => m.scrollTop), `wheel ${i} kept: ${JSON.stringify(await seen())}`).toBeGreaterThan(from + 400);
  }
  // ↓ walks the rows down from the first; the selected row stays in view as the list scrolls.
  await main.evaluate((m) => { m.scrollTop = 0; });
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('.row[data-id="2000"]')).toHaveClass(/sel/);
  const before = await main.evaluate((m) => m.scrollTop);
  for (let i = 0; i < 12; i++) await page.keyboard.press('ArrowDown');
  await expect(page.locator('.row.sel')).toBeInViewport();
  expect(await main.evaluate((m) => m.scrollTop)).toBeGreaterThan(before + 400);
  expect(await page.evaluate(() => document.readyState), 'the page still loading throughout').not.toBe('complete');
});

// #1191 AC-1: many scroll events in one frame read the viewport once in that frame, not once each.
test('history-scroll-one-read-per-frame', async ({ page }) => {
  await openLongHistory(page);
  await frames(page);
  await resetCounts(page);
  await page.evaluate(() => {
    const main = document.querySelector('main');
    for (let i = 0; i < 20; i++) main.dispatchEvent(new Event('scroll'));
  });
  await frames(page);
  // Under load another frame may measure as well (a row resized), so the count is per frame.
  const { perFrame } = await page.evaluate(() => window.__counts);
  expect(perFrame.offsetTop ?? 0).toBeLessThanOrEqual(1);
  expect(perFrame.scrollHeight ?? 0).toBeLessThanOrEqual(1);
});

// #1191 AC-2, AC-3: scrolling through a long list already shown formats no day label again, while
// rows mount and are measured; only the rows near the viewport are in the page, and the one at the
// top of the viewport is there.
test('history-scroll-no-relabel', async ({ page }) => {
  await openLongHistory(page);
  await frames(page);
  await resetCounts(page);
  const main = page.locator('main');
  // What is drawn at the viewport's top (a row or a day heading), and whether only the rows near
  // the viewport are in the page.
  const shown = () => page.evaluate(() => {
    const m = document.querySelector('main').getBoundingClientRect();
    const covered = [...document.querySelectorAll('#list .row, #list .day')].some((r) => { const b = r.getBoundingClientRect(); return b.top <= m.top + 1 && b.bottom > m.top; });
    return { few: document.querySelectorAll('#list .row').length < 60, covered };
  });
  // Each step is polled: under load the list can draw a frame or two after the scroll.
  for (let i = 0; i < 15; i++) {
    await main.evaluate((m) => { m.scrollTop += 400; });
    await expect.poll(shown).toEqual({ few: true, covered: true });
  }
  expect((await page.evaluate(() => window.__counts)).dayLabels).toBe(0);
});

// #1273: a scroll position the page writes while a scroll runs competes with that scroll, and one
// of the two is lost. Each write the list makes is counted; the test scrolls through the browser's
// own setter. `scrollUp` scrolls a step a frame, as a flick does, and tells of each step where the
// first row in view moved beyond the scroll itself. Each write says how long the page had heard no
// scroll (`quiet`): the list takes a scroll as stopped after 150 ms of that, and may write then.
//
// On a busy machine the page hears of a scroll late, and the test would run ahead of its rows. So
// each step waits until the page has heard it, then up to 8 frames for the rows around the view to
// be drawn and measured: end to end, from 600 px above it (the list's OVERSCAN); no
// longer, as a list that lost its rows gets them back when it takes the scroll as stopped. A step
// whose rows are not there by then says which part lacked them (`missing`: the view, the 600 px
// above it or below), after how many frames and milliseconds, and whether the page had been told of
// the scroll at all (`told`); so does one that drew something above
// the list's own start (`above`). So a blank that lasts under 8 frames is not reported.
//
// Rows missing only above the view are not a gap anyone sees yet, and a busy machine is late with
// them (#1424). So a step may lack some, 300 px or more above the view (`near`), if the next step,
// made at once, has them all. That is 18 frames, 300 ms at 60 a second, in which a normal scroll
// (1,000 px a second) goes 300 px; what comes into view is held to its own 8 frames. Nearer ones,
// two late steps in a row or a late last one are reported. Measured: no late step in 6,799 on a
// hosted Mac; on a machine kept busy on purpose, 14 in about 10,500, never two in a row and never
// nearer than 496 px. The scroll never stops to wait for them, as a list that lost its rows would
// get them back. An allowed step is told of in the log. Each says what the list had written to the
// scroll by then (`wrote`).
//
// A write
// also says whether a scroll had been made that the page had not heard yet (`unheard`).
//
// The list estimates a row's height from its characters. Words of wide letters make the rows
// taller than that, words of narrow ones shorter, so height always waits to go into the scroll.
const WIDE = 'women summon common warm mammoth gamma commando wigwam swimming mammal';
const NARROW = 'till it is ill still lift little fifty tilt list jill fill';
async function historyScroller(page, words = WIDE) {
  page.on('console', (m) => { if (m.text().startsWith('history-scroll-up')) console.log(m.text()); });
  await openLongHistory(page, open, words);
  await page.evaluate(() => {
    const main = document.querySelector('main');
    const d = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollTop');
    window.__writes = [];
    window.__heard = [];
    window.__asked = -Infinity;
    main.addEventListener('scroll', () => window.__heard.push(performance.now()), { passive: true });
    Object.defineProperty(main, 'scrollTop', { get() { return d.get.call(this); }, set(to) { window.__writes.push({ to, when: performance.now(), quiet: performance.now() - (window.__heard.at(-1) ?? -Infinity), unheard: window.__asked > (window.__heard.at(-1) ?? -Infinity) }); d.set.call(this, to); } });
    const frame = () => new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
    const top = () => main.getBoundingClientRect().top;
    const entries = () => [...document.querySelectorAll('#list .day, #list .row')].map((e) => e.getBoundingClientRect()).sort((a, b) => a.top - b.top);
    const holes = (all) => all.slice(1).filter((r, i) => Math.abs(r.top - all[i].bottom) > 1).length;
    // The part where rows are not drawn or not measured yet, the view first; '' when all are.
    const lacking = () => {
      const all = entries();
      const list = document.getElementById('list').getBoundingClientRect();
      const view = main.getBoundingClientRect();
      const [from, to] = [Math.max(list.top, view.top), Math.min(list.bottom, view.bottom)];
      if (!all.length || all[0].top > from + 1 || all.at(-1).bottom < to - 1) return 'view';
      const gaps = all.slice(1).map((r, i) => [r.top, all[i].bottom].sort((a, b) => a - b)).filter(([a, b]) => b - a > 1);
      if (gaps.some(([a, b]) => b > from && a < to)) return 'view';
      if (gaps.some(([a]) => a >= to)) return 'below the view';
      return near() < Infinity ? 'above the view' : '';
    };
    // How far above the view the nearest place without its row is, of the 600 px kept there.
    const near = () => {
      const all = entries();
      const [list, view] = [document.getElementById('list').getBoundingClientRect().top, main.getBoundingClientRect().top];
      const lost = all.slice(1).map((r, i) => [r.top, all[i].bottom].sort((a, b) => a - b)).filter(([a, b]) => b - a > 1 && b <= Math.max(list, view)).map(([, b]) => b);
      if (all[0].top > Math.max(list, view - 600) + 1) lost.push(all[0].top);
      return Math.round(view - Math.max(-Infinity, ...lost));
    };
    const ready = async (heard) => {
      for (let i = 0; i < 60 && window.__heard.length === heard; i++) await frame();
      let frames = 0;
      const start = performance.now();
      for (; frames < 8 && lacking(); frames++) await frame();
      const missing = lacking();
      return { missing, near: missing === 'above the view' ? near() : undefined, frames, ms: Math.round(performance.now() - start), told: window.__heard.length > heard };
    };
    const scroll = (y) => { const from = d.get.call(main); d.set.call(main, y); if (d.get.call(main) !== from) window.__asked = performance.now(); };
    window.__scrollBy = (by) => scroll(d.get.call(main) + by);
    // A jump: the page must hear it first. On a busy machine's first start the browser told it up to
    // 2.2 s late (#1468), and the list draws the new place's rows only then.
    window.__scrollTo = async (y) => {
      const heard = window.__heard.length;
      const from = d.get.call(main);
      scroll(y);
      const start = performance.now();
      while (d.get.call(main) !== from && window.__heard.length === heard) {
        if (performance.now() - start > 5000) throw new Error('the page never heard the jump');
        await frame();
      }
      await ready(heard);
    };
    window.__scrollUp = async (by, until) => {
      const seen = [];
      // The step before, if it was late with rows far above the view only, and nothing moved.
      let late = null;
      while (d.get.call(main) > until) {
        const row = [...document.querySelectorAll('#list .row')].find((r) => r.getBoundingClientRect().bottom > top());
        const was = row.getBoundingClientRect().top;
        const from = d.get.call(main);
        const heard = window.__heard.length;
        scroll(from - by);
        const asked = from - d.get.call(main);
        const { missing, near, frames, ms, told } = await ready(heard);
        const wrote = window.__writes.length ? `${window.__writes.length} writes, the last ${Math.round(performance.now() - window.__writes.at(-1).when)} ms ago` : 'none';
        // Read once the rows this step drew are measured: they move the row, not the scroll. Late
        // rows had 8 frames for it, and the next step comes at once.
        if (missing !== 'above the view') {
          await frame();
          await frame();
        }
        const off = row.isConnected ? row.getBoundingClientRect().top - was - asked : 0;
        const above = entries()[0].top < document.getElementById('list').getBoundingClientRect().top - 1;
        const step = { at: from, off, above, missing, near, frames, ms, told, wrote };
        if (late && missing) seen.push(late);
        else if (late) console.log('history-scroll-up, a late step allowed (#1424): ' + JSON.stringify(late));
        late = null;
        if (missing === 'above the view' && near >= 300 && Math.abs(off) <= 1 && !above && !seen.length) late = step;
        else if (Math.abs(off) > 1 || above || missing) seen.push(step);
      }
      if (late) seen.push(late);
      return seen;
    };
    // A scroll that goes on until what this returns is called, however slow the Mac: the page hears
    // one in every frame. Its frame is asked for before the one in which the list would take the
    // scroll as stopped, so it runs first and puts that off.
    window.__keepScrolling = () => {
      let next;
      const tell = () => {
        main.dispatchEvent(new Event('scroll'));
        next = requestAnimationFrame(tell);
      };
      tell();
      return () => cancelAnimationFrame(next);
    };
    // The list's first heading against its own place, and the rows in view with no hole over them.
    window.__topOfList = () => {
      const list = document.getElementById('list').getBoundingClientRect();
      const all = entries();
      return { scrollTop: d.get.call(main), first: Math.round((all[0].top - list.top) * 10) / 10, holes: holes(all) };
    };
  });
}

// `scrollUp` can go red, and names the part: a row moved out of its place leaves a gap in the view,
// or in the rows kept above it. Shorter rows: what they add to the scroll keeps it to one step.
for (const [part, from] of [['view', 200], ['above the view', -400]]) test(`history-scroll-up-names-a-gap ${part}`, async ({ page }) => {
  await historyScroller(page, NARROW);
  const seen = await page.evaluate(async (from) => {
    await window.__scrollTo(9000);
    await new Promise((r) => setTimeout(r, 500));
    const main = document.querySelector('main');
    const top = main.getBoundingClientRect().top;
    const row = [...document.querySelectorAll('#list .row')].find((r) => r.getBoundingClientRect().top > top + from);
    row.style.translate = '0 5px';
    const until = main.scrollTop - 100;
    const gap = await window.__scrollUp(100, until);
    row.style.translate = '';
    return { gap, mended: await window.__scrollUp(100, until - 100) };
  }, from);
  expect(seen).toEqual({ gap: [{ at: expect.any(Number), off: expect.any(Number), above: false, missing: part, near: part === 'view' ? undefined : expect.any(Number), frames: 8, ms: expect.any(Number), told: true, wrote: expect.any(String) }], mended: [] });
});

// #1468: a jump is over once the page has heard it, however late the browser tells it, and the rows'
// own limits count from there. A page that never hears it is red.
for (const [name, late] of [['late', 2000], ['never', Infinity]]) test(`history-scroll-up-hears-the-jump ${name}`, async ({ page }) => {
  await historyScroller(page, NARROW);
  const jump = page.evaluate(async (late) => {
    const main = document.querySelector('main');
    let held = true;
    window.addEventListener('scroll', (e) => { if (held) e.stopImmediatePropagation(); }, true);
    if (late < 1e9) setTimeout(() => { held = false; main.dispatchEvent(new Event('scroll')); }, late);
    await window.__scrollTo(9000);
    await new Promise((r) => setTimeout(r, 500));
    const [top, bottom] = [main.getBoundingClientRect().top, main.getBoundingClientRect().bottom];
    return [...document.querySelectorAll('#list .row')].some((r) => r.getBoundingClientRect().bottom > top && r.getBoundingClientRect().top < bottom);
  }, late === Infinity ? 1e9 : late);
  if (late === Infinity) await expect(jump).rejects.toThrow('the page never heard the jump');
  else expect(await jump, 'rows in view after the jump').toBe(true);
});

// #1424: rows far above the view may lack in one step of a scroll, not in the next one too, and near
// it in none: a row that never comes is told of at each step, before its place is in view.
for (const [name, from, late, told] of [['late once', 590, [1], 0], ['late twice, not in a row', 590, [1, 3], 0], ['late twice in a row', 590, [1, 2], 2], ['late once, near the view', 250, [1], 1], ['never there', 590, Array.from({ length: 30 }, (_, i) => i + 1), null]]) test(`history-scroll-up-rows-above-the-view ${name}`, async ({ page }) => {
  await historyScroller(page, NARROW);
  const seen = await page.evaluate(async ([from, late]) => {
    await window.__scrollTo(9000);
    await new Promise((r) => setTimeout(r, 500));
    const main = document.querySelector('main');
    const top = main.getBoundingClientRect().top;
    const row = [...document.querySelectorAll('#list .row')].find((r) => r.getBoundingClientRect().top > top - from);
    // By the test's own scrolls: the list may write one too, on a slow machine.
    const made = new Set();
    main.addEventListener('scroll', () => { row.style.translate = late.includes(made.add(window.__asked).size) ? '0 5px' : ''; });
    return window.__scrollUp(25, main.scrollTop - 250);
  }, [from, late]);
  if (told === null) expect(seen.length).toBeGreaterThan(1);
  const step = { at: expect.any(Number), off: expect.any(Number), above: false, missing: 'above the view', near: expect.any(Number), frames: 8, ms: expect.any(Number), told: true, wrote: expect.any(String) };
  expect(seen).toEqual(Array(told ?? seen.length).fill(step));
});

// #1191 AC-4: scrolling up through rows that were never drawn, whose measured height differs from
// their estimate, the row in view moves only by the scroll itself.
test('history-scroll-up-keeps-place', async ({ page }) => {
  await historyScroller(page);
  await page.evaluate(() => window.__scrollTo(60000));
  expect(await page.evaluate(() => window.__scrollUp(300, 57600))).toEqual([]);
});

test('history-scroll-up-writes-no-scroll', async ({ page }) => {
  await historyScroller(page);
  await page.evaluate(() => window.__scrollTo(60000));
  const { seen, heard, during, after, moved } = await page.evaluate(async () => {
    window.__writes.length = window.__heard.length = 0;
    const seen = await window.__scrollUp(120, 52000);
    const heard = window.__heard.length;
    const during = [...window.__writes];
    const row = [...document.querySelectorAll('#list .row')].find((r) => r.getBoundingClientRect().top > 100);
    const was = row.getBoundingClientRect().top;
    await new Promise((r) => setTimeout(r, 500));
    return { seen, heard, during, after: window.__writes.length - during.length, moved: row.getBoundingClientRect().top - was };
  });
  expect(during.filter((w) => w.quiet < 140 || w.unheard), 'scroll positions written while the scroll ran').toEqual([]);
  expect(heard, 'scrolls the page heard').toBeGreaterThan(20);
  expect(seen).toEqual([]);
  // Once it stops, what the rows above gained goes into the scroll, and nothing in view moves.
  expect(during.length + after).toBeGreaterThan(0);
  expect(Math.abs(moved)).toBeLessThanOrEqual(1);
});

// The page too busy for 200 ms to hear a scroll: the list's 150 ms are over, but the scroll is not.
test('history-busy-page-writes-no-scroll', async ({ page }) => {
  await historyScroller(page);
  await page.evaluate(() => window.__scrollTo(60000));
  const { during, after } = await page.evaluate(async () => {
    await window.__scrollUp(120, 57000);
    window.__writes.length = 0;
    for (let i = 0; i < 5; i++) {
      const heard = window.__heard.length;
      window.__scrollBy(-120);
      for (const end = performance.now() + 200; performance.now() < end; );
      while (window.__heard.length === heard) await new Promise((r) => setTimeout(r));
    }
    const during = [...window.__writes];
    await new Promise((r) => setTimeout(r, 500));
    return { during, after: window.__writes.length - during.length };
  });
  expect(during.filter((w) => w.quiet < 140 || w.unheard)).toEqual([]);
  expect(during.length + after, 'written once it stopped').toBeGreaterThan(0);
});

// A busy WebKit can tell the page of a scroll frames after it was made. Held back here for half a
// second: the list sees that the scroll moved, and does not take it as stopped.
test('history-late-scroll-event-writes-no-scroll', async ({ page }) => {
  await historyScroller(page);
  await page.evaluate(() => window.__scrollTo(60000));
  const { during, after } = await page.evaluate(async () => {
    await window.__scrollUp(120, 57000);
    window.__writes.length = 0;
    const hold = (e) => e.stopImmediatePropagation();
    document.addEventListener('scroll', hold, { capture: true });
    for (let i = 0; i < 5; i++) {
      window.__scrollBy(-20);
      await new Promise((r) => setTimeout(r, 100));
    }
    const during = [...window.__writes];
    document.removeEventListener('scroll', hold, { capture: true });
    await new Promise((r) => setTimeout(r, 700));
    return { during, after: window.__writes.length };
  });
  expect(during).toEqual([]);
  expect(after, 'written once it stopped').toBeGreaterThan(0);
});

// Slowly, and in steps nearly as long as the rows kept drawn above the view; and with rows that
// measure shorter, where a blank would open over the first heading.
for (const [by, words] of [[120, WIDE], [500, WIDE], [120, NARROW]]) test(`history-scroll-up-reaches-the-top by ${by}, ${words === WIDE ? 'taller' : 'shorter'} rows`, async ({ page }) => {
  await historyScroller(page, words);
  await page.evaluate(() => window.__scrollTo(9000));
  const { seen, top, later } = await page.evaluate(async (by) => {
    const seen = await window.__scrollUp(by, 0);
    const top = window.__topOfList();
    await new Promise((r) => setTimeout(r, 500));
    return { seen, top, later: window.__topOfList() };
  }, by);
  expect(seen).toEqual([]);
  // The whole list is there: the first heading at the list's own top, no hole under it.
  expect(top).toEqual({ scrollTop: 0, first: 0, holes: 0 });
  expect(later).toEqual(top);
});

// The Home key or the scroll bar goes to the top in one step, with rows above measured on the way.
test('history-jump-to-the-top-shows-the-first-row', async ({ page }) => {
  await historyScroller(page);
  await page.evaluate(() => window.__scrollTo(60000));
  const { top, later } = await page.evaluate(async () => {
    await window.__scrollUp(120, 56000);
    await window.__scrollTo(0);
    const top = window.__topOfList();
    await new Promise((r) => setTimeout(r, 500));
    return { top, later: window.__topOfList() };
  });
  expect(top).toEqual({ scrollTop: 0, first: 0, holes: 0 });
  expect(later).toEqual(top);
});

// The estimate follows the list's width: with plain words in a narrow window, 10,000 points of rows
// never drawn leave little to correct (at 80 characters a line whatever the width, thousands).
test('history-estimate-follows-the-width', async ({ page }) => {
  await historyScroller(page, 'send the weekly update to the team before lunch and mention the release moved to thursday');
  await page.setViewportSize({ width: 760, height: 600 });
  await page.evaluate(() => window.__scrollTo(60000));
  const corrected = await page.evaluate(async () => {
    const list = document.getElementById('list');
    await new Promise((r) => setTimeout(r, 400));
    const was = list.offsetHeight;
    await window.__scrollUp(300, 50000);
    await new Promise((r) => setTimeout(r, 400));
    return list.offsetHeight - was;
  });
  expect(Math.abs(corrected)).toBeLessThan(300);
});

// A long dictation comes on top, not drawn yet, and a jump lands just under the first heading: the
// row measures far from its estimate, and the heading is at the list's own start at once.
test('history-new-first-row-measured-near-the-top', async ({ page }) => {
  await historyScroller(page);
  await page.setViewportSize({ width: 1500, height: 600 });
  await page.evaluate(() => window.__scrollTo(60000));
  const first = await page.evaluate(async () => {
    const all = window.__mockOverrides.home_page({ before: null });
    window.__mockOverrides.home_page = () => [{ ...all[0], id: 2001, text: 'till it is ill '.repeat(130) }, all[0]];
    window.__mockEmit('home://changed', null);
    await new Promise((r) => setTimeout(r, 400));
    await window.__scrollTo(document.getElementById('list').offsetTop + 50);
    return window.__topOfList().first;
  });
  expect(first).toBe(0);
});

// The window gets wider, then narrow: every row not drawn yet has another estimate, and the first
// row whole under the top edge, by place and not by order in the page, stays. (One cut by the edge
// keeps its bottom.)
test('history-resize-keeps-place', async ({ page }) => {
  await historyScroller(page);
  // Narrow, the page puts more above the list. Set here, not left to the line under the title
  // wrapping: that hangs on the system font, by one point on a Mac and never on Linux.
  await page.addStyleTag({ content: '#page-history .lead { white-space: nowrap } @media (max-width: 800px) { #page-history .lead { height: 60px } }' });
  await page.evaluate(() => window.__scrollTo(60000));
  const row = () => page.evaluate(async () => {
    await new Promise((r) => setTimeout(r, 400));
    const top = document.querySelector('main').getBoundingClientRect().top;
    const row = window.__row ??= [...document.querySelectorAll('#list .row')].filter((r) => r.getBoundingClientRect().top >= top)
      .sort((a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top)[0];
    return row.isConnected ? row.getBoundingClientRect().top - top : null;
  });
  const was = await row();
  await page.setViewportSize({ width: 1200, height: 600 });
  expect(Math.abs((await row()) - was)).toBeLessThanOrEqual(1);
  const above = () => page.evaluate(() => document.getElementById('list').offsetTop);
  const wide = await above();
  await page.evaluate(() => { window.__row = undefined; });
  const then = await row();
  await page.setViewportSize({ width: 760, height: 600 });
  expect(Math.abs((await row()) - then)).toBeLessThanOrEqual(1);
  expect(await above()).toBeGreaterThan(wide);
});

// WebKit can run the page before its stylesheets apply, so the list first reads a width and a place
// that are not its own. Here they apply only once the list is there, and the dictations come after.
const lateStyles = async (page, url) => {
  await page.route('**/home.html*', async (route) => {
    const res = await route.fetch();
    await route.fulfill({ response: res, body: (await res.text()).replace(/<link rel="stylesheet"[^>]*>/g, (link) => link.replace('rel="stylesheet"', 'rel="later"')) });
  });
  await page.addInitScript(() => {
    const read = window.__mockOverrides.home_page;
    const styled = new Promise((r) => { window.__styled = r; });
    window.__mockOverrides.home_page = async (args) => { await styled; return read(args); };
  });
  await page.clock.setFixedTime(new Date('2026-11-27T09:30:00+01:00'));
  await page.setViewportSize({ width: 900, height: 600 });
  await page.goto(url);
  await page.locator('#list').waitFor({ state: 'attached' });
  await frames(page, 3);
  const place = () => page.evaluate(() => { const l = document.getElementById('list'); return [l.offsetTop, l.clientWidth]; });
  const early = await place();
  await page.evaluate(() => Promise.all([...document.querySelectorAll('link[rel="later"]')].map((l) => new Promise((r) => { l.onload = r; l.rel = 'stylesheet'; }))));
  await frames(page, 3);
  expect(await place(), 'the styles moved the list').not.toEqual(early);
  await page.evaluate(() => window.__styled());
};

test('history-late-styles-first-scroll-stays', async ({ page }) => {
  await openLongHistory(page, lateStyles);
  const at = await page.evaluate(async () => {
    const main = document.querySelector('main');
    main.scrollTop = 10;
    await new Promise((r) => setTimeout(r, 400));
    return main.scrollTop;
  });
  expect(at).toBe(10);
});

// Opening at a dictation lands where it lands with the styles there from the start. The one near the
// end needs the page as tall as the new width makes it before the scroll is written.
for (const id of [1955, 3]) {
  test('history-late-styles-opens-at-the-dictation ' + id, async ({ page }) => {
    const place = async (opener) => {
      await openLongHistory(page, opener, WIDE, id);
      const row = page.locator(`.row[data-id="${id}"]`);
      await expect(row).toHaveClass(/sel/);
      await page.evaluate(() => new Promise((r) => setTimeout(r, 400)));
      await expect(row).toBeInViewport();
      return row.evaluate((r) => Math.round(r.getBoundingClientRect().top));
    };
    const there = await place(open);
    // The same address again would only move to its hash, not load the page.
    await page.goto('about:blank');
    expect(await place(lateStyles)).toBe(there);
  });
}

// An arrow key with height still waiting to go into the scroll: the row it selects is whole in
// view, 8 px under the top, not off by that height.
test('history-arrow-key-in-a-scroll-shows-the-row', async ({ page }) => {
  await historyScroller(page);
  await page.evaluate(() => window.__scrollTo(60000));
  const { early, written, at, later } = await page.evaluate(async () => {
    window.__writes.length = 0;
    const stop = window.__keepScrolling();
    await window.__scrollUp(120, 52000);
    const main = document.querySelector('main').getBoundingClientRect();
    const row = [...document.querySelectorAll('#list .row')].find((r) => r.getBoundingClientRect().top >= main.top);
    row.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    const early = window.__writes.splice(0);
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp' }));
    await new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
    const at = () => Math.round((document.querySelector('.row.sel')?.getBoundingClientRect().top ?? NaN) - main.top);
    const now = at();
    const written = [...window.__writes];
    stop();
    await new Promise((r) => setTimeout(r, 500));
    return { early, written, at: now, later: at() };
  });
  expect(early, 'written while the scroll went on, before the key').toEqual([]);
  // One write puts the waiting height into the scroll, one shows the row: height was waiting.
  expect(written, 'written by the key').toHaveLength(2);
  expect(at).toBe(8);
  expect(later).toBe(8);
});

// A new dictation comes on top with height still waiting to go into the scroll: the rows in view
// move by the new row's own height only, then and once the scroll stops, and rows fill the view.
test('history-new-dictation-in-a-scroll', async ({ page }) => {
  await historyScroller(page);
  await page.evaluate(() => window.__scrollTo(60000));
  const { early, added, filled, settled } = await page.evaluate(async () => {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    const frames = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(r))));
    const all = window.__mockOverrides.home_page({ before: null });
    window.__mockOverrides.home_page = () => [{ ...all[0], id: 2001, text: 'A new one.' }, all[0]];

    window.__writes.length = 0;
    const stop = window.__keepScrolling();
    await window.__scrollUp(120, 52000);
    const row = [...document.querySelectorAll('#list .row')].find((r) => r.getBoundingClientRect().top > 100);
    const y = () => row.getBoundingClientRect().top;
    const list = document.getElementById('list');
    const tall = list.offsetHeight;
    const was = y();
    window.__mockEmit('home://changed', null);
    await frames();
    const early = [...window.__writes];
    const added = { moved: y() - was, grew: list.offsetHeight - tall };
    const filled = [...document.querySelectorAll('#list .row')].at(-1).getBoundingClientRect().bottom >= document.querySelector('main').getBoundingClientRect().bottom;
    stop();
    // Until the list has written, however long that takes on a slow Mac, and then for a second write.
    for (const end = performance.now() + 15000; performance.now() < end && !window.__writes.length; ) await wait(20);
    await wait(500);
    const settled = { moved: y() - was, writes: window.__writes.length };
    return { early, added, filled, settled };
  });
  expect(early, 'written while the scroll went on: height was still waiting when the dictation came').toEqual([]);
  expect(added).toEqual({ moved: 61, grew: 61 });
  expect(filled).toBe(true);
  expect(settled).toEqual({ moved: 61, writes: 1 });
});

// At the end of the list, where the scroll has no room left. Rows that measured shorter: the scroll
// is corrected from where it was before the list got shorter, not from where that left it. Rows
// that measured taller: the list has its new height before the scroll goes further.
for (const [rows, words, sign] of [['shorter', NARROW, -1], ['taller', WIDE, 1]]) test(`history-end-of-the-list-keeps-place, ${rows} rows`, async ({ page }) => {
  await historyScroller(page, words);
  await page.setViewportSize({ width: 1500, height: 600 });
  // The rows in view in each frame, from the jump until the scroll has stopped and is corrected,
  // however long that takes: on a slow Mac it was over 700 ms (#1604).
  const frames = await page.evaluate(async () => {
    const main = document.querySelector('main');
    const view = main.getBoundingClientRect();
    await new Promise((r) => setTimeout(r, 300));
    window.__writes.length = 0;
    main.scrollBy(0, main.scrollHeight);
    const frames = [];
    for (const end = performance.now() + 15000; performance.now() < end && frames.at(-1)?.to === undefined; ) {
      await new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
      const rows = [...document.querySelectorAll('#list .row')].map((r) => [r.dataset.id, r.getBoundingClientRect()]);
      const last = rows.find(([id]) => id === '1')?.[1];
      frames.push({ tail: last ? Math.round(document.getElementById('list').getBoundingClientRect().bottom - last.bottom) : null, at: main.scrollTop, to: window.__writes[0]?.to, ys: Object.fromEntries(rows.filter(([, b]) => b.bottom > view.top && b.top < view.bottom).map(([id, b]) => [id, b.top])) });
    }
    return frames;
  });
  const i = frames.findIndex((f) => f.to !== undefined);
  expect(i).toBeGreaterThan(0);
  const [before, after] = [frames[i - 1], frames[i]];
  expect(before.tail, 'the last row is drawn').not.toBeNull();
  expect(Math.abs(before.tail), 'the list ends with its last row while height waits').toBe(0);
  expect(sign * (after.to - before.at), `the rows above measured ${rows}`).toBeGreaterThan(20);
  const kept = Object.keys(before.ys).filter((id) => id in after.ys);
  expect(kept.length).toBeGreaterThan(3);
  expect(kept.filter((id) => Math.abs(after.ys[id] - before.ys[id]) > 1)).toEqual([]);
});

// Review of PR 1198 (#1191 AC-2): the day labels are cached, but not past midnight. History open
// at 23:58 shows "Today"; at 00:03 a scroll shows the same dictations under "Yesterday".
test('history-day-labels-after-midnight', async ({ page }) => {
  await page.clock.setFixedTime(new Date('2026-11-27T23:58:00+01:00'));
  await page.addInitScript(() => {
    const now = Date.now();
    const all = Array.from({ length: 40 }, (_, i) => ({ id: 40 - i, started_ms: now - (i + 1) * 60000, app: 'Notes', language: 'en', text: `Dictation number ${i}.`, state: 'done', message: null, has_audio: true, sample: false, audio_ms: 4000, heard: '', actions: [] }));
    window.__mockOverrides = { home_page: ({ before }) => (before ? [] : all) };
  });
  await page.setViewportSize({ width: 900, height: 600 });
  await page.goto('home.html#history');
  await expect(page.locator('#list .day').first()).toHaveText('Today');
  await page.clock.setFixedTime(new Date('2026-11-28T00:03:00+01:00'));
  await page.locator('main').evaluate((m) => { m.scrollTop += 200; });
  await expect(page.locator('#list .day').first()).toHaveText('Yesterday');
});

// #1191 AC-5: rows and day headings are placed with a transform, not `top`.
test('history-rows-translate', async ({ page }) => {
  await openLongHistory(page);
  const placed = await page.evaluate(() => [...document.querySelectorAll('#list .row, #list .day')].map((el) => ({ top: el.style.top, transform: el.style.transform })));
  expect(placed.length).toBeGreaterThan(3);
  for (const p of placed) {
    expect(p.top).toBe('');
    expect(p.transform).toMatch(/^translateY\(-?\d+(\.\d+)?px\)$/);
  }
});

// #1333: `count` failed dictations, the newest first, with history off unless told; `__add` fails
// one more.
const failedHistory = (page, count, history = false) => page.addInitScript(({ count, history }) => {
  const now = Date.now();
  const failed = (id) => ({ id, started_ms: now - (count + 1 - id) * 60000, app: 'Notes', language: null, text: null, state: 'failed', message: 'The connection dropped.', has_audio: true, sample: false, audio_ms: 4000, heard: null, actions: [{ id: 'retry', label: 'Retry', key: '⌘R' }, { id: 'delete', label: 'Delete', key: '⌘⌫' }] });
  let all = Array.from({ length: count }, (_, i) => failed(count - i));
  window.__add = () => all.unshift(failed(count + 1));
  const load = ({ before, limit } = {}) => all.filter((i) => !before || i.started_ms < before[0]).slice(0, limit);
  window.__mockOverrides = {
    home_info: { history, dictionary: true },
    [history ? 'home_page' : 'home_failed']: load,
    home_delete: ({ id }) => { all = all.filter((i) => i.id !== id); return null; },
  };
}, { count, history });

// #1333: they load a page at a time as you scroll, as every dictation does with history on: each
// is listed once, and a new one asks for the first page only.
test('history-off-loads-in-pages', async ({ page }) => {
  await failedHistory(page, 120);
  await open(page, 'home.html#history');
  await expect(page.locator('.row[data-id="120"]')).toBeVisible();
  await expect(page.locator('#more')).toHaveText('Scroll for more');
  expect(await invokes(page, 'home_failed')).toEqual([{ before: null, limit: 50 }]);

  const main = page.locator('main');
  await expect.poll(async () => {
    await main.evaluate((m) => { m.scrollTop = m.scrollHeight; });
    return page.locator('.row[data-id="1"]').count();
  }).toBe(1);
  await expect(page.locator('#more')).toHaveText('');
  const asked = await invokes(page, 'home_failed');
  expect(asked.map((a) => a.limit)).toEqual([50, 50, 50]);

  await main.evaluate((m) => { m.scrollTop = 0; });
  await page.evaluate(() => { window.__add(); window.__mockEmit('home://changed', null); });
  await expect(page.locator('.row[data-id="121"]')).toHaveCount(1);
  expect((await invokes(page, 'home_failed')).slice(3)).toEqual([{ before: null, limit: 50 }]);
  // Every dictation once, newest first, from the top to the end.
  const listed = await main.evaluate(async (m) => {
    const ids = [];
    for (let top = 0; top <= m.scrollHeight; top += 300) {
      m.scrollTop = top;
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const rows = [...document.querySelectorAll('#list .row')].sort((a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top);
      for (const r of rows) if (!ids.includes(+r.dataset.id)) ids.push(+r.dataset.id);
      if (new Set(rows.map((r) => r.dataset.id)).size !== rows.length) return 'a dictation listed twice';
    }
    return ids;
  });
  expect(listed).toEqual(Array.from({ length: 121 }, (_, i) => 121 - i));
});

// #1333 (review): deleting rows fires no scroll, so a delete that leaves less than a page loads the
// next one. Without that, the rest stay out of reach once the rows left no longer fill the window.
for (const history of [false, true]) test(`history-${history ? 'on' : 'off'}-delete-loads-the-rest`, async ({ page }) => {
  await failedHistory(page, 52, history);
  await open(page, 'home.html#history');
  await expect(page.locator('#more')).toHaveText('Scroll for more');
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('.row[data-id="52"]')).toHaveClass(/sel/);
  await page.keyboard.press('Meta+Backspace');
  await page.keyboard.press('Enter');
  await expect(page.locator('.row[data-id="52"]')).toHaveCount(0);
  await expect(page.locator('#more')).toHaveText('');
  expect((await invokes(page, history ? 'home_page' : 'home_failed')).length).toBe(2);
});

// #1347 (spec 98, AC-15): with no dictation listed, from the start or once the last one was deleted,
// a new one is listed at once and only once, and the first page is read once for it.
for (const history of [false, true]) for (const count of [0, 1]) test(`history-${history ? 'on' : 'off'}-empty-shows-the-new-one, ${count ? 'after a delete' : 'from the start'}`, async ({ page }) => {
  await failedHistory(page, count, history);
  await open(page, 'home.html#history');
  const rows = page.locator('#list .row');
  if (count) {
    await expect(rows).toHaveCount(1);
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Meta+Backspace');
    await page.keyboard.press('Enter');
    await expect(rows).toHaveCount(0);
  } else {
    await expect(page.locator('#more')).toHaveText(history ? 'No dictations yet.' : 'No dictation is waiting for a retry.');
  }
  const read = history ? 'home_page' : 'home_failed';
  const asked = (await invokes(page, read)).length;

  await page.evaluate(() => { window.__add(); window.__mockEmit('home://changed', null); });
  await expect(page.locator(`.row[data-id="${count + 1}"]`)).toBeVisible();
  await expect(page.locator('#more')).toHaveText('');
  await page.evaluate(() => window.__mockEmit('home://changed', null));
  await expect.poll(async () => (await invokes(page, read)).slice(asked)).toEqual([{ before: null, limit: 50 }, { before: null, limit: 50 }]);
  await expect(rows).toHaveCount(1);
});

// #1347: a search that finds nothing still finds nothing when a dictation ends; once it is
// cleared, the dictation is there.
test('history-search-with-no-match-lists-no-new-one', async ({ page }) => {
  await failedHistory(page, 0, true);
  await open(page, 'home.html#history');
  await expect(page.locator('#more')).toHaveText('No dictations yet.');
  await page.locator('#search').fill('zzz');
  await expect(page.locator('#more')).toHaveText('Nothing matches.');
  const asked = (await invokes(page, 'home_page')).length;
  await page.evaluate(() => { window.__add(); window.__mockEmit('home://changed', null); });
  await expect.poll(async () => (await invokes(page, 'home_page')).length).toBe(asked + 1);
  await page.evaluate(() => new Promise((r) => setTimeout(r, 100)));
  await expect(page.locator('#list .row')).toHaveCount(0);
  await expect(page.locator('#more')).toHaveText('Nothing matches.');
  await page.locator('#search').fill('');
  await expect(page.locator('#list .row')).toHaveCount(1);
});

// #1347: of two reads for two changes, the first with nothing yet and the second with the
// dictation, the second one's row is listed. And a read that still has the row the user deletes
// meanwhile does not bring it back.
test('history-new-one-after-an-empty-read', async ({ page }) => {
  await failedHistory(page, 0, true);
  await open(page, 'home.html#history');
  await expect(page.locator('#more')).toHaveText('No dictations yet.');
  await page.evaluate(() => {
    const load = window.__mockOverrides.home_page;
    window.__held = [];
    window.__mockOverrides.home_page = (args) => { const read = load(args); return new Promise((done) => window.__held.push(() => done(read))); };
    window.__mockEmit('home://changed', null);
    window.__add();
    window.__mockEmit('home://changed', null);
  });
  await expect.poll(() => page.evaluate(() => window.__held.length)).toBe(2);
  await page.evaluate(async () => { for (const done of window.__held) { done(); await new Promise((r) => setTimeout(r, 50)); } });
  await expect(page.locator('#list .row')).toHaveCount(1);
  await expect(page.locator('#more')).toHaveText('');
});
test('history-deleted-one-stays-away', async ({ page }) => {
  await failedHistory(page, 1, true);
  await open(page, 'home.html#history');
  await expect(page.locator('#list .row')).toHaveCount(1);
  await page.evaluate(() => {
    const load = window.__mockOverrides.home_page;
    window.__mockOverrides.home_page = (args) => {
      const read = load(args);
      window.__mockOverrides.home_page = load;
      return new Promise((done) => { window.__release = () => done(read); });
    };
    window.__mockEmit('home://changed', null);
  });
  await expect.poll(() => page.evaluate(() => typeof window.__release)).toBe('function');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Meta+Backspace');
  await page.keyboard.press('Enter');
  await expect(page.locator('#list .row')).toHaveCount(0);
  // One that ends meanwhile is listed, alone.
  await page.evaluate(async () => { window.__add(); window.__release(); await new Promise((r) => setTimeout(r, 100)); });
  await expect(page.locator('.row[data-id="2"]')).toBeVisible();
  await expect(page.locator('#list .row')).toHaveCount(1);
});

// #1347: a dictation that ends while the first page is still being read is listed, once, whether
// that page was read before it or after it.
for (const has of [false, true]) test(`history-new-one-while-the-first-page-loads, ${has ? 'which has it' : 'which misses it'}`, async ({ page }) => {
  await failedHistory(page, 0, true);
  await page.addInitScript((has) => {
    const load = window.__mockOverrides.home_page;
    let first = true;
    window.__mockOverrides.home_page = (args) => {
      if (!first) return load(args);
      first = false;
      const read = has ? null : load(args);
      return new Promise((done) => { window.__release = () => done(read ?? load(args)); });
    };
  }, has);
  await open(page, 'home.html#history');
  await expect.poll(() => page.evaluate(() => typeof window.__release)).toBe('function');
  await page.evaluate(() => { window.__add(); window.__mockEmit('home://changed', null); });
  await expect(page.locator('.row[data-id="1"]')).toBeVisible();
  await page.evaluate(async () => { window.__release(); await new Promise((r) => setTimeout(r, 100)); });
  await expect(page.locator('#list .row')).toHaveCount(1);
  await expect(page.locator('#more')).toHaveText('');
  // The list still loads after it.
  await page.locator('#search').fill('zzz');
  await expect(page.locator('#more')).toHaveText('Nothing matches.');
});

// #1455: a search typed while a page is still being read is read once that read ends or fails, from
// its start. One read at a time: they share the history's lock with the dictations being stored, so
// of several searches typed meanwhile only the last is read.
for (const [next, fails] of [[false, false], [true, false], [false, true]]) test(`history-search-during-a-slow-read, the ${next ? 'next' : 'first'} page, which ${fails ? 'fails' : 'ends'}`, async ({ page }) => {
  await failedHistory(page, 120, true);
  await page.addInitScript(({ next, fails }) => {
    const load = window.__mockOverrides.home_page;
    window.__held = {};
    const hold = (name, read, fails) => new Promise((done, fail) => { window.__held[name] = () => (fails ? fail('The history could not be read.') : done(read)); });
    window.__mockOverrides.home_page = (args) => (!!args.before === next ? hold('page', load(args), fails) : load(args));
    window.__mockOverrides.home_search = (args) => hold('search', load(args).slice(0, 3));
  }, { next, fails });
  const held = (name) => expect.poll(() => page.evaluate((name) => typeof window.__held[name], name)).toBe('function');
  // The list's end is near: this asks for the next page, unless one is being read.
  const nearEnd = () => page.locator('main').evaluate(async (m) => { m.scrollTop = m.scrollHeight; m.dispatchEvent(new Event('scroll')); await new Promise((r) => setTimeout(r, 100)); });
  await open(page, 'home.html#history');
  if (next) {
    await expect(page.locator('.row[data-id="120"]')).toBeVisible();
    await nearEnd();
  }
  await held('page');
  for (const words of ['drop', 'dropped']) {
    await page.locator('#search').fill(words);
    await page.evaluate(() => new Promise((r) => setTimeout(r, 200)));
  }
  await nearEnd();
  expect(await invokes(page, 'home_search'), 'one read at a time').toEqual([]);
  await page.evaluate(() => window.__held.page());
  await held('search');
  await nearEnd();
  await page.evaluate(() => window.__held.search());
  await expect(page.locator('#list .row')).toHaveCount(3);
  await expect(page.locator('#more')).toHaveText('');
  expect(await invokes(page, 'home_search')).toEqual([{ query: 'dropped', before: null, limit: 50 }]);
});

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

// No audio is served to the pages here: a stand-in element plays silently from wherever it is
// told. It never loads its source either: WebKit would try to fetch `hyperme-audio://`, fail, and
// stop the player, which moved the focus while an image was taken (#1050, run 50281393633).
function silentAudio(page) {
  return page.addInitScript(() => {
    const P = HTMLMediaElement.prototype;
    Object.defineProperty(P, 'src', { get() { return this.__src ?? ''; }, set(v) { this.__src = v; } });
    P.load = function () {};
    Object.defineProperty(P, 'paused', { get() { return !this.__on; } });
    P.play = function () { this.__on = true; this.dispatchEvent(new Event('play')); return Promise.resolve(); };
    P.pause = function () { this.__on = false; this.dispatchEvent(new Event('pause')); };
  });
}

// #1050 (owner, 17 December 2026): the correction box fits its text, from a minimum of 4 lines
// up to a maximum of 10, then scrolls; the user can still make it taller or shorter by hand.
test('history-correct-fits-text', async ({ page }) => {
  const short = 'Send the weekly update to the team before lunch.';
  const sentence = 'Mention that the release moved to Thursday, that the design review is done, and ask who can take the support rotation next week. ';
  await page.addInitScript(([short, longText]) => {
    const actions = [{ id: 'details', label: 'Details', key: 'Space' }, { id: 'correct', label: 'Correct for ground truth', key: '⌘E' }];
    const item = (id, minutes, text) => ({ id, started_ms: Date.now() - minutes * 60000, app: 'Mail', language: 'en', text, state: 'done', message: null, has_audio: true, sample: false, audio_ms: 12000, heard: text, actions });
    window.__mockOverrides = { home_page: () => [item(2, 5, longText), item(1, 12, short)] };
  }, [short, sentence.repeat(12).trim()]);
  await silentAudio(page);
  await open(page, 'home.html#history');
  const sheet = page.locator('#details');
  const editor = sheet.locator('textarea');
  const correct = async (id) => {
    const row = page.locator(`.row[data-id="${id}"]`);
    await row.hover();
    await row.locator('button[aria-label="Correct for ground truth"]').click();
    await expect(editor).toBeFocused();
  };
  // The text opens selected (spec 267, R-4): typing goes after it once the caret is at its end.
  // Heights in lines of the box's own type, its padding and border left out.
  const lines = () => editor.evaluate((t) => {
    const s = getComputedStyle(t);
    const inner = t.clientHeight - parseFloat(s.paddingTop) - parseFloat(s.paddingBottom);
    return { lines: Math.round((inner / parseFloat(s.lineHeight)) * 10) / 10, scrolls: t.scrollHeight > t.clientHeight + 1 };
  });

  // AC-2: a dictation longer than 10 lines opens at the maximum, 10 lines, and scrolls. The image
  // is taken first, opened by keys (↓, ⌘E) as history-correct's is, with the text selected.
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Meta+e');
  await expect(editor).toBeFocused();
  expect(await editor.evaluate((t) => t.selectionStart === 0 && t.selectionEnd === t.value.length)).toBe(true);
  expect(await lines()).toEqual({ lines: 10, scrolls: true });
  // What scrolls passes under the pinned footer, which covers it (history-correct-buttons-in-view
  // proves the footer is on top): each is checked on its own.
  expect(await layoutProblems(page, '#details > :not(.buttons)')).toEqual([]);
  expect(await layoutProblems(page, '#details > .buttons')).toEqual([]);
  // Focus that falls to the page goes back to the box it left, its text still selected, not to the
  // sheet's first control: WebKit dropped it to the page while the image was taken on a loaded
  // runner, and the sheet sent it to Play (#1050, run 50314261344).
  await editor.evaluate((t) => t.blur());
  await expect(editor).toBeFocused();
  expect(await editor.evaluate((t) => t.selectionStart === 0 && t.selectionEnd === t.value.length)).toBe(true);
  // The image is of the sheet alone: where the page behind it settles after ↓ and ⌘E depends on
  // timing (0, 32 or 64 px down; setting it was undone on CI's runner), and history-correct's image
  // already shows that page.
  await expect(page.locator('.sheet')).toHaveScreenshot('history-correct-long.png');
  // The image is of that state: nothing moved the focus or the selection while it was taken.
  await expect(editor).toBeFocused();
  expect(await editor.evaluate((t) => t.selectionStart === 0 && t.selectionEnd === t.value.length)).toBe(true);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);

  // AC-1: a one-line dictation opens at the minimum, 4 lines, with nothing to scroll.
  await correct(1);
  expect(await lines()).toEqual({ lines: 4, scrolls: false });
  // AC-3: the box grows with what is typed, line by line, and shrinks back, never under 4.
  await editor.fill(`${short}\n2\n3\n4\n5\n6`);
  expect(await lines()).toEqual({ lines: 6, scrolls: false });
  await editor.fill(short);
  expect(await lines()).toEqual({ lines: 4, scrolls: false });
  // Esc ends the edit, a second Esc closes the details.
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);

  // AC-2, typing: a box at the maximum stays there.
  await correct(2);
  expect(await lines()).toEqual({ lines: 10, scrolls: true });
  await editor.evaluate((t) => t.setSelectionRange(t.value.length, t.value.length));
  await page.keyboard.type(' More.');
  expect(await lines()).toEqual({ lines: 10, scrolls: true });
  // Fitting never moves the sheet: scrolled to its end, a key keeps it there (review of #1066).
  const sheetScroll = () => page.locator('.sheet').evaluate((s) => s.scrollTop);
  await page.locator('.sheet').evaluate((s) => { s.scrollTop = s.scrollHeight; });
  const scrolled = await sheetScroll();
  expect(scrolled).toBeGreaterThan(0);
  await page.keyboard.type(' Again.');
  expect(await sheetScroll()).toBe(scrolled);

  // AC-4: a box made taller by hand keeps that height while the user types. The box offers its
  // handle, and the sheet goes back to its top first, so the box's corner is not under the pinned
  // footer and is the box's own.
  expect(await editor.evaluate((t) => getComputedStyle(t).resize)).toBe('vertical');
  await page.locator('.sheet').evaluate((s) => { s.scrollTop = 0; });
  const box = await editor.boundingBox();
  expect(await editor.evaluate((t, [x, y]) => document.elementFromPoint(x, y) === t, [box.x + box.width - 3, box.y + box.height - 3])).toBe(true);
  if (process.platform === 'darwin') {
    // The real handle, on the Mac's WebKit, the app's own (also run on every pull request by
    // pages-look.yml's `npm test` on macos-26).
    await page.mouse.move(box.x + box.width - 3, box.y + box.height - 3);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width - 3, box.y + box.height + 60, { steps: 5 });
    await page.mouse.up();
  } else {
    // Linux's headless WebKit never moved the handle under a mouse drag (the box stayed at its
    // 178 px on four CI runs, with the corner the box's own): what the handle does, an inline
    // height on the box, is set here instead, and the rest of the check is the same.
    await editor.evaluate((t, h) => { t.style.height = `${h}px`; }, box.height + 60);
  }
  const dragged = (await editor.boundingBox()).height;
  expect(dragged).toBeGreaterThan(box.height + 40);
  await editor.evaluate((t) => t.setSelectionRange(t.value.length, t.value.length));
  await page.keyboard.type(' And one more line.');
  expect((await editor.boundingBox()).height).toBe(dragged);
});

// #1050 (owner, 18 December 2026, "Botones fijos abajo"): Save and Cancel are a footer pinned to
// the bottom of the details sheet, in view whatever the box's size: at 900×600, with a 10-line
// box and "What was heard" shown, and with the sheet scrolled either way.
test('history-correct-buttons-in-view', async ({ page }) => {
  const sentence = 'Mention that the release moved to Thursday, that the design review is done, and ask who can take the support rotation next week. ';
  await page.addInitScript((longText) => {
    const actions = [{ id: 'details', label: 'Details', key: 'Space' }, { id: 'correct', label: 'Correct for ground truth', key: '⌘E' }, { id: 'undo-edit', label: 'Undo AI edit', key: '' }];
    const item = { id: 2, started_ms: Date.now() - 5 * 60000, app: 'Mail', language: 'en', text: longText, state: 'done', message: null, has_audio: true, sample: false, audio_ms: 12000, heard: `um ${longText.toLowerCase()}`, actions };
    window.__mockOverrides = { home_page: () => [item] };
  }, sentence.repeat(12).trim());
  await open(page, 'home.html#history');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Meta+e');
  const sheet = page.locator('#details');
  await expect(sheet.locator('textarea')).toBeFocused();
  await expect(sheet.getByText('What was heard')).toBeVisible();
  // In view, and the button itself is what a click at its middle reaches.
  const inView = (name) => sheet.getByRole('button', { name, exact: true }).evaluate((b) => {
    const r = b.getBoundingClientRect();
    const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return r.bottom <= innerHeight && r.top >= 0 && !!top && b.contains(top);
  });
  for (const end of ['top', 'bottom']) {
    await page.locator('.sheet').evaluate((s, end) => { s.scrollTop = end === 'top' ? 0 : s.scrollHeight; }, end);
    expect(await inView('Cancel'), `Cancel with the sheet at its ${end}`).toBe(true);
    expect(await inView('Save as ground truth'), `Save with the sheet at its ${end}`).toBe(true);
  }
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
});

// #370, AC-2: while the text is in the editor, the audio bar works by mouse and by keys that never
// type (⌥⌘← ⌥⌘→ 5 s back/forward), and the edit, caret and selection stay.
test('history-correct-audio', async ({ page }) => {
  await silentAudio(page);
  await open(page, 'home.html#history');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Meta+e');
  const sheet = page.locator('#details');
  const editor = sheet.locator('textarea');
  const play = sheet.locator('.player button');
  const clock = sheet.locator('.clock');
  await expect(sheet.locator('.player')).toBeVisible();
  await expect(sheet.locator('.hint', { hasText: '⌥⌘←' })).not.toContainText('Space');
  await editor.fill('Send the weekly update to the team before lunch, please.');
  await editor.evaluate((t) => t.setSelectionRange(9, 15));
  const kept = async () => {
    await expect(editor).toBeFocused();
    await expect(editor).toHaveValue('Send the weekly update to the team before lunch, please.');
    expect(await editor.evaluate((t) => [t.selectionStart, t.selectionEnd])).toEqual([9, 15]);
  };

  // A step starts the audio.
  await page.keyboard.press('Alt+Meta+ArrowRight');
  await expect(play).toHaveAttribute('aria-label', 'Pause');
  await kept();
  await expect(clock).toHaveText('0:05 / 0:12');
  await page.keyboard.press('Alt+Meta+ArrowRight');
  await expect(clock).toHaveText('0:10 / 0:12');
  await page.keyboard.press('Alt+Meta+ArrowLeft');
  await expect(clock).toHaveText('0:05 / 0:12');
  await kept();

  // The mouse: the play button and a click on the bar leave the editor as it was.
  await play.click();
  await expect(play).toHaveAttribute('aria-label', 'Play');
  await kept();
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

// #1493, AC-10: in the details Space plays and pauses while the player has the focus, on its button and
// on its bar. ⌥Space, the quick panel's own shortcut, never does, should it reach the page.
test('history-player-space', async ({ page }) => {
  await silentAudio(page);
  await open(page, 'home.html#history');
  await page.locator('.row[data-id="4"] time').click();
  const sheet = page.locator('#details');
  const play = sheet.locator('.player button');
  const bar = sheet.locator('input[type="range"]');
  await expect(play).toHaveAttribute('aria-label', 'Play');
  for (const at of [play, bar]) {
    await at.focus();
    await page.keyboard.press('Space');
    await expect(play).toHaveAttribute('aria-label', 'Pause');
    await expect(at).toBeFocused();
    await page.keyboard.press('Space');
    await expect(play).toHaveAttribute('aria-label', 'Play');
    await page.keyboard.press('Alt+Space');
    await expect(play).toHaveAttribute('aria-label', 'Play');
  }
  await page.locator('.sheet').evaluate((s) => {
    s.tabIndex = -1;
    s.focus();
  });
  await page.keyboard.press('Alt+Space');
  await expect(play).toHaveAttribute('aria-label', 'Play');
  await expect(sheet).toBeVisible();
});

// #374, AC-1: with Settings (⌘,) over the details, ⌥⌘← ⌥⌘→ never reach the details'
// player. Also holds the case AC-2 names (Settings drawn on top, Esc closes it first), which page
// order already gave; `controls-sheet-order` is the case that tells the fix apart.
test('history-details-under-settings', async ({ page }) => {
  await page.addInitScript(() => {
    const P = HTMLMediaElement.prototype;
    Object.defineProperty(P, 'src', { get() { return this.__src ?? ''; }, set(v) { this.__src = v; } });
    P.load = function () {};
    Object.defineProperty(P, 'paused', { get() { return !this.__on; } });
    P.play = function () { this.__on = true; this.dispatchEvent(new Event('play')); return Promise.resolve(); };
    P.pause = function () { this.__on = false; this.dispatchEvent(new Event('pause')); };
  });
  await open(page, 'home.html#history');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Meta+e');
  const sheet = page.locator('#details');
  const play = sheet.locator('.player button');
  const clock = sheet.locator('.clock');
  await expect(play).toHaveAttribute('aria-label', 'Play');
  await page.keyboard.press('Meta+,');
  const settings = page.getByRole('dialog', { name: 'Settings' });
  await expect(page.locator('.settings')).toBeVisible();
  // AC-1: the player's keys stay with Settings.
  await page.keyboard.press('Alt+Meta+ArrowRight');
  await page.keyboard.press('Alt+Meta+ArrowRight');
  await expect(play).toHaveAttribute('aria-label', 'Play');
  await expect(clock).toHaveText('0:00 / 0:12');
  // AC-2: Settings is drawn on top, and Esc closes it, not the details under it.
  expect(await settings.evaluate((top) => {
    const box = top.getBoundingClientRect();
    return top.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2));
  })).toBe(true);
  await page.keyboard.press('Escape');
  await expect(page.locator('.settings')).toHaveCount(0);
  await expect(sheet).toBeVisible();
  // With Settings gone the keys reach the player again.
  await page.keyboard.press('Alt+Meta+ArrowRight');
  await expect(play).toHaveAttribute('aria-label', 'Pause');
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

// #375, AC-1: Home tells Rust whenever its correction becomes changed or unchanged, so Quit with
// nothing changed ends at once without asking the page.
test('history-correct-quit-tells-rust', async ({ page }) => {
  const told = () => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'home_draft_changed').map((c) => c.args.changed));
  const editor = await startCorrect(page);
  await expect.poll(told).toEqual([false, true]);
  await editor.fill('Send the weekly update to the team before lunch.');
  await expect.poll(told).toEqual([false, true, false]);
});

// #375, AC-2 to AC-5 (owner, 7 December 2026): Quit with a changed correction asks "Save your
// correction before quitting?" on top, from any section. Cancel and Esc keep the editor; Discard
// quits; Save saves as the Save button does, then quits.
test('history-correct-quit', async ({ page }) => {
  const quits = () => page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length);
  const quit = () => page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  const ask = page.locator('#quit');
  const editor = await startCorrect(page);
  // AC-2: from another section, with Settings open, the question comes back to History on top.
  await page.keyboard.press('Meta+1');
  await page.keyboard.press('Meta+,');
  // #648: Settings is open and holds the focus before the quit comes, as when a person quits.
  // Quitting while its code was still loading let its style sheet land after Save had the focus,
  // and WebKit then dropped the focus to the page now and then.
  await expect(page.locator('.settings')).toBeFocused();
  await quit();
  await expect(ask).toBeVisible();
  await expect(ask.locator('h2')).toHaveText('Save your correction before quitting?');
  expect(await page.evaluate(() => location.hash)).toBe('#history');
  await expect(page.locator('.settings')).toHaveCount(0);
  await expect(page.locator('.sheet.alert')).toHaveCount(1);
  await expect(ask.getByRole('button', { name: 'Save' })).toBeFocused();
  expect(await layoutProblems(page, '.sheet.alert')).toEqual([]);
  // AC-5: Esc and Cancel keep the editor as it was.
  await page.keyboard.press('Escape');
  await expect(ask).toHaveCount(0);
  await expect(editor).toHaveValue('Send the weekly update to everyone.');
  await expect(editor).toBeFocused();
  await quit();
  await ask.getByRole('button', { name: 'Cancel' }).click();
  await expect(ask).toHaveCount(0);
  await expect(editor).toBeFocused();
  // AC-2: another question steps aside for it.
  await editor.press('Escape');
  await expect(page.locator('#discard')).toBeVisible();
  await quit();
  await expect(ask).toBeVisible();
  await expect(page.locator('.sheet.alert')).toHaveCount(1);
  // AC-3: the first save asks the one-time agreement; Not now cancels the quit.
  await ask.getByRole('button', { name: 'Save' }).click();
  await expect(page.locator('#agree')).toBeVisible();
  await page.locator('#agree').getByRole('button', { name: 'Not now' }).click();
  await expect(editor).toHaveValue('Send the weekly update to everyone.');
  expect(await quits()).toBe(0);
  // Save again, then Keep ground truth: saved as the Save button saves, then HyperMe quits.
  await quit();
  await ask.getByRole('button', { name: 'Save' }).click();
  await page.locator('#agree').getByRole('button', { name: 'Keep ground truth' }).click();
  await expect(page.locator('#details')).toHaveCount(0);
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'home_correct').at(-1).args.text)).toBe('Send the weekly update to everyone.');
  expect(await quits()).toBe(1);
});

// #375, AC-3: an empty box asks "Save as no text?" before the save that quits; Cancel there
// keeps HyperMe running. A failed save cancels the quit with its message.
test('history-correct-quit-no-text', async ({ page }) => {
  await page.addInitScript(() => {
    let fail = true;
    window.__mockOverrides = {
      home_correct: ({ text }) => {
        if (fail) { fail = false; throw 'Could not save it as ground truth. Your text is still here.'; }
        return { outcome: 'saved', text: text.trim(), changed: true };
      },
    };
  });
  const quits = () => page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length);
  const saved = () => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'home_correct').length);
  const quit = () => page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  const ask = page.locator('#quit');
  const editor = await startCorrect(page, '  ');
  await quit();
  await ask.getByRole('button', { name: 'Save' }).click();
  await expect(page.locator('#no-text')).toBeVisible();
  await page.locator('#no-text').getByRole('button', { name: 'Cancel' }).click();
  await expect(editor).toBeFocused();
  expect(await saved()).toBe(0);
  // The save fails: its message shows, the edit stays, nothing quits.
  await quit();
  await ask.getByRole('button', { name: 'Save' }).click();
  await page.locator('#no-text').getByRole('button', { name: 'Save as no text' }).click();
  await expect(page.locator('#correct-error')).toHaveText('Could not save it as ground truth. Your text is still here.');
  await expect(editor).toHaveValue('  ');
  expect(await quits()).toBe(0);
  // A later save that works does not quit either.
  await editor.press('Meta+Enter');
  await page.locator('#no-text').getByRole('button', { name: 'Save as no text' }).click();
  await expect(page.locator('#details')).toHaveCount(0);
  expect(await quits()).toBe(0);
});

// #375, AC-4: Discard quits without saving.
test('history-correct-quit-discard', async ({ page }) => {
  await startCorrect(page);
  await page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  await page.locator('#quit').getByRole('button', { name: 'Discard' }).click();
  await expect.poll(() => page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length)).toBe(1);
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('home_correct');
});

// #662, AC-1: Tab and Shift+Tab stay inside the sheet on top; with a question over the details,
// only the question holds them. AC-2: focus that falls to the page goes back into the sheet on
// top, to the control that had it. Esc and Enter keep working in the questions.
test('sheet-focus-stays-on-top', async ({ page }) => {
  const editor = await startCorrect(page);
  const details = page.locator('[role="dialog"][aria-label="Dictation details"]');
  const holds = (sheet) => sheet.evaluate((s) => s.contains(document.activeElement));
  const tabs = async (sheet, key, times) => {
    for (let i = 0; i < times; i++) {
      await page.keyboard.press(key);
      expect(await holds(sheet), `${key} ${i + 1} left the sheet for ${await page.evaluate(() => document.activeElement?.outerHTML.slice(0, 60))}`).toBe(true);
    }
  };
  // AC-1: the details alone.
  await tabs(details, 'Tab', 12);
  await tabs(details, 'Shift+Tab', 12);
  // AC-2: in the details alone.
  await details.getByRole('button', { name: 'Cancel' }).focus();
  await page.evaluate(() => document.activeElement.blur());
  await expect(details.getByRole('button', { name: 'Cancel' })).toBeFocused();

  // A question over the details: only it holds the focus.
  await editor.focus();
  await page.keyboard.press('Escape');
  const discard = page.locator('[role="dialog"][aria-label="Discard correction"]');
  await expect(discard.getByRole('button', { name: 'Keep editing' })).toBeFocused();
  await tabs(discard, 'Tab', 5);
  await tabs(discard, 'Shift+Tab', 5);
  await discard.getByRole('button', { name: 'Keep editing' }).focus();
  await page.evaluate(() => document.activeElement.blur());
  await expect(discard.getByRole('button', { name: 'Keep editing' })).toBeFocused();
  // Esc still answers the question on top only.
  await page.keyboard.press('Escape');
  await expect(discard).toHaveCount(0);
  await expect(editor).toBeFocused();
  await tabs(details, 'Tab', 3);

  // The quit question: Save is its default; focus that falls goes back to it, and Enter saves.
  await page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  const quit = page.locator('[role="dialog"][aria-label="Save before quitting"]');
  const save = quit.getByRole('button', { name: 'Save' });
  await expect(save).toBeFocused();
  await tabs(quit, 'Shift+Tab', 4);
  await tabs(quit, 'Tab', 4);
  await save.focus();
  await page.evaluate(() => document.activeElement.blur());
  await expect(save).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('#agree')).toBeVisible();
  await expect(page.locator('#agree').getByRole('button', { name: 'Keep ground truth' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('#agree')).toHaveCount(0);
  await expect(editor).toBeFocused();
});

// #662, AC-1: Tab now reaches Settings' buttons over History. ↵ and Space on them belong to
// Settings: they never paste the selected dictation or open its details under Settings.
test('sheet-focus-settings-over-history', async ({ page }) => {
  await open(page, 'home.html#history');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Meta+,');
  const settings = page.locator('[role="dialog"][aria-label="Settings"]');
  const close = settings.getByRole('button', { name: 'Close settings' });
  await expect(page.locator('.settings')).toBeFocused();
  for (let i = 0; i < 80 && !(await close.evaluate((b) => b === document.activeElement)); i++) {
    await page.keyboard.press('Tab');
    expect(await settings.evaluate((s) => s.contains(document.activeElement))).toBe(true);
  }
  await expect(close).toBeFocused();
  await page.keyboard.press('Space');
  await expect(settings).toHaveCount(0);
  await expect(page.locator('#details')).toHaveCount(0);
  await page.keyboard.press('Meta+,');
  await expect(page.locator('.settings')).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await close.focus();
  await page.keyboard.press('Enter');
  await expect(settings).toHaveCount(0);
  await expect(page.locator('#details')).toHaveCount(0);
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('home_paste');
});

// #375, AC-7 (owner, 7 December 2026: "Restart asks"): Settings' Restart and the restart after an
// installed update ask the same question in its own words; Discard then restarts.
test('history-correct-restart', async ({ page }) => {
  await startCorrect(page);
  const ask = page.locator('#quit');
  await page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  await expect(ask.locator('h2')).toHaveText('Save your correction before quitting?');
  // A restart that comes while the question is open: its words follow what Discard will do.
  await page.evaluate(() => window.__mockEmit('home://quit', 'restart'));
  await expect(ask.locator('h2')).toHaveText('Save your correction before restarting?');
  await ask.getByRole('button', { name: 'Discard' }).click();
  await expect.poll(() => page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length)).toBe(1);
});

// #375, AC-10: Rust's "changed" can lag behind the page (a save just finished). A quit that finds
// nothing changed ends at once, and no question shows later, unasked.
test('history-correct-quit-unchanged', async ({ page }) => {
  const quits = () => page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length);
  await open(page, 'home.html#history');
  await page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  await expect.poll(quits).toBe(1);
  await expect(page.locator('#quit')).toHaveCount(0);
  const editor = await startCorrect(page);
  await expect(editor).toBeFocused();
  await expect(page.locator('#quit')).toHaveCount(0);
});

// #375, AC-10: the kept correction's dictation was deleted while the quit brought History back:
// nothing is left to save, so HyperMe ends without asking.
test('history-correct-quit-gone', async ({ page }) => {
  await startCorrect(page);
  await page.keyboard.press('Meta+1');
  await page.evaluate(() => {
    const page = window.__fixtureHomePage.filter((i) => i.id !== 3);
    window.__mockOverrides = { home_page: page, home_item: () => null };
    window.__mockEmit('home://quit', 'quit');
  });
  await expect.poll(() => page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length)).toBe(1);
  await expect(page.locator('#quit')).toHaveCount(0);
});

// #375, AC-10: a ⌘↵ save still on its way when a quit comes from another section: History comes
// back, the save then finishes, and HyperMe ends once, with no question left showing.
test('history-correct-quit-save-lands', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      home_correct: ({ text }) => new Promise((resolve) => (window.__saveLands = () => resolve({ outcome: 'saved', text, changed: true }))),
    };
  });
  const quits = () => page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length);
  const editor = await startCorrect(page);
  await editor.press('Meta+Enter');
  await expect.poll(() => page.evaluate(() => typeof window.__saveLands)).toBe('function');
  await page.keyboard.press('Meta+1');
  await page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  await expect(page.locator('#details')).toBeVisible();
  await page.evaluate(() => window.__saveLands());
  await expect.poll(quits).toBe(1);
  await expect(page.locator('#quit')).toHaveCount(0);
  await page.waitForTimeout(200);
  expect(await quits()).toBe(1);
});

// #375, AC-3 and AC-10: a quit that comes while a ⌘↵ save is on its way (here from another
// section, so the save outlives the History page that started it) asks nothing: the save ends
// the quit once when it lands, and leaves no quit behind for the next save. A save that fails
// instead cancels nothing silently: the question asks.
test('history-correct-quit-save-pending', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      home_correct: ({ text }) =>
        new Promise((resolve, reject) => {
          window.__saveLands = () => resolve({ outcome: 'saved', text, changed: true });
          window.__saveFails = () => reject('Could not save it as ground truth. Your text is still here.');
        }),
    };
  });
  const quits = () => page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length);
  const ask = page.locator('#quit');
  let editor = await startCorrect(page);
  await editor.press('Meta+Enter');
  await expect.poll(() => page.evaluate(() => typeof window.__saveLands)).toBe('function');
  await page.keyboard.press('Meta+1');
  await page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  await expect(page.locator('#details')).toBeVisible();
  await page.waitForTimeout(200);
  await expect(ask).toHaveCount(0);
  await page.evaluate(() => window.__saveLands());
  await expect.poll(quits).toBe(1);
  await page.waitForTimeout(200);
  expect(await quits()).toBe(1);
  // The next save, asked by nobody to quit, does not quit.
  await page.keyboard.press('Meta+e');
  editor = page.locator('#details textarea');
  await editor.fill('Send the weekly update to the whole team.');
  await editor.press('Meta+Enter');
  await page.evaluate(() => window.__saveLands());
  await expect(page.locator('#details')).toHaveCount(0);
  await page.waitForTimeout(200);
  expect(await quits()).toBe(1);
  // A save that fails while a quit waits: the question asks, and nothing quits.
  await page.keyboard.press('Meta+e');
  await editor.fill('Send the weekly update to the team.');
  await editor.press('Meta+Enter');
  await page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  // #634, AC-2: the question waits for the save's answer, and asks only once it failed.
  await page.waitForTimeout(200);
  await expect(ask).toHaveCount(0);
  await page.evaluate(() => window.__saveFails());
  await expect(ask).toBeVisible();
  expect(await quits()).toBe(1);
});

// #375, AC-3 and AC-10: Save pressed in the question, then Quit again while that save is on its
// way: the question does not come back, and HyperMe ends exactly once when the save lands.
test('history-correct-quit-save-twice', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      home_correct: ({ text }) => new Promise((resolve) => (window.__saveLands = () => resolve({ outcome: 'saved', text, changed: true }))),
    };
  });
  const quits = () => page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length);
  const ask = page.locator('#quit');
  await startCorrect(page);
  await page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  await ask.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => page.evaluate(() => typeof window.__saveLands)).toBe('function');
  await page.evaluate(() => window.__mockEmit('home://quit', 'quit'));
  await page.waitForTimeout(200);
  await expect(ask).toHaveCount(0);
  await page.evaluate(() => window.__saveLands());
  await expect.poll(quits).toBe(1);
  await page.waitForTimeout(200);
  expect(await quits()).toBe(1);
});

// #375, AC-2: the kept dictation cannot be read while a quit waits (and is not in the list
// shown): a failed read is not a deleted dictation, so the correction is kept and the question
// still asks; nothing quits unasked.
test('history-correct-quit-read-fails', async ({ page }) => {
  await startCorrect(page);
  await page.keyboard.press('Meta+1');
  await page.evaluate(() => {
    const page = window.__fixtureHomePage.filter((i) => i.id !== 3);
    window.__mockOverrides = { home_page: page, home_item: () => { throw 'The history could not be read.'; } };
    window.__mockEmit('home://quit', 'quit');
  });
  await expect(page.locator('#quit')).toBeVisible();
  expect(await page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_quit').length)).toBe(0);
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
      // The save answers only when the test lets it, so the second press always lands while the
      // first save runs, however slow the machine (#912: a 300 ms timer raced it on a runner).
      home_correct: ({ text }) => new Promise((done) => {
        window.__finishSave = () => done({ outcome: 'saved', text, changed: true });
      }),
    };
  });
  const editor = await startCorrect(page);
  await editor.press('Meta+Enter');
  await expect(editor).toBeVisible();
  await editor.press('Meta+Enter');
  await page.evaluate(() => window.__finishSave());
  await expect(page.locator('#details')).toHaveCount(0);
  expect(await page.evaluate(() => window.__mockCalls.filter((c) => c === 'home_correct').length)).toBe(1);
});

// Spec 267, AC-12 (owner, 7 December 2026): saving an empty box asks "Save as no text?" first.
// Cancel saves nothing and keeps the editor; Save as no text saves the empty correction.
test('history-correct-no-text', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = { home_correct: ({ text }) => ({ outcome: 'saved', text: text.trim(), changed: true }) };
  });
  const editor = await startCorrect(page, '  \n ');
  const ask = page.locator('#no-text');
  const saved = () => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'home_correct').map((c) => c.args.text));
  await editor.press('Meta+Enter');
  await expect(ask).toBeVisible();
  await expect(ask.locator('h2')).toHaveText('Save as no text?');
  expect(await layoutProblems(page, '.sheet.alert')).toEqual([]);
  await ask.getByRole('button', { name: 'Cancel' }).click();
  await expect(ask).toHaveCount(0);
  await expect(editor).toBeFocused();
  await expect(editor).toHaveValue('  \n ');
  expect(await saved()).toEqual([]);
  // Esc is Cancel too.
  await editor.press('Meta+Enter');
  await expect(ask).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(ask).toHaveCount(0);
  await expect(page.locator('#details')).toBeVisible();
  expect(await saved()).toEqual([]);
  await editor.press('Meta+Enter');
  await ask.getByRole('button', { name: 'Save as no text' }).click();
  await expect(page.locator('#details')).toHaveCount(0);
  expect(await saved()).toEqual(['  \n ']);
  await expect(page.locator('.row[data-id="3"] .say')).toHaveText('Saved as ground truth: nothing should have been typed');
});

// Spec 267, AC-12: a save with text never asks.
test('history-correct-text-never-asks', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = { home_correct: ({ text }) => ({ outcome: 'saved', text: text.trim(), changed: true }) };
  });
  const editor = await startCorrect(page);
  await editor.press('Meta+Enter');
  await expect(page.locator('#details')).toHaveCount(0);
  await expect(page.locator('#no-text')).toHaveCount(0);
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
  // #1098: Delete comes after other items, so it keeps its separator and the gap above it.
  const del = menu.getByRole('menuitem', { name: 'Delete' });
  expect(await del.evaluate((el) => getComputedStyle(el, '::before').borderTopStyle)).toBe('solid');
  expect(await del.evaluate((el) => parseFloat(getComputedStyle(el).marginTop))).toBeGreaterThan(0);
});

// Design pass on #1096 (default and veto): a menu wider or taller than the window is cut to it,
// its long labels ending in "…" and its list scrolling, so every item can still be reached.
test('history-menu-fits-a-small-window', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const long = 'Send this dictation to the shared notes of the weekly planning meeting with everyone on the team, and keep a copy in the archive of last year';
    const actions = [
      ...Array.from({ length: 8 }, (_, i) => ({ id: `copy-${i}`, label: `${long} (${i + 1})`, key: '' })),
      { id: 'delete', label: 'Delete', key: '⌘⌫' },
    ];
    const item = { id: 9, started_ms: now - 60000, app: 'Notes', language: 'en', text: 'A short sentence.', state: 'done', message: null, has_audio: true, sample: false, audio_ms: 2000, heard: 'a short sentence', actions };
    window.__mockOverrides = { home_page: [item], home_item: () => item };
  });
  await open(page, 'home.html#history', { width: 720, height: 300 });
  const row = page.locator('.row[data-id="9"]');
  await row.hover();
  await row.locator('button[aria-label="More actions"]').click();
  const menu = page.getByRole('menu');
  const box = await menu.boundingBox();
  const { width, height } = page.viewportSize();
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(width);
  expect(box.y + box.height).toBeLessThanOrEqual(height);
  // Long labels are cut inside the menu, not past it.
  expect(await menu.locator('.label').first().evaluate((l) => l.scrollWidth > l.clientWidth)).toBe(true);
  // The last item is reached by scrolling the list.
  const last = menu.getByRole('menuitem', { name: 'Delete' });
  await last.scrollIntoViewIfNeeded();
  const item = await last.boundingBox();
  expect(item.y + item.height).toBeLessThanOrEqual(height);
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
  // Where the focus is when the sheet opens is not fixed (it may stay on the row behind, or a
  // timer of Sheet.svelte may move it to the first control, #662): the image would show the ring
  // only now and then, and the runner compares at 0 pixels (spec 671 slice 4). The image puts it on
  // the sheet's first control, as Sheet.svelte does when focus falls to the page.
  await sheet.locator('button').first().focus();
  await expect(page).toHaveScreenshot('history-details.png');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
  expect(await edgeProblems(page)).toEqual([]);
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
    /Setup check\s*Everyday\s*General\s*Shortcuts\s*AI models\s*Speech to text\s*Language model\s*Setup\s*Connectors\s*Knowledge\s*Privacy\s*Diagnostics\s*About/i,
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

// #645, AC-6: Settings → Microphone has the Bluetooth switch, on by default, with its hint, inside
// General's card; switching it saves `[dictation] built_in_mic_with_bluetooth` and asks for no
// restart. The microphone the last dictation used is shown.
test('settings-microphone-bluetooth-switch', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  const row = page.locator('#general .card-rows > .row[data-words^="bluetooth"]');
  await expect(row).toContainText("With Bluetooth headphones, listen with the Mac's microphone");
  await expect(row).toContainText(
    'Bluetooth headphones start their microphone almost a second late and switch your audio to call quality.',
  );
  await expect(page.locator('#general')).toContainText('Last dictation used MacBook Pro Microphone.');
  const box = row.locator('input[type="checkbox"]');
  await expect(box).toBeChecked();
  await expect(row).toHaveScreenshot('settings-microphone-bluetooth.png');
  await box.uncheck();
  const saved = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'settings_set').map((c) => c.args));
  expect(saved).toEqual([{ section: 'dictation', key: 'built_in_mic_with_bluetooth', value: false }]);
  await expect(page.locator('#banner')).toHaveCount(0);
});

// Specs/1291-alerts AC-30 (R-62): General has one Alerts group with exactly three rows, showing what
// is in use; each choice is saved as the file writes it and asks for no restart.
test('settings-alerts', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  const group = page.locator('#general .rows-group');
  await expect(group.locator('h2')).toHaveText('Alerts');
  await expect(group.locator('.row')).toHaveCount(3);
  const todos = group.getByLabel('To-dos with a time');
  const meetings = group.getByLabel('Meeting alerts');
  const hour = group.getByLabel('A day with no hour means');
  await expect(todos.locator('option')).toHaveText(['At the time', '5 minutes before', '10 minutes before', '15 minutes before', '30 minutes before', 'Off']);
  await expect(meetings.locator('option')).toHaveText(['As in Google Calendar, and 2 minutes before', 'Only 2 minutes before', 'Off']);
  await expect(todos).toHaveValue('10');
  await expect(meetings).toHaveValue('calendar');
  await expect(hour).toHaveValue('09:00');
  await group.scrollIntoViewIfNeeded();
  await expect(group).toHaveScreenshot('settings-alerts.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);

  await todos.selectOption('At the time');
  await todos.selectOption('Off');
  await meetings.selectOption('Only 2 minutes before');
  await hour.selectOption('08:00');
  const saved = () => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'settings_set').map((c) => c.args));
  await expect.poll(saved).toEqual([
    { section: 'alerts', key: 'todos', value: 0 },
    { section: 'alerts', key: 'todos', value: 'off' },
    { section: 'alerts', key: 'meetings', value: 'join' },
    { section: 'alerts', key: 'no_hour', value: '08:00' },
  ]);
  await expect(page.locator('#banner')).toHaveCount(0);
});

// Specs/1291-alerts AC-30, "costly failure": a choice that could not be saved is not left shown as
// set, and an hour written in the file is shown and offered.
test('settings-alerts-not-saved', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      settings_view: () => {
        const view = structuredClone(window.__fixtureSettings);
        view.config = { ...view.config, alert_no_hour: '08:30' };
        return view;
      },
      settings_set: () => {
        throw 'the config file could not be written';
      },
    };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  const hour = page.getByLabel('A day with no hour means');
  await expect(hour).toHaveValue('08:30');
  await expect(hour.locator('option')).toHaveText(['06:00', '07:00', '08:00', '08:30', '09:00', '10:00', '11:00', '12:00']);
  const todos = page.getByLabel('To-dos with a time');
  await todos.selectOption('Off');
  await expect(page.locator('.settings')).toContainText('the config file could not be written');
  await expect(todos).toHaveValue('10');
});

// Issue 1025, AC-3: with Speechmatics for speech, Settings → Speech to text has the switch "I dictate
// in English and Spanish", on by default, with its line; switching it off saves
// `[speech] english_and_spanish_only = false` and asks for no restart. A speech provider that takes
// no language hints (the fixture's Groq) shows no switch, nor does the language model's page.
test('settings-speech-languages-switch', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('speech'));
  await expect(page.locator('#speech .model').first()).toBeVisible();
  await expect(page.locator('#speech .languages')).toHaveCount(0);
  await page.addInitScript(() => {
    // Read when the page asks: this script runs before the mock defines the fixture.
    window.__mockOverrides = {
      settings_view: () => {
        const view = structuredClone(window.__fixtureSettings);
        view.roles = view.roles.map((r) =>
          r.role === 'speech' ? { ...r, provider: 'speechmatics', model: 'melia-1', language_hints: true } : r,
        );
        return view;
      },
    };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('speech'));
  const row = page.locator('#speech .languages .row');
  await expect(row).toContainText('I dictate in English and Spanish');
  await expect(row).toContainText('Speech to text listens for these two. Turn off if you dictate in other languages.');
  const box = row.locator('input[type="checkbox"]');
  await expect(box).toBeChecked();
  await expect(row).toHaveScreenshot('settings-speech-languages.png');
  await box.uncheck();
  const saved = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'settings_set').map((c) => c.args));
  expect(saved).toEqual([{ section: 'speech', key: 'english_and_spanish_only', value: false }]);
  await expect(page.locator('#banner')).toHaveCount(0);
  await page.evaluate(() => window.openSettings('language'));
  await expect(page.locator('#language .languages')).toHaveCount(0);
});

// #723 AC-5: the line "Last dictation used …" follows a dictation while Settings stays open: the app
// sends `home://refresh` with the target `microphone`, and the page reads the microphones again.
// Another target leaves it alone.
test('settings-microphone-last-used-updates', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  const general = page.locator('#general');
  await expect(general).toContainText('Last dictation used MacBook Pro Microphone.');
  await page.evaluate(() => {
    window.__mockOverrides = {
      microphones_list: { ordered: false, microphones: [
        { name: 'MacBook Pro Microphone', connected: true, default: false },
        { name: 'Studio USB Microphone', connected: true, default: true },
      ], last_used: 'Studio USB Microphone' },
    };
  });
  await page.evaluate(() => window.__mockEmit('home://refresh', 'commands'));
  await expect(general).toContainText('Last dictation used MacBook Pro Microphone.');
  await page.evaluate(() => window.__mockEmit('home://refresh', 'microphone'));
  await expect(general).toContainText('Last dictation used Studio USB Microphone.');
});

// Spec 391, R-11 (#454): General has "Reset position", as the menu does, only with the native
// bubble; its quiet button calls the same reset as the menu item.
test('settings-general-reset-position-without-bubble', async ({ page }) => {
  await page.addInitScript(() => { window.__mockSettingsPatch = { bubble: false }; });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  await expect(page.locator('#general .row').first()).toBeVisible();
  await expect(page.locator('#general .row[data-words^="reset position"]')).toHaveCount(0);
});

test('settings-general-reset-position', async ({ page }) => {
  await page.addInitScript(() => { window.__mockSettingsPatch = { bubble: true }; });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  const row = page.locator('#general .card-rows > .row[data-words^="reset position"]');
  await expect(row.locator('.what')).toHaveText(/^Reset position\s*Put Hyper back at the bottom centre\.$/);
  const button = row.getByRole('button', { name: 'Reset position', exact: true });
  await expect(button).not.toHaveClass(/primary|main/);
  await page.evaluate(() => { window.__mockCalls = []; });
  await button.click();
  await expect.poll(() => page.evaluate(() => window.__mockCalls)).toContain('bubble_reset_position');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

// #1502: the meetings' choices in Settings. `window.__meetings` is what the config has; the answer to
// a shorter limit is how many meetings would lose their sound now, as `meetings_keep_sound` says.
const meetingChoices = (over = {}) => ({
  too_old: false, keep_sound: '30-days', cleanup: 'cloud', by_itself: true,
  who_reads: 'After the call, the full text goes to Groq, which writes the notes.',
  after: [{ setting: 'make_notes', title: 'Make the notes when a meeting ends', on: true }],
  ask_in: ['Chrome', 'Brave'].map((app) => ({ setting: `ask_in_${app.toLowerCase()}`, title: `Ask about calls in ${app}`, on: true })), ...over,
});
async function openMeetingSettings(page, over = {}, { due = 0, refused = false } = {}) {
  await page.addInitScript(({ view, due, refused }) => {
    window.__meetings = view;
    window.__mockOverrides = {
      meetings_settings: () => structuredClone(window.__meetings),
      meetings_keep_sound: ({ keep, agreed }) => {
        if (refused) throw 'The store could not be read.';
        if (due > agreed) return due;
        window.__meetings.keep_sound = keep;
        return 0;
      },
      settings_set: ({ key, value }) => {
        if (refused) throw 'config.toml could not be written.';
        const row = [...window.__meetings.after, ...window.__meetings.ask_in].find((r) => r.setting === key);
        if (row) row.on = value;
        else window.__meetings[key] = value;
        if (key === 'cleanup') {
          window.__meetings.by_itself = value !== 'off';
          window.__meetings.who_reads = `The text goes where ${value} says.`;
        }
        return null;
      },
    };
  }, { view: meetingChoices(over), due, refused });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('meetings'));
}
const savedKeys = (page) => page.evaluate(() => window.__mockInvokes.filter((c) => ['settings_set', 'meetings_keep_sound'].includes(c.cmd)).map((c) => c.args));

// AC-1: each choice shows the value in use, saves its own key, counts at once with no restart, and
// the page says who gets the text now.
test('settings-meetings', async ({ page }) => {
  await openMeetingSettings(page);
  const box = page.locator('#meetings');
  const sound = box.getByLabel('Keep the sound');
  const writes = box.getByLabel('Who writes the notes');
  const notes = box.getByLabel('Make the notes when a meeting ends');
  const who = page.locator('#meetings-who');
  await expect(sound).toHaveValue('30-days');
  await expect(writes).toHaveValue('cloud');
  await expect(notes).toBeChecked();
  await expect(who).toHaveText('After the call, the full text goes to Groq, which writes the notes.');
  await expect(box).toContainText('Counts from the next meeting.');
  await expect(page).toHaveScreenshot('settings-meetings.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);

  await notes.click();
  await expect(notes).not.toBeChecked();
  await writes.selectOption('off');
  await expect(who).toHaveText('The text goes where off says.');
  await expect(notes).toBeDisabled();
  await sound.selectOption('7-days');
  await expect.poll(() => savedKeys(page)).toEqual([
    { section: 'meetings', key: 'make_notes', value: false },
    { section: 'meetings', key: 'cleanup', value: 'off' },
    { keep: '7-days', agreed: 0 },
  ]);
  await expect(page.locator('#meetings-ask')).toHaveCount(0);
  await expect(page.locator('#banner')).toHaveCount(0);
});

// Spec 1293 AC-28 (R-46): "Don't ask in Brave" can be taken back, for that app alone.
test('settings-meetings-asks-again-in-an-app', async ({ page }) => {
  await openMeetingSettings(page, { ask_in: [{ setting: 'ask_in_chrome', title: 'Ask about calls in Chrome', on: true }, { setting: 'ask_in_brave', title: 'Ask about calls in Brave', on: false }] });
  const box = page.locator('#meetings');
  const brave = box.getByLabel('Ask about calls in Brave');
  await expect(box.getByLabel('Ask about calls in Chrome')).toBeChecked();
  await expect(brave).not.toBeChecked();
  await brave.click();
  await expect(brave).toBeChecked();
  expect(await savedKeys(page)).toEqual([{ section: 'meetings', key: 'ask_in_brave', value: true }]);
});

// AC-2: a limit that would delete sound now says of how many meetings first. Cancel leaves the one
// there was; only the press on Delete sound saves it.
test('settings-meetings-asks-before-it-deletes', async ({ page }) => {
  await openMeetingSettings(page, {}, { due: 3 });
  const sound = page.locator('#meetings').getByLabel('Keep the sound');
  const ask = page.locator('#meetings-ask');
  await sound.selectOption('until-notes');
  await expect(ask).toContainText('Delete the sound of 3 meetings now?');
  await expect(page).toHaveScreenshot('settings-meetings-asks.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await ask.getByRole('button', { name: 'Cancel' }).click();
  await expect(ask).toHaveCount(0);
  await expect(sound).toHaveValue('30-days');
  expect(await page.evaluate(() => window.__meetings.keep_sound)).toBe('30-days');

  await sound.selectOption('7-days');
  await ask.getByRole('button', { name: 'Delete sound' }).click();
  await expect(ask).toHaveCount(0);
  await expect(sound).toHaveValue('7-days');
  expect((await savedKeys(page)).at(-1)).toEqual({ keep: '7-days', agreed: 3 });
});

// AC-1: a choice that could not be saved goes back to the one in use, and the page says why.
test('settings-meetings-refused', async ({ page }) => {
  await openMeetingSettings(page, {}, { refused: true });
  const box = page.locator('#meetings');
  await box.getByLabel('Keep the sound').selectOption('7-days');
  await expect(page.locator('#error')).toContainText('The store could not be read.');
  await expect(box.getByLabel('Keep the sound')).toHaveValue('30-days');
  await box.getByLabel('Who writes the notes').selectOption('off');
  await expect(page.locator('#error')).toContainText('config.toml could not be written.');
  await expect(box.getByLabel('Who writes the notes')).toHaveValue('cloud');
  await box.getByLabel('Make the notes when a meeting ends').click();
  await expect(box.getByLabel('Make the notes when a meeting ends')).toBeChecked();
});

// AC-3: a model on this Mac is not offered yet, and shows only where it is already set. While nobody
// may read by itself, the notes cannot be turned on.
test('settings-meetings-on-this-mac', async ({ page }) => {
  await openMeetingSettings(page, { cleanup: 'this-mac', by_itself: false });
  const writes = page.locator('#meetings').getByLabel('Who writes the notes');
  await expect(writes).toHaveValue('this-mac');
  await expect(page.locator('#meetings').getByLabel('Make the notes when a meeting ends')).not.toBeChecked();
  await expect(page.locator('#meetings').getByLabel('Make the notes when a meeting ends')).toBeDisabled();
  await writes.selectOption('cloud');
  await expect(writes.locator('option')).toHaveText(['Cloud', 'Off']);
});

// AC-4: before macOS 26 there is the one line, and no choice.
test('settings-meetings-too-old', async ({ page }) => {
  await openMeetingSettings(page, { too_old: true });
  await expect(page.locator('#meetings p')).toHaveText('Meetings need macOS 26 or later, which can turn a call into text on this Mac.');
  await expect(page.locator('#meetings :is(.row, select, input, button)')).toHaveCount(0);
  await expect(page).toHaveScreenshot('settings-meetings-too-old.png');
});

// AC-5: until the app has answered Settings shows nothing of Meetings, also when it is searched for.
test('settings-meetings-off', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  await expect(page.locator('.settings nav a').first()).toBeVisible();
  await expect(page.locator('.settings nav a[href="#meetings"]')).toHaveCount(0);
  await page.getByLabel('Search settings').fill('meeting');
  await expect(page.locator('#meetings')).toHaveCount(0);
});

// The AI models pages (spec 257, R-16 to R-20), after docs/ux/settings-models/.
// Language model's two mode radios are drawn by macOS, not by the page (`appearance: auto`), and
// Look run 48890521887 on master caught them drawn in another state with no change to the page:
// the 344 differing pixels were those two buttons only. Which one is selected is checked here,
// and the buttons are hidden while the image is taken (issue 977 AC-6). Hidden, not masked: the
// drawn ring is about 16 px across and spills past the 12 px box a mask covers.
for (const name of ['speech', 'language']) {
  test(`settings-${name}`, async ({ page }) => {
    await open(page, 'home.html#home');
    await page.evaluate((place) => window.openSettings(place), name);
    await expect(page.locator(`#${name} .model`).first()).toBeVisible();
    const modes = page.locator(`#${name} .mode input[type=radio]`);
    if (name === 'language') {
      await expect(modes).toHaveCount(2);
      await expect(modes.nth(0)).toBeChecked();
      await expect(modes.nth(1)).not.toBeChecked();
    }
    await page.addStyleTag({ content: `#${name} .mode input[type=radio] { visibility: hidden; }` });
    await expect(page).toHaveScreenshot(`settings-${name}.png`);
    expect(await layoutProblems(page, '.settings')).toEqual([]);
  });
}

// #1146 (the owner's sitting, 20 December 2026): a provider picked without a key, its key pasted
// and "Save and test" pressed. The page stays on that provider the whole time (it once showed the
// provider in use for a moment, and back), and the green "Works · answered in … ms" line stays
// once the provider is the one in use. The app's answer to the view comes a moment after the
// choice, as a real one does.
test('settings-language-saved-key-keeps-its-works-line', async ({ page }) => {
  await page.addInitScript(() => {
    let chosen = false;
    const openrouter = { id: 'openrouter', name: 'OpenRouter', recommended: false, key_required: true, has_key: false,
      has_key_page: true, key_note: null, models: [{ id: 'openai/gpt-oss-120b', reasoning_effort: ['off'] }] };
    window.__mockOverrides = {
      key_set: () => { openrouter.has_key = true; return null; },
      key_test: () => 412,
      provider_choose: () => { chosen = true; return 'chosen'; },
      settings_view: () => new Promise((done) => setTimeout(() => {
        const view = structuredClone(window.__fixtureSettings);
        view.roles = view.roles.map((r) => r.role !== 'cleanup' ? r : {
          ...r, providers: [...r.providers, structuredClone(openrouter)],
          ...(chosen ? { provider: 'openrouter', model: 'openai/gpt-oss-120b' } : {}),
        });
        done(view);
      }, 100)),
    };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('language'));
  const section = page.locator('#language');
  await section.getByRole('tab', { name: /OpenRouter/ }).click();
  await section.getByLabel('OpenRouter key').fill('test-key');
  // Every state the page passes through, as "<the selected tab>|<the key's state line>".
  await page.evaluate(() => {
    const sec = document.querySelector('#language');
    const tab = () => sec.querySelector('.providers [aria-selected=true]')?.textContent.trim() ?? '';
    const line = () => document.getElementById('role-state-cleanup')?.textContent ?? '';
    window.__keyLog = [];
    const note = () => { const v = `${tab()}|${line()}`; if (window.__keyLog.at(-1) !== v) window.__keyLog.push(v); };
    new MutationObserver(note).observe(sec, { subtree: true, childList: true, characterData: true, attributes: true });
    note();
  });
  await section.getByRole('button', { name: 'Save and test' }).click();
  await expect(section.locator('button.model[aria-checked=true]')).toContainText('Active');
  await page.waitForTimeout(300);
  await expect(page.locator('#role-state-cleanup')).toHaveText('Works · answered in 412 ms');
  const log = await page.evaluate(() => window.__keyLog);
  expect(log.filter((s) => !s.split('|')[0].includes('OpenRouter'))).toEqual([]);
});

// #1043, AC-5: AssemblyAI chosen for speech, with no key yet. The line on what AssemblyAI may do
// with the audio shows under the key, with its link to AssemblyAI's own data settings.
test('settings-speech-assemblyai', async ({ page }) => {
  await page.addInitScript(() => {
    const assemblyai = { id: 'assemblyai', name: 'AssemblyAI', recommended: false, key_required: true, has_key: false,
      has_key_page: true, key_note: null, has_data_page: true,
      data_note: 'AssemblyAI may use your audio to improve its models. Paid accounts can turn this off.',
      models: [{ id: 'assemblyai-stt-3-7-realtime', reasoning_effort: ['off'] }] };
    const speechmatics = { id: 'speechmatics', name: 'Speechmatics', recommended: true, key_required: true, has_key: true,
      has_key_page: true, key_note: null, has_data_page: false, data_note: null,
      models: [{ id: 'melia-1', reasoning_effort: ['off'] }] };
    window.__mockSettingsPatch = { roles: [
      { role: 'speech', label: 'Speech', provider: 'assemblyai', model: 'assemblyai-stt-3-7-realtime', reasoning_effort: null,
        fallback: null, providers: [speechmatics, assemblyai] },
      { role: 'cleanup', label: 'Cleanup', provider: 'groq', model: 'llama-3.3-70b-versatile', reasoning_effort: 'off', fallback: null,
        providers: [{ id: 'groq', name: 'Groq', recommended: true, key_required: true, has_key: true, has_key_page: true,
          key_note: null, has_data_page: false, data_note: null, models: [{ id: 'llama-3.3-70b-versatile', reasoning_effort: ['off'] }] }] },
    ] };
    // The hint core::hints gives AssemblyAI from the catalogue ($0.30 an hour, 15 hours a
    // month, no measurement yet), not the fixture's Speechmatics figures.
    window.__mockOverrides = { provider_hint: { cost: 'About $5 a month for 30 min a day', speed: 'Speed not measured', source: null, mine: null } };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('speech'));
  const note = page.locator('#data-note-speech');
  await expect(note).toHaveText('AssemblyAI may use your audio to improve its models. Paid accounts can turn this off. Data controls →');
  await note.getByRole('link', { name: 'Data controls →' }).click();
  await expect.poll(() => page.evaluate(() => window.__mockCalls)).toContain('provider_data_page');
  await page.addStyleTag({ content: '#speech .mode input[type=radio] { visibility: hidden; }' });
  await expect(page).toHaveScreenshot('settings-speech-assemblyai.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

test('onboarding', async ({ page }) => {
  await open(page, 'onboarding.html#keys', { width: 640, height: 620 });
  await expect(page.locator('#choices button').first()).toBeVisible();
  await expect(page).toHaveScreenshot('onboarding.png');
  expect(await layoutProblems(page)).toEqual([]);
});

// #849: the walkthrough names the copy macOS lists. The installed app's texts are exactly as
// before (AC-3); the dev app says "HyperMe Dev" wherever the person must find it.
const DEV_COPY = { name: 'HyperMe Dev', listens_to_keys: false, writing: { name: 'Accessibility', steps: null } };

test('onboarding-permissions-installed-texts', async ({ page }) => {
  await open(page, 'onboarding.html#permissions', { width: 640, height: 620 });
  await expect(page.locator('#host-note')).toHaveText('Click Allow on each row, then switch HyperMe on in the list that opens. Each row turns green by itself.');
  await page.locator('[data-step="permissions"] button', { hasText: 'Allow' }).click();
  const hint = page.locator('#relaunch-row');
  await expect(hint).toContainText('An older copy of HyperMe holds the switch: select HyperMe in the list, remove it with −, then relaunch and click Allow again.');
  await expect(hint.getByRole('button')).toHaveText('Relaunch HyperMe');
});

test('onboarding-permissions-dev', async ({ page }) => {
  await page.addInitScript((copy) => { window.__mockOverrides = { this_copy: copy }; }, DEV_COPY);
  await open(page, 'onboarding.html#permissions', { width: 640, height: 620 });
  await expect(page.locator('#host-note')).toHaveText('Click Allow on each row, then switch HyperMe Dev on in the list that opens. Each row turns green by itself.');
  await page.locator('[data-step="permissions"] button', { hasText: 'Allow' }).click();
  const hint = page.locator('#relaunch-row');
  await expect(hint).toContainText('An older copy of HyperMe Dev holds the switch: select HyperMe Dev in the list');
  await expect(hint.getByRole('button')).toHaveText('Relaunch HyperMe Dev');
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('onboarding-permissions-dev.png');
});

test('onboarding-microphone-names-this-copy', async ({ page }) => {
  await open(page, 'onboarding.html#microphone', { width: 640, height: 620 });
  await expect(page.locator('[data-step="microphone"] .lead')).toHaveText('Say a few words. If macOS asks whether HyperMe can use the microphone, allow it.');
  await page.addInitScript((copy) => { window.__mockOverrides = { this_copy: copy }; }, DEV_COPY);
  await page.reload();
  await expect(page.locator('[data-step="microphone"] .lead')).toHaveText('Say a few words. If macOS asks whether HyperMe Dev can use the microphone, allow it.');
});

// #849 AC-1: a copy that listens to the dictation key keeps the box and starts the dictation; one
// that does not (the dev app without its switch) shows one line, no box, and starts nothing.
test('onboarding-try-installed', async ({ page }) => {
  await open(page, 'onboarding.html#try', { width: 640, height: 620 });
  await expect(page.locator('#try-box')).toBeVisible();
  await expect(page.locator('#try-no-key')).toHaveCount(0);
  await expect(page.locator('[data-step="try"] .lead')).toHaveText('Click in the box, hold fn and say anything. Let go when you are done.');
  expect(await page.evaluate(() => window.__mockCalls)).toContain('onboarding_try');
});

test('onboarding-try-dev', async ({ page }) => {
  await page.addInitScript((copy) => { window.__mockOverrides = { this_copy: copy }; }, DEV_COPY);
  await open(page, 'onboarding.html#try', { width: 640, height: 620 });
  await expect(page.locator('#try-no-key')).toHaveText("This test copy doesn't listen to the dictation key, so there is nothing to try here.");
  await expect(page.locator('#try-box')).toHaveCount(0);
  await expect(page.locator('#next')).toHaveText('Done');
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('onboarding_try');
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('onboarding-try-dev.png');
});

// #849 AC-3: Setup check names the dev app where the person must find it.
test('setup-permission-missing-dev', async ({ page }) => {
  await page.addInitScript((copy) => {
    window.__mockOverrides = { this_copy: copy };
    window.__mockSettingsPatch = { setup: { accessibility: false, input_monitoring: true, microphone_blocked: true, host_app: null } };
  }, DEV_COPY);
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('setup'));
  const hint = page.locator('#setup #reopen-row');
  await expect(hint).toContainText('An older copy of HyperMe Dev holds the switch: in System Settings, select HyperMe Dev in the list, remove it with −, then reopen HyperMe Dev and turn it on again.');
  await expect(hint.getByRole('button')).toHaveText('Reopen HyperMe Dev');
  await expect(page.locator('#setup .row[data-words^="microphone"]')).toContainText('Turned off for HyperMe Dev in System Settings.');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

// #849 AC-3 (reviews of PR 853): until Rust names the copy, no text shows half a sentence with an
// empty name, in the installed app either; a failed ask is asked again by the next page.
test('setup-names-wait-for-this-copy', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = { this_copy: () => new Promise(() => {}) };
    window.__mockSettingsPatch = { setup: { accessibility: false, input_monitoring: true, microphone_blocked: true, host_app: null } };
  });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('setup'));
  await expect(page.locator('#setup .row[data-words^="accessibility"]')).toContainText('Accessibility');
  await expect(page.locator('#setup .row[data-words^="microphone"] small')).toHaveText('');
  await expect(page.locator('#setup #reopen-row')).toHaveCount(0);
});

// #849 AC-3 (verifier of PR 853): the permission step's lead says nothing until Rust names the
// copy, rather than "switch  on" with no name.
test('onboarding-permissions-lead-waits-for-this-copy', async ({ page }) => {
  await page.addInitScript(() => { window.__mockOverrides = { this_copy: () => new Promise(() => {}) }; });
  await open(page, 'onboarding.html#permissions', { width: 640, height: 620 });
  await expect(page.locator('#im-state')).toBeVisible();
  await expect(page.locator('.perm').first()).toContainText('Accessibility');
  await expect(page.locator('#host-note')).toHaveText('');
});

// #849 AC-3 (verifier of PR 853): Setup's note for a copy run from a terminal names this copy; the
// installed app's text is unchanged.
for (const [label, copy, name] of [['installed', null, 'HyperMe'], ['dev', DEV_COPY, 'HyperMe Dev']]) {
  test(`setup-host-note-${label}`, async ({ page }) => {
    await page.addInitScript((copy) => {
      window.__mockOverrides = copy ? { this_copy: copy } : {};
      window.__mockSettingsPatch = { setup: { accessibility: true, input_monitoring: true, microphone_blocked: false, host_app: 'Terminal' } };
    }, copy);
    await open(page, 'home.html#home');
    await page.evaluate(() => window.openSettings('setup'));
    await expect(page.locator('#setup #host-note')).toHaveText(`${name} is running from Terminal, so macOS lists Terminal instead of ${name}: turn Terminal on, then quit it (⌘Q) and open it again.`);
  });
}

test('this-copy-asks-again-after-a-failure', async ({ page }) => {
  await page.addInitScript(() => {
    let asks = 0;
    window.__mockOverrides = { this_copy: () => (++asks === 1 ? Promise.reject(new Error('no answer')) : { name: 'HyperMe Dev', listens_to_keys: false, writing: { name: 'Accessibility', steps: null } }) };
  });
  await open(page, 'onboarding.html#microphone', { width: 640, height: 620 });
  await expect(page.locator('[data-step="microphone"] .lead')).toHaveText('Say a few words.');
  await page.locator('#next').click();
  await expect(page.locator('#host-note')).toContainText('switch HyperMe Dev on');
});

// #1190 (owner's feedback item 49): motion follows the tokens (docs/DESIGN.md, "Motion" and
// "Accessibility"). `motions` lists every transition and animation that runs under `scope`, on
// elements and their ::before and ::after, as the engine computes them; `motionProblems` names
// each one that moves a layout property or runs on its own duration or easing. Two exceptions,
// named in AC-2: the microphone's level bars grow by `height` (on the tokens), the only way to keep
// their round ends whole while they move (review of #1195); and a looping indicator (the
// walkthrough's busy dot) has no token for its period, so only Reduce motion
// holds it (AC-3). Colour and shadow fades are paint, not motion, and stay on the tokens too.
const LAYOUT = /^(all|left|right|top|bottom|inset.*|width|height|min-.*|max-.*|margin.*|padding.*|flex.*|gap|grid.*)$/;
const motions = (page, scope) => page.evaluate((scope) => {
  const list = (v) => v.split(/,(?![^(]*\))/).map((x) => x.trim());
  const out = [];
  for (const el of document.querySelectorAll(`${scope}, ${scope} *`)) {
    for (const pseudo of [null, '::before', '::after']) {
      const s = getComputedStyle(el, pseudo);
      if (pseudo && s.content === 'none') continue;
      const bar = !pseudo && el.matches('.bars > i');
      const what = `${el.tagName.toLowerCase()}${el.id ? `#${el.id}` : ''}${typeof el.className === 'string' && el.className.trim() ? `.${el.className.trim().split(/\s+/).join('.')}` : ''}${pseudo ?? ''}`;
      const durations = list(s.transitionDuration);
      const easings = list(s.transitionTimingFunction);
      list(s.transitionProperty).forEach((name, i) => {
        const duration = durations[i % durations.length];
        if (parseFloat(duration) > 0) out.push({ what, kind: 'transition', name, duration, easing: easings[i % easings.length], loops: false, bar });
      });
      if (s.animationName !== 'none') {
        const aDurations = list(s.animationDuration);
        const aEasings = list(s.animationTimingFunction);
        const counts = list(s.animationIterationCount);
        list(s.animationName).forEach((name, i) => {
          const duration = aDurations[i % aDurations.length];
          if (parseFloat(duration) > 0) out.push({ what, kind: 'animation', name, duration, easing: aEasings[i % aEasings.length], loops: counts[i % counts.length] === 'infinite' });
        });
      }
    }
  }
  return out;
}, scope);
const motionTokens = (page) => page.evaluate(() => {
  const probe = document.createElement('i');
  probe.style.transition = 'opacity var(--duration) var(--easing)';
  probe.style.animation = 'none var(--duration-fast)';
  document.body.append(probe);
  const s = getComputedStyle(probe);
  const tokens = { durations: [s.transitionDuration, s.animationDuration], easing: s.transitionTimingFunction };
  probe.remove();
  return tokens;
});
async function motionProblems(page, scope) {
  const { durations, easing } = await motionTokens(page);
  return (await motions(page, scope)).flatMap((m) => {
    const problems = [];
    if (m.kind === 'transition' && LAYOUT.test(m.name) && !(m.bar && m.name === 'height')) problems.push(`${m.what} animates ${m.name}`);
    if (!m.loops && !durations.includes(m.duration)) problems.push(`${m.what} ${m.kind} ${m.name} runs ${m.duration}, not a token (${durations})`);
    if (!m.loops && m.easing !== easing) problems.push(`${m.what} ${m.kind} ${m.name} eases ${m.easing}, not --easing`);
    return problems;
  });
}
const WALKTHROUGH = ['welcome', 'microphone', 'permissions', 'keys', 'try'];

// #1190 AC-1: the switch knob moves with transform, on --duration-fast and --easing: the shared
// Switch (the gallery) and the native checkbox drawn as a switch (Settings, `ui-native`).
test('motion-switch-on-tokens', async ({ page }) => {
  await open(page, 'gallery.html', { width: 760, height: 720 });
  const knob = (await motions(page, 'main')).filter((m) => m.what.startsWith('input.switch') && m.what.endsWith('::after'));
  expect(knob.length).toBeGreaterThan(0);
  expect([...new Set(knob.map((m) => m.name))]).toEqual(['transform']);
  expect(await motionProblems(page, 'main')).toEqual([]);
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  await expect(page.locator('#general input[type="checkbox"]').first()).toBeVisible();
  const native = (await motions(page, '#general')).filter((m) => m.what.startsWith('input') && m.what.endsWith('::after'));
  expect(native.length).toBeGreaterThan(0);
  expect([...new Set(native.map((m) => m.name))]).toEqual(['transform']);
  expect(await motionProblems(page, '#general')).toEqual([]);
});

// Review of #1195, AC-1: the knob rests where it did before it moved with transform: 2 px from the
// track's left end when off and from its right end when on, in the gallery's Switch and in a
// Settings `ui-native` checkbox. Its place is read from the engine (layout plus transform), both
// states set without a change event, so nothing is saved.
const knobGaps = (locator) => locator.evaluate((el) => {
  const was = el.checked;
  const gaps = {};
  for (const state of [false, true]) {
    el.checked = state;
    const k = getComputedStyle(el, '::after');
    const x = parseFloat(k.left) + new DOMMatrixReadOnly(k.transform === 'none' ? undefined : k.transform).m41;
    gaps[state ? 'on' : 'off'] = { left: x, right: el.clientWidth - x - parseFloat(k.width) };
  }
  el.checked = was;
  return gaps;
});
const KNOB_AT_REST = { off: { left: 2, right: 14 }, on: { left: 14, right: 2 } };

test('motion-switch-knob-rests', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await open(page, 'gallery.html', { width: 760, height: 720 });
  expect(await knobGaps(page.locator('main input.switch').first())).toEqual(KNOB_AT_REST);
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('general'));
  const box = page.locator('#general input[type="checkbox"]').first();
  await expect(box).toBeVisible();
  expect(await knobGaps(box)).toEqual(KNOB_AT_REST);
});

// #1190 AC-2: every screen of the walkthrough moves on the tokens and never animates layout: the
// screens enter, the dots, the level bars (transform: scaleY), the fields' focus ring, the buttons.
test('motion-onboarding-on-tokens', async ({ page }) => {
  for (const step of WALKTHROUGH) {
    await open(page, `onboarding.html?${step}#${step}`, { width: 640, height: 620 }); // a new load each time
    await expect(page.locator(`[data-step="${step}"]`)).toBeVisible();
    expect(await motionProblems(page, 'body'), step).toEqual([]);
  }
  await open(page, 'onboarding.html#microphone', { width: 640, height: 620 });
  // The level bars grow by their height (the named exception), with their colour, on the tokens.
  const meter = (await motions(page, '.bars')).filter((m) => m.bar);
  expect(meter.length).toBeGreaterThan(0);
  expect([...new Set(meter.map((m) => m.name))]).toEqual(['height', 'background']);
});

// Review of #1195: the level bars keep round ends at rest, at a level, and while they move. One bar
// is photographed at 2x and read pixel by pixel: on the centre column the bar's top and bottom rows
// are found; on those rows the bar's edge columns must be much fainter than its centre (a round
// end), and between them the centre column has no faint row (no seam). The frame mid-move is the
// one a speaker nearly always sees (a level arrives per audio frame): the bars' transitions are
// held 60 ms in with the Web Animations API, and every bar is read.
async function barEnds(page, index, s) {
  const box = await page.locator('.bars > i').nth(index).boundingBox();
  const y = Math.floor(box.y) - 2;
  const clip = { x: Math.round(box.x) - 2, y, width: 9, height: Math.ceil(box.y + box.height) + 2 - y };
  const png = (await page.screenshot({ clip })).toString('base64');
  return page.evaluate(async ({ png, s }) => {
    const img = new Image();
    img.src = `data:image/png;base64,${png}`;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = img.width; c.height = img.height;
    const g = c.getContext('2d');
    g.drawImage(img, 0, 0);
    const d = g.getImageData(0, 0, c.width, c.height).data;
    const px = (x, y) => { const i = (y * c.width + x) * 4; return [d[i], d[i + 1], d[i + 2]]; };
    const bg = px(0, 0);
    const ink = (x, y) => px(x, y).reduce((sum, v, i) => sum + Math.abs(v - bg[i]), 0);
    const [left, right, centre] = [2 * s, 7 * s - 1, Math.floor(4.5 * s)]; // the bar spans clip x 2 to 7
    const rows = [];
    for (let y = 0; y < c.height; y++) if (ink(centre, y) > 6) rows.push(y);
    const top = rows[0], bottom = rows[rows.length - 1];
    const full = Math.max(...rows.map((y) => ink(centre, y)));
    const inner = rows.filter((y) => y > top + s && y < bottom - s);
    return {
      height: (bottom - top + 1) / s,
      ends: [top, bottom].map((y) => Math.max(ink(left, y), ink(right, y)) / ink(centre, y)),
      seam: inner.some((y) => ink(centre, y) < 0.85 * full),
    };
  }, { png, s });
}

test.describe('at 2x', () => {
  test.use({ deviceScaleFactor: 2 });

  test('onboarding-microphone-bars-round', async ({ page }) => {
    const s = 2;
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await open(page, 'onboarding.html#microphone', { width: 640, height: 620 });
    await expect(page.locator('.bars > i')).toHaveCount(24);
    const rest = await barEnds(page, 12, s);
    expect(rest.height).toBeGreaterThanOrEqual(6);
    expect(rest.height).toBeLessThanOrEqual(6.5);
    for (const end of rest.ends) expect(end, 'a bar at rest has round ends').toBeLessThan(0.6);
    expect(rest.seam, 'a bar at rest has no seam').toBe(false);
    await page.evaluate(() => window.__mockEmit('onboarding-level', [0.6, false]));
    await expect(page.locator('.bars.live')).toHaveCount(1);
    await expect.poll(async () => (await barEnds(page, 12, s)).height).toBeGreaterThan(20);
    const live = await barEnds(page, 12, s);
    for (const end of live.ends) expect(end, 'a bar at level 0.6 has round ends').toBeLessThan(0.6);
    expect(live.seam, 'a bar at level 0.6 has no seam').toBe(false);

    // Mid-move, with motion on: the next level starts every bar's transition, held 60 ms in.
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    // Held in the task that sends the level, before any frame: on a slow Mac the two frames this
    // waited for outlast the whole transition (#1604). getAnimations starts it by itself.
    const held = await page.evaluate(async () => {
      window.__mockEmit('onboarding-level', [0.2, false]);
      let moving = [];
      for (let turn = 0; turn < 100 && !moving.length; turn++) {
        await null;
        moving = document.querySelector('.bars').getAnimations({ subtree: true });
      }
      for (const a of moving) { a.pause(); a.currentTime = 60; }
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      return moving.length;
    });
    expect(held, 'the bars are moving').toBeGreaterThan(0);
    // Every bar: each lands on its own fraction of a pixel.
    for (let i = 0; i < 24; i++) {
      const moving = await barEnds(page, i, s);
      for (const end of moving.ends) expect(end, `moving bar ${i} has round ends`).toBeLessThan(0.6);
      expect(moving.seam, `moving bar ${i} has no seam`).toBe(false);
    }
  });
});

// #1190 AC-3: with Reduce motion, nothing in the walkthrough or the shared controls moves: every
// duration is 0 and the busy dot holds still.
test('motion-reduce-stops-everything', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  for (const step of WALKTHROUGH) {
    await open(page, `onboarding.html?${step}#${step}`, { width: 640, height: 620 }); // a new load each time
    await expect(page.locator(`[data-step="${step}"]`)).toBeVisible();
    expect(await motions(page, 'body'), step).toEqual([]);
  }
  await open(page, 'onboarding.html#microphone', { width: 640, height: 620 });
  await expect(page.locator('#mic-state.busy')).toBeVisible();
  expect(await page.locator('#mic-state').evaluate((el) => getComputedStyle(el, '::before').animationName)).toBe('none');
  await open(page, 'gallery.html', { width: 760, height: 720 });
  expect(await motions(page, 'main')).toEqual([]);
});

// #1190 AC-4: Chat's field takes its new height at once: grow() measures with `height: auto`, so a
// height transition only snapped or flickered in WebKit.
test('motion-chat-field-no-height', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      home_sections: [{ id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' }],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: [],
    };
  });
  await open(page, 'home.html#chat');
  const field = page.locator('#page-chat .composer textarea');
  await expect(field).toBeVisible();
  expect(await motionProblems(page, '#page-chat .composer')).toEqual([]);
  const before = await field.evaluate((el) => el.offsetHeight);
  await field.fill('one\ntwo\nthree');
  expect(await field.evaluate((el) => el.offsetHeight)).toBeGreaterThan(before);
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

// #1116: WebKit can run a page's script before its stylesheet applies. A menu open from the start
// then had no tokens and no size to place itself by, and stayed at the window's corner (0, 0) for
// good. With the stylesheets held back, every frame where the menu is visible has it at its point
// (the gallery opens it at 320, 360), never at the corner on the way there.
test('controls-menu-placed-before-it-shows', async ({ page }) => {
  await page.addInitScript(() => {
    window.__menuFrames = [];
    const look = () => {
      const menu = document.querySelector('[role="menu"]');
      if (menu) {
        const box = menu.getBoundingClientRect();
        window.__menuFrames.push({ x: box.x, y: box.y, visible: getComputedStyle(menu).visibility === 'visible' });
      }
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await page.route('**/*.css', async (route) => {
    await new Promise((done) => setTimeout(done, 400));
    await route.continue();
  });
  await open(page, 'gallery.html?menu', { width: 760, height: 720 });
  const menu = page.getByRole('menu');
  await expect(menu).toBeVisible();
  expect(await menu.boundingBox()).toMatchObject({ x: 320, y: 360 });
  const frames = await page.evaluate(() => window.__menuFrames);
  expect(frames.length).toBeGreaterThan(0);
  expect(frames.filter((f) => f.visible && (f.x !== 320 || f.y !== 360))).toEqual([]);
});

// #374, AC-2: the sheet Esc closes is the one drawn on top, whatever their order in the page: a
// sheet opened over another is drawn over it even when it comes earlier in the page.
test('controls-sheet-order', async ({ page }) => {
  await open(page, 'gallery.html?sheet&stack', { width: 760, height: 720 });
  await page.getByRole('button', { name: 'Open second' }).click();
  const second = page.getByRole('dialog', { name: 'Second sheet' });
  await expect(second).toBeVisible();
  // Drawn on top: the point at its centre is inside it, not the sheet under it.
  const onTop = () => page.evaluate(() => {
    const top = document.querySelector('[role="dialog"][aria-label="Second sheet"]');
    const box = top.getBoundingClientRect();
    return top.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2));
  });
  expect(await onTop()).toBe(true);
  await page.getByRole('button', { name: 'Close second' }).click();
  await page.getByRole('button', { name: 'Open second' }).click();
  await page.keyboard.press('Escape');
  await expect(second).toHaveCount(0);
  await expect(page.getByRole('dialog', { name: 'Example sheet' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

// Review of PR 775 (#374, AC-2): a sheet that opens after one under the top sheet closed is still
// drawn on top. Second (earlier in the page) opens, Example opens over it, then Second closes and
// opens again from inside Example: it is the one on top, drawn and for Esc.
test('controls-sheet-order-reopened', async ({ page }) => {
  await open(page, 'gallery.html?stack&second', { width: 760, height: 720 });
  await page.getByRole('button', { name: 'Open example' }).click();
  await expect(page.getByRole('dialog', { name: 'Example sheet' })).toBeVisible();
  await page.getByRole('button', { name: 'Open second' }).click();
  const second = page.getByRole('dialog', { name: 'Second sheet' });
  await expect(second).toBeVisible();
  expect(await second.evaluate((top) => {
    const box = top.getBoundingClientRect();
    return top.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2));
  })).toBe(true);
  await page.keyboard.press('Escape');
  await expect(second).toHaveCount(0);
  await expect(page.getByRole('dialog', { name: 'Example sheet' })).toBeVisible();
});

// A disabled primary button looks disabled, as a Mac's default button does: the disabled default
// button's fill, border and text, never the accent; pressing it changes nothing.
test('controls-disabled-primary', async ({ page }) => {
  await open(page, 'gallery.html', { width: 760, height: 720 });
  const look = (el) => { const s = getComputedStyle(el); return { bg: s.backgroundColor, border: s.borderColor, color: s.color, filter: s.filter }; };
  const primary = await page.getByRole('button', { name: 'Primary', exact: true }).evaluate(look);
  const plain = await page.getByRole('button', { name: 'Disabled', exact: true }).evaluate(look);
  const button = page.getByRole('button', { name: 'Primary disabled' });
  await expect(button).toBeDisabled();
  const disabled = await button.evaluate(look);
  expect(disabled.bg).not.toBe(primary.bg);
  expect(disabled).toEqual(plain);
  const box = await button.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  expect(await button.evaluate(look)).toEqual(plain);
  await page.mouse.up();
});

// Review of PR 519: a pressed primary button keeps an accent fill (--color-accent-strong, "the
// accent, pressed"), never the default button's --color-pressed. Read straight after mouse.down.
const fills = (el) => { const s = getComputedStyle(el); return { bg: s.backgroundColor, color: s.color }; };
const token = (page, name) => page.evaluate((n) => {
  const probe = document.createElement('i');
  probe.style.backgroundColor = `var(${n})`;
  document.body.append(probe);
  const value = getComputedStyle(probe).backgroundColor;
  probe.remove();
  return value;
}, name);
async function pressedLook(page, locator) {
  const box = await locator.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  const look = await locator.evaluate(fills);
  // Let go elsewhere, so the press is not a click.
  await page.mouse.move(0, 0);
  await page.mouse.up();
  return look;
}

test('controls-primary-pressed', async ({ page }) => {
  await open(page, 'gallery.html', { width: 760, height: 720 });
  const strong = await token(page, '--color-accent-strong');
  for (const name of ['Primary', 'Large']) {
    const look = await pressedLook(page, page.getByRole('button', { name, exact: true }));
    expect(look.bg).toBe(strong);
    expect(look.bg).not.toBe(await token(page, '--color-pressed'));
  }
});

test('settings-main-pressed', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('diagnostics'));
  const button = page.getByRole('button', { name: 'Report a problem…' });
  await expect(button).toBeVisible();
  expect((await pressedLook(page, button)).bg).toBe(await token(page, '--color-accent-strong'));
  await expect(page.locator('#report')).toHaveCount(0);
});

// The Svelte Button, .ui-button.primary and .ui-native button.main look the same in every state.
test('controls-primary-parity', async ({ page }) => {
  await open(page, 'gallery.html', { width: 760, height: 720 });
  await page.evaluate(() => {
    const line = document.createElement('div');
    line.className = 'ui-native';
    line.innerHTML = '<button class="main">Main</button> <button class="main" disabled>Main off</button> '
      + '<button class="ui-button primary">Ui primary</button> <button class="ui-button primary" disabled>Ui primary off</button>';
    document.querySelector('main').prepend(line);
  });
  const kinds = {
    svelte: ['Primary', 'Primary disabled'],
    native: ['Main', 'Main off'],
    css: ['Ui primary', 'Ui primary off'],
  };
  const states = {};
  for (const [kind, [on, off]] of Object.entries(kinds)) {
    const enabled = page.getByRole('button', { name: on, exact: true });
    const disabled = page.getByRole('button', { name: off, exact: true });
    await page.mouse.move(0, 0);
    const rest = await enabled.evaluate(fills);
    await enabled.hover();
    const hover = await enabled.evaluate(fills);
    const pressed = await pressedLook(page, enabled);
    const off1 = await disabled.evaluate(fills);
    const offPressed = await pressedLook(page, disabled);
    states[kind] = { rest, hover, pressed, disabled: off1, disabledPressed: offPressed };
  }
  expect(states.native).toEqual(states.svelte);
  expect(states.css).toEqual(states.svelte);
  expect(states.svelte.disabledPressed).toEqual(states.svelte.disabled);
  expect(states.svelte.pressed.bg).toBe(await token(page, '--color-accent-strong'));
});

// Issue 525, AC-1 (docs/DESIGN.md, "Behaviour"): onboarding's disabled primary button looks like
// its disabled default button: label in --color-label-tertiary, no accent fill, and no change on
// hover or press.
test('onboarding-disabled-primary', async ({ page }) => {
  await page.addInitScript(() => { window.__mockOverrides = { onboarding_can_continue: false }; });
  await open(page, 'onboarding.html#welcome', { width: 640, height: 620 });
  const next = page.locator('#next');
  await expect(next).toBeDisabled();
  await page.evaluate(() => {
    const off = document.createElement('button');
    off.id = 'plain-off';
    off.disabled = true;
    off.textContent = 'Off';
    document.querySelector('footer').prepend(off);
  });
  const look = (el) => { const s = getComputedStyle(el); return { bg: s.backgroundColor, border: s.borderColor, color: s.color, opacity: s.opacity }; };
  const plain = await page.locator('#plain-off').evaluate(look);
  const rest = await next.evaluate(look);
  expect(rest).toEqual(plain);
  expect(rest.bg).not.toBe(await token(page, '--color-accent'));
  expect(rest.color).toBe(await token(page, '--color-label-tertiary'));
  await next.hover();
  expect(await next.evaluate(look)).toEqual(rest);
  const box = await next.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  expect(await next.evaluate(look)).toEqual(rest);
  await page.mouse.up();
});

// Issue 525, AC-2: the pill card's disabled main button (Copy while an answer is still coming)
// has no accent fill and looks like the card's other disabled button (Paste): the pill's button
// fill, its label in --color-pill-label-tertiary, unchanged when pressed.
test('pill-disabled-main', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 206 });
  await page.evaluate(() => window.__mockEmit('card', { kind: 'answer', thread: 7, title: 'Trip?', text: 'Thinking…', done: false, failed: null, working: false, added: [], turn: 0, used: [] }));
  const copy = page.locator('#card button.main', { hasText: 'Copy' });
  const paste = page.locator('#card button', { hasText: 'Paste' });
  await expect(copy).toBeDisabled();
  await expect(paste).toBeDisabled();
  const look = (el) => { const s = getComputedStyle(el); return { bg: s.backgroundColor, color: s.color, opacity: s.opacity }; };
  const off = await copy.evaluate(look);
  expect(off).toEqual(await paste.evaluate(look));
  expect(off.bg).not.toBe(await token(page, '--color-accent'));
  expect(off.bg).toBe(await token(page, '--color-pill-hover'));
  expect(off.color).toBe(await token(page, '--color-pill-label-tertiary'));
  expect(off.opacity).toBe('1');
  const box = await copy.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  expect(await copy.evaluate(look)).toEqual(off);
  await page.mouse.up();
});

// Issue 516, AC-1 and AC-2: Home's sidebar hint and Chat's composer hint name the user's own
// dictation key (here Right Option) as the bubble's label does (spec 391, R-3); Rust names it
// (`bubble::key_name`). AC-3: a key changed in Settings shows once Settings closes.
test('home-dictation-key', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
      ],
      home_info: { history: true, dictionary: true, unknown_settings: 0, dictation_key: 'Right Option' },
    };
  });
  await open(page, 'home.html#chat');
  const sidebar = page.locator('nav .hint');
  await expect(sidebar).toHaveText('Hold Right Option to dictate. Say "Hyper, …" for a command.');
  await expect(page.locator('#page-chat .hint', { hasText: 'to dictate' })).toHaveText('↵ to send · ⇧↵ for a new line · hold Right Option to dictate');
  await page.evaluate(() => window.openSettings('shortcuts'));
  await page.evaluate(() => { window.__mockOverrides.home_info = { ...window.__mockOverrides.home_info, dictation_key: '⌃⌥Space' }; });
  await page.evaluate(() => window.closeSettings());
  await expect(sidebar).toHaveText('Hold ⌃⌥Space to dictate. Say "Hyper, …" for a command.');
});

// Spec 271 R-18, #1161: an answer's links are the ones in the table the native panel's test reads
// too (`chat-links.json`): no sentence's `.`, `,`, `:`, `;`, `?` or `!` at a link's end, and a click
// opens the link without it.
test('home-chat-links', async ({ page }) => {
  const fs = await import('node:fs');
  const table = JSON.parse(fs.readFileSync(new URL('../web/src/lib/pieces/chat-links.json', import.meta.url), 'utf8'));
  await page.addInitScript((cases) => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
      ],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: [{ id: 1, started_ms: now, updated_ms: now, question: 'Links', turns: cases.length }],
      chat_turns: () => cases.map((c, i) => ({ id: i + 1, asked_ms: now, question: `Case ${i + 1}`, answer: c.text, state: 'answered', message: null, model: 'fake', has_audio: false })),
    };
  }, table.cases);
  await open(page, 'home.html#chat');
  const answers = page.locator('#page-chat .answer');
  await expect(answers).toHaveCount(table.cases.length);
  for (const [i, c] of table.cases.entries()) {
    const links = answers.nth(i).locator('a');
    expect(await links.allTextContents(), JSON.stringify(c.text)).toEqual(c.links);
    expect(await links.evaluateAll((all) => all.map((a) => a.getAttribute('href'))), JSON.stringify(c.text)).toEqual(c.links);
    // The words around the links stay as they were, the sentence's full stop with them.
    expect(await answers.nth(i).evaluate((p) => p.textContent)).toBe(c.text);
  }
  const agenda = table.cases.findIndex((c) => c.text.endsWith('/agenda.'));
  await answers.nth(agenda).locator('a').click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_open_link').map((c) => c.args.url))).toEqual(['https://example.com/agenda']);
});

// Spec 271, slice 5 (AC-5, AC-6, AC-9 render half, AC-10 page line): Chat in Home, second with
// the preview. Threads by day, newest first; search ignores case and accents; an answer is
// plain text, never HTML; a full thread asks for a new question; Keep chats off says so.
test('home-chat', async ({ page, baseURL }) => {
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
    if (!r.url().startsWith(`${baseURL}/`)) outside.push(r.url());
  });
  await open(page, 'home.html#chat');
  await expect(page.locator('nav a[data-id="chat"]')).toContainText('Chat');
  // Layout amendment of 5 December 2026 (L-1, L-2): no list of chats beside Home's sidebar; it
  // opens from the Chats button.
  await expect(page.locator('#page-chat [role="listbox"]')).toHaveCount(0);
  await page.locator('#chat-list-button').click();
  const list = page.locator('#page-chat [role="listbox"]');
  await expect(list.locator('h2').first()).toHaveText(/Today/);
  await expect(list.locator('.thread').first()).toContainText('¿Cuándo es el dentista?');
  await page.keyboard.press('Escape');
  await expect(list).toHaveCount(0);
  await expect(page.locator('#chat-list-button')).toBeFocused();
  // Plain text, never HTML: the tag shows as text and nothing runs; the link is a link.
  const answer = page.locator('#page-chat .answer').first();
  await expect(answer).toContainText('<img src=x onerror=');
  await expect(answer.locator('img')).toHaveCount(0);
  await expect(answer.locator('a')).toHaveText('https://example.com/cita');
  expect(await page.evaluate(() => window.__xss)).toBeUndefined();
  // Review of PR 348: a link opens through Chat's own command (web links only).
  await answer.locator('a').click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_open_link').map((c) => c.args.url))).toEqual(['https://example.com/cita']);
  await expect(page.locator('#chat-not-kept')).toContainText('Chats are not kept');
  // Search folds case and accents.
  await page.locator('#chat-list-button').click();
  await page.locator('#chat-search input').fill('DENTISTA manana');
  await expect(list.locator('.thread')).toHaveCount(1);
  await page.locator('#chat-search input').fill('');
  await expect(list.locator('.thread')).toHaveCount(2);
  // The list with its search, over the page (L-2).
  await expect(page).toHaveScreenshot('home-chat-list.png');
  expect(await layoutProblems(page, '#page-chat .popover')).toEqual([]);
  // Arrows and ↵ open a chat from the search field; the list closes (L-2).
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(list).toHaveCount(0);
  // A thread of 20 turns takes no more; the newest turn is in view (L-3).
  await expect(page.locator('#page-chat .ask .note')).toHaveText('Start a new question to keep going');
  await expect(page.locator('#page-chat textarea')).toHaveCount(0);
  await expect(page.locator('#page-chat .answer', { hasText: 'Answer 20' })).toBeInViewport();
  await expect(page).toHaveScreenshot('home-chat.png');
  expect(await layoutProblems(page)).toEqual([]);
  // The conversation has most of the width: at 900 points its column is the whole content area,
  // and at 1400 it stays a readable 720 points, centred (L-3).
  const column = () => page.locator('#page-chat .column').boundingBox();
  expect((await column()).width).toBeGreaterThan(600);
  await page.setViewportSize({ width: 1400, height: 800 });
  await expect.poll(async () => (await column()).width).toBe(720);
  const main = await page.locator('#main').boundingBox();
  const c = await column();
  expect(Math.abs(c.x + c.width / 2 - (main.x + main.width / 2))).toBeLessThan(12);
  await expect(page).toHaveScreenshot('home-chat-wide.png');
  expect(await layoutProblems(page)).toEqual([]);
  // New question: the page offers the recent chats and the field (L-4).
  await page.keyboard.press('Meta+n');
  await expect(page.locator('#page-chat .landing .recent .thread')).toHaveCount(2);
  // By day, like the Chats list: each row the name and the time (owner, 6 December 2026).
  await expect(page.locator('#page-chat .landing .recent h2')).toHaveText(['Today', 'Yesterday']);
  await expect(page.locator('#page-chat .landing .recent .thread .time').first()).toHaveText('10:29');
  await expect(page.locator('#page-chat textarea')).toHaveAttribute('placeholder', 'Ask a question');
  await expect(page).toHaveScreenshot('home-chat-new.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.locator('#page-chat .landing .recent .thread', { hasText: 'Peru' }).click();
  await expect(page.locator('#page-chat .ask .note')).toHaveText('Start a new question to keep going');
  await page.setViewportSize({ width: 900, height: 600 });
  expect(outside).toEqual([]);
  // Leaving the page lets go of the open thread (with Keep chats off it goes, R-20).
  await page.locator('nav a[data-id="history"]').click();
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_close').map((c) => c.args.thread))).toContain(1);
});

// Spec 381 slice 5 (AC-14, AC-19; R-22, R-27): a mail thread in Chat is named by its sender and
// subject in the list, and its summary and follow-ups show as plain text: a tag, a Markdown link
// and a web address stay text, with no live link. Invented data only.
test('home-chat-mail', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const threads = [
      { id: 5, started_ms: now - 60000, updated_ms: now - 60000, question: 'summarize the mail from Alex', turns: 2, title: 'Alex Rivera · Invoice 1042', mail: true },
      { id: 1, started_ms: now - 3600000, updated_ms: now - 3600000, question: 'What is the capital of Peru?', turns: 1, title: null, mail: false },
    ];
    const turn = (id, question, answer, mail = false) => ({ id, asked_ms: now, question, answer, state: 'answered', message: null, model: 'fake', has_audio: false, mail });
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
      ],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: threads,
      // A search that leaves the open mail thread out of the list (security review of PR 521).
      chat_search: () => threads.filter((t) => !t.mail),
      chat_turns: ({ thread }) => thread === 5
        ? [
          turn(51, 'summarize the mail from Alex', 'Alex asks you to confirm the payment date of invoice 1042. <b>Pay here</b>: [portal](https://pay.example.test/1042) https://pay.example.test/1042', true),
          turn(52, 'draft a response', 'Draft saved in Gmail', true),
        ]
        : [turn(11, 'What is the capital of Peru?', 'Lima. https://example.com/peru')],
    };
  });
  await open(page, 'home.html#chat/5');
  // The list of chats is the Chats pop-up (spec 271, L-2).
  await page.locator('#chat-list-button').click();
  const list = page.locator('#page-chat [role="listbox"]');
  await expect(list.locator('.thread').first()).toContainText('Alex Rivera · Invoice 1042');
  await expect(list.locator('.thread.on')).toContainText('Alex Rivera · Invoice 1042');
  await page.keyboard.press('Escape');
  await expect(list).toHaveCount(0);
  const answer = page.locator('#page-chat .answer').first();
  await expect(answer).toContainText('<b>Pay here</b>: [portal](https://pay.example.test/1042)');
  await expect(answer.locator('a, b')).toHaveCount(0);
  await expect(page.locator('#page-chat .answer').nth(1)).toHaveText('Draft saved in Gmail');
  // R-23a: a draft's line offers no Regenerate or Switch model.
  await expect(page.locator('#page-chat .turns button', { hasText: 'Regenerate' })).toHaveCount(0);
  await expect(page).toHaveScreenshot('home-chat-mail.png');
  expect(await layoutProblems(page)).toEqual([]);
  // A search that leaves the open mail thread out of the list changes nothing in it: still no
  // live link and no Regenerate (the flag comes from the thread's own turns).
  await page.locator('#chat-list-button').click();
  await page.locator('#chat-search input').fill('Peru');
  await expect(list.locator('.thread')).toHaveCount(1);
  await expect(answer.locator('a, b')).toHaveCount(0);
  await expect(page.locator('#page-chat .turns button', { hasText: 'Regenerate' })).toHaveCount(0);
  await page.locator('#chat-search input').fill('');
  // The cleared search reloads the list after its debounce and moves the rows; wait for it, or
  // the click lands on a row that moved (#601).
  await expect(list.locator('.thread')).toHaveCount(2);
  // Another thread keeps its links (spec 271, R-18).
  await list.locator('.thread', { hasText: 'Peru' }).click();
  await expect(page.locator('#page-chat .answer a')).toHaveText('https://example.com/peru');
});

// How an answer says when what it used was: the texts `agent_calendar.rs` checks against the code's.
const usedWhen = JSON.parse(readFileSync(new URL('../web/src/lib/pieces/used-when.json', import.meta.url), 'utf8'));

// Spec 922 AC-15 (R-21, R-22, R-30): in Chat, the agent's step and its answer are plain text, in its
// own thread and in a new one: a tag, an image and an address stay text, nothing is fetched, and
// only what the answer used opens, by its place in the list. No Switch model. Invented data only.
test('agent_answer_is_plain', async ({ page }) => {
  await page.addInitScript((when) => (window.__when = when), usedWhen);
  const outside = [];
  page.on('request', (r) => { if (r.url().includes('example.test')) outside.push(r.url()); });
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const said = 'On Monday 2 November. <img src="https://evil.example.test/a.png"> ![x](https://evil.example.test/b.png) https://evil.example.test/c';
    const question = 'When did I last have lunch with Lucía Prado?';
    const turn = (id) => ({
      id, asked_ms: now, question, answer: said, note: 'I could not read this calendar: work.', state: 'answered', message: null, model: 'fake', has_audio: false, mail: false, agent: window.__marked !== false,
      used: [
        { title: 'Lunch with Lucía Prado', ...window.__when.overnight, opens: true },
        { title: 'A lunch with a very long name that says who came, what they ate, where it was and what it was for', ...window.__when.days, opens: false },
      ],
    });
    window.__mockOverrides = {
      home_sections: [{ id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' }],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: () => [{ id: 7, started_ms: now, updated_ms: now, question, turns: 1, title: null, mail: true }],
      chat_turns: ({ thread }) => [turn(thread * 10)],
      chat_ask: () => new Promise((resolve) => { window.__finish = () => resolve(8); }),
    };
  });
  await open(page, 'home.html#chat/7');
  const turns = page.locator('#page-chat .turns');
  const plain = async (words) => {
    await expect(turns.locator('.answer').last()).toContainText(words);
    await expect(turns.locator('.answer img, .answer a')).toHaveCount(0);
  };
  await plain('![x](https://evil.example.test/b.png) https://evil.example.test/c');
  await expect(turns.locator('button', { hasText: 'Switch model' })).toHaveCount(0);
  await expect(turns.locator('.used')).toContainText('What Hyper used');
  const rows = turns.locator('.used button');
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toContainText('Fri 20 Nov, 22:00 – Sat 21 Nov, 06:00');
  await expect(rows.nth(1)).toBeDisabled();
  // Review of PR 1430: HyperMe's own line shows under the answer, and Copy leaves it out.
  await expect(turns.locator('.answer')).toContainText('/c\n\nI could not read this calendar: work.', { useInnerText: true });
  await page.evaluate(() => { navigator.clipboard.writeText = async (text) => { window.__copied = text; }; });
  await turns.getByRole('button', { name: 'Copy' }).click();
  expect(await page.evaluate(() => window.__copied)).toMatch(/evil\.example\.test\/c$/);
  await expect(page).toHaveScreenshot('home-chat-agent.png');
  expect(await layoutProblems(page)).toEqual([]);
  await rows.nth(0).click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_open_used').map((c) => c.args))).toEqual([{ thread: 7, turn: 70, at: 0 }]);

  // A new thread: what streams is plain before the page knows whose thread it is.
  await page.keyboard.press('Meta+n');
  await page.locator('#page-chat textarea').fill('When did I last have lunch with Lucía Prado?');
  await page.locator('#page-chat textarea').press('Enter');
  await page.evaluate(() => window.__mockEmit('chat://progress', [8, 'Looking at your calendar\n']));
  await plain('Looking at your calendar');
  await page.evaluate(() => window.__mockEmit('chat://progress', [8, 'Looking at https://evil.example.test/d <img src="https://evil.example.test/e.png">']));
  await plain('Looking at https://evil.example.test/d <img');
  await page.evaluate(() => window.__finish());
  await expect(turns.locator('.used')).toBeVisible();
  await plain('https://evil.example.test/c');

  // What streams is plain in every chat; the mark is what keeps the answer plain once it is kept.
  // Without it the same answer has links, so the checks above see the mark.
  await page.addInitScript(() => (window.__marked = false));
  await page.goto('about:blank');
  await open(page, 'home.html#chat/7');
  await expect(turns.locator('.answer a')).toHaveCount(3);
  expect(outside).toEqual([]);
});

// Spec 381 slice 5 (AC-14, R-21): two threads fit "summarize the mail from Alex": the card shows
// both by sender and subject, keyed 1 and 2, and a pick sends only its number.
test('pill-mail-choose', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 160 });
  await page.evaluate(() => window.__mockEmit('card', {
    kind: 'command', serial: 9, step: 'choose', title: 'Which mail?', lines: [],
    options: ['Alex Rivera · Invoice 1042', 'Alex Rivera · Lunch on Friday'],
    main: null, second: null, attention: null, similar: [], note: null, draft: null,
  }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#card h1')).toHaveText('Which mail?');
  await expect(page.locator('#card')).toContainText('Alex Rivera · Lunch on Friday');
  await expect(page).toHaveScreenshot('pill-mail-choose.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.locator('#card button', { hasText: 'Invoice 1042' }).click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((i) => i.cmd === 'card_command_pick').map((i) => i.args))).toEqual([{ serial: 9, n: 1 }]);
});

// L-3, L-4, review of PR 511: a new question asked with no thread open keeps its streaming answer
// in view once its thread is known; the landing never comes back mid-answer.
test('home-chat-new-question-streams', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const old = [{ id: 1, started_ms: now - 3600000, updated_ms: now - 3600000, question: 'Capital of Peru?', turns: 1 }];
    const asked = { id: 2, started_ms: now, updated_ms: now, question: 'When is the offsite?', turns: 1 };
    window.__mockOverrides = {
      home_sections: [{ id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' }],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: () => (window.__answered ? [asked, ...old] : old),
      chat_turns: ({ thread }) => [{ id: thread * 10, asked_ms: now, question: thread === 2 ? asked.question : 'Capital of Peru?', answer: thread === 2 ? 'At the lake, Friday' : 'Lima', state: 'answered', message: null, model: 'fake', has_audio: false }],
      chat_ask: () => new Promise((resolve) => { window.__finish = () => { window.__answered = true; resolve(2); }; }),
    };
  });
  await open(page, 'home.html#chat', { width: 900, height: 600 });
  await expect(page.locator('#page-chat .answer')).toHaveText('Lima');
  await page.keyboard.press('Meta+n');
  await expect(page.locator('#page-chat .landing')).toBeVisible();
  await page.locator('#page-chat textarea').fill('When is the offsite?');
  await page.locator('#page-chat textarea').press('Enter');
  await expect(page.locator('#page-chat .landing')).toHaveCount(0);
  await expect(page.locator('#page-chat .turns')).toContainText('When is the offsite?');
  // The first progress names the new thread: the answer keeps streaming in view.
  await page.evaluate(() => window.__mockEmit('chat://progress', [2, 'At the lake']));
  await expect(page.locator('#page-chat .turns .answer').last()).toHaveText('At the lake');
  await page.evaluate(() => window.__mockEmit('chat://progress', [2, 'At the lake, Fri']));
  await expect(page.locator('#page-chat .turns .answer').last()).toHaveText('At the lake, Fri');
  await expect(page.locator('#page-chat .landing')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'New question (⌘N)' })).toBeEnabled();
  // Done: the thread opens with its saved answer.
  await page.evaluate(() => window.__finish());
  await expect(page.locator('#page-chat .turns .answer')).toHaveText('At the lake, Friday');
  await expect(page.locator('#page-chat .landing')).toHaveCount(0);
});

// Issue 644 AC-2 (review of PR 649): a mail summary typed in a new Chat whose card shows instead
// of an answer (a choice, no match) comes back as no thread: nothing says "Answer ready", no
// error shows, and the page stays on New question.
test('home-chat-typed-mail-card-announces-nothing', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const old = [{ id: 1, started_ms: now - 3600000, updated_ms: now - 3600000, question: 'Capital of Peru?', turns: 1 }];
    window.__mockOverrides = {
      home_sections: [{ id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' }],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: old,
      chat_turns: () => [{ id: 10, asked_ms: now, question: 'Capital of Peru?', answer: 'Lima', state: 'answered', message: null, model: 'fake', has_audio: false }],
      chat_ask: () => new Promise((resolve) => { window.__finish = () => resolve(null); }),
    };
  });
  await open(page, 'home.html#chat', { width: 900, height: 600 });
  await expect(page.locator('#page-chat .answer')).toHaveText('Lima');
  await page.keyboard.press('Meta+n');
  await page.locator('#page-chat textarea').fill('resume el correo de Northwind');
  await page.locator('#page-chat textarea').press('Enter');
  const reloads = () => page.evaluate(() => window.__mockInvokes.filter((i) => i.cmd === 'chat_threads').length);
  const before = await reloads();
  await page.evaluate(() => window.__finish());
  await expect.poll(reloads).toBeGreaterThan(before);
  await expect(page.locator('#page-chat p.sr[aria-live]')).toHaveText('');
  await expect(page.locator('#page-chat .landing')).toBeVisible();
  await expect(page.locator('#page-chat textarea')).toHaveValue('');
});

// L-2, L-4, review of PR 511: ↵ right after a search was sent, before it answers, opens a row of
// that search, not of the list before it; New question's recent chats stay unfiltered meanwhile.
test('home-chat-list-enter-waits-for-search', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const words = ['dentist', 'Peru', 'invoice', 'flight', 'standup', 'garden', 'piano'];
    const threads = words.map((w, i) => ({ id: i + 1, started_ms: now - i * 3600000, updated_ms: now - i * 3600000, question: `About the ${w}`, turns: 1 }));
    window.__mockOverrides = {
      home_sections: [{ id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' }],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: threads,
      // The search answers only when the test lets it.
      chat_search: ({ query }) => new Promise((resolve) => {
        window.__answerSearch = () => resolve(threads.filter((t) => t.question.toLowerCase().includes(query.trim().toLowerCase())));
      }),
      chat_turns: ({ thread }) => [{ id: thread * 10, asked_ms: now, question: threads[thread - 1].question, answer: `Answer ${thread}`, state: 'answered', message: null, model: 'fake', has_audio: false }],
    };
  });
  await open(page, 'home.html#chat', { width: 900, height: 600 });
  await expect(page.locator('#page-chat .answer')).toHaveText('Answer 1');
  await page.keyboard.press('Meta+n');
  await expect(page.locator('#page-chat .landing .recent .thread')).toHaveCount(5);
  await page.locator('#page-chat .landing .all').click();
  await page.locator('#chat-search input').pressSequentially('piano');
  // The search of the whole word is sent and has not answered.
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((i) => i.cmd === 'chat_search').at(-1)?.args?.query)).toBe('piano');
  await page.keyboard.press('Enter');
  await page.evaluate(() => window.__answerSearch());
  await expect(page.locator('#page-chat .answer')).toHaveText('Answer 7');
  // The recent chats behind a search keep every chat.
  await page.keyboard.press('Meta+n');
  await page.locator('#chat-list-button').click();
  await page.locator('#chat-search input').pressSequentially('garden');
  // Each key sends a search and only the newest one's answer is shown: wait for the search of the
  // whole word, or the answer goes to an older one and is dropped (it timed out on a slower Mac).
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((i) => i.cmd === 'chat_search').at(-1)?.args?.query)).toBe('garden');
  await page.evaluate(() => window.__answerSearch());
  await expect(page.locator('#page-chat [role="listbox"] [role="option"]')).toHaveCount(1);
  await expect(page.locator('#page-chat .landing .recent .thread')).toHaveCount(5);
  await expect(page.locator('#page-chat .landing .recent .thread').first()).toContainText('About the dentist');
});

// #1098: a menu whose only item is destructive (Chat's "Delete chat…") draws no separator above
// it; a separator only sits between items.
test('home-chat-more-menu-no-lone-separator', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
      ],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: [{ id: 1, started_ms: now - 60000, updated_ms: now - 60000, question: 'Capital of Peru?', turns: 1 }],
      chat_turns: [{ id: 11, asked_ms: now, question: 'Capital of Peru?', answer: 'Lima.', state: 'answered', message: null, model: 'fake', has_audio: false }],
    };
  });
  await open(page, 'home.html#chat/1', { width: 720, height: 480 });
  await expect(page.locator('#page-chat .answer').first()).toHaveText('Lima.');
  await page.getByRole('button', { name: 'More actions for this chat' }).click();
  const item = page.getByRole('menu', { name: 'Chat actions' }).getByRole('menuitem', { name: 'Delete chat…' });
  await expect(item).toBeVisible();
  expect(await item.evaluate((el) => getComputedStyle(el, '::before').borderTopStyle)).toBe('none');
  expect(await item.evaluate((el) => parseFloat(getComputedStyle(el).marginTop))).toBe(0);
  await page.keyboard.press('Escape');
});

// Spec 391, AC-13 (R-29), review of PR 398: ⌘O on an answer card opens Home at that thread by
// its id (`#chat/1`) even when a newer typed thread exists; opens it afresh when the address
// already names it; an id no longer listed opens the newest; a card answer that finished after
// it was opened here is read again.
test('home-chat-thread', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const threads = [
      { id: 2, started_ms: now - 60000, updated_ms: now - 60000, question: 'Typed later', turns: 1 },
      { id: 1, started_ms: now - 120000, updated_ms: now - 120000, question: 'Capital of Peru?', turns: 1 },
    ];
    const turn = (id, question, answer) => ({ id, asked_ms: now, question, answer, state: 'answered', message: null, model: 'fake', has_audio: false });
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
        { id: 'history', title: 'History', page: 'home.html', shortcut: '⌘3' },
      ],
      chat_info: { keep_chats: false, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: threads,
      chat_turns: ({ thread }) => thread === 2 ? [turn(21, 'Typed later', 'Newer.')] : [turn(11, 'Capital of Peru?', 'Lima.')],
    };
  });
  const turnsAsked = (id) => page.evaluate((id) => window.__mockInvokes.filter((c) => c.cmd === 'chat_turns' && c.args.thread === id).length, id);
  await open(page, 'home.html#chat/1');
  const list = page.locator('#page-chat [role="listbox"]');
  // The list of chats opens from the Chats button (layout amendment, L-2).
  const showList = () => page.locator('#chat-list-button').click();
  await showList();
  await expect(list.locator('.thread.on')).toContainText('Capital of Peru?');
  await expect(page.locator('#page-chat .answer').first()).toHaveText('Lima.');
  // The user goes to the newer thread; a later card of thread 1 opens it again, with the same
  // address, and the thread left goes as R-20 says with Keep chats off.
  await list.locator('.thread', { hasText: 'Typed later' }).click();
  await expect(page.locator('#page-chat .answer').first()).toHaveText('Newer.');
  await page.evaluate(() => window.openAt('chat/1'));
  await showList();
  await expect(list.locator('.thread.on')).toContainText('Capital of Peru?');
  await expect(page.locator('#page-chat .answer').first()).toHaveText('Lima.');
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_close').map((c) => c.args.thread))).toContain(2);
  // The card's answer finished after it was opened here: Chat reads the thread again.
  const before = await turnsAsked(1);
  await page.evaluate(() => window.__mockEmit('home://refresh', 'chat/2'));
  await page.evaluate(() => window.__mockEmit('home://refresh', 'chat/1'));
  await expect.poll(() => turnsAsked(1)).toBe(before + 1);
  // An id no longer listed opens the newest thread.
  await page.evaluate(() => window.openAt('chat/99'));
  await showList();
  await expect(list.locator('.thread.on')).toContainText('Typed later');
  expect(await layoutProblems(page, '#page-chat .popover')).toEqual([]);
  await page.keyboard.press('Escape');
  expect(await layoutProblems(page)).toEqual([]);
});

// Spec 1049 R-12, AC-7: a double-click on a dictation in the quick panel opens History at it by
// its id (`#history/2`), selected; an open Home moves again to another one through `openAt`, as
// Rust's move script asks (`home::move_script`).
test('home-history-at-dictation', async ({ page }) => {
  await open(page, 'home.html#history/2');
  await expect(page.locator('.row[data-id="2"]')).toHaveClass(/sel/);
  await page.evaluate(() => window.openAt('history/3'));
  await expect(page.locator('.row[data-id="3"]')).toHaveClass(/sel/);
  await expect(page.locator('.row[data-id="2"]')).not.toHaveClass(/sel/);
});

// Issue 400, AC-1 and AC-2: ⌘O on an answer card naming a thread outside the newest 200 opens
// that thread, selected in the list, fetched by its id; the list still asks for 200 rows, never
// more. A thread already deleted opens the newest, as before.
test('home-chat-thread-past-200', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    // 250 threads, newest first: id 250 is the newest, id 1 the oldest.
    const all = Array.from({ length: 250 }, (_, i) => {
      const id = 250 - i;
      return { id, started_ms: now - (i + 1) * 60000, updated_ms: now - (i + 1) * 60000, question: `Question ${id}`, turns: 1 };
    });
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
      ],
      chat_threads: ({ limit }) => all.slice(0, Math.min(limit, 200)),
      chat_thread: ({ thread }) => all.find((t) => t.id === thread) ?? null,
      chat_turns: ({ thread }) => all.some((t) => t.id === thread)
        ? [{ id: thread * 10, asked_ms: now, question: `Question ${thread}`, answer: `Answer ${thread}`, state: 'answered', message: null, model: 'fake', has_audio: false }]
        : [],
    };
  });
  const list = page.locator('#page-chat [role="listbox"]');
  const showList = () => page.locator('#chat-list-button').click();
  // AC-1: thread 7 is the 244th newest, past the page of 200.
  await open(page, 'home.html#chat/7');
  await expect(page.locator('#page-chat .answer').first()).toHaveText('Answer 7');
  await showList();
  await expect(list.locator('.thread.on')).toHaveCount(1);
  await expect(list.locator('.thread.on')).toContainText('Question 7');
  const limits = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_threads').map((c) => c.args.limit));
  expect(limits.length).toBeGreaterThan(0);
  expect(limits.every((n) => n === 200)).toBe(true);
  // A search closed reloads the newest 200: the open thread stays listed, selected.
  await page.locator('#chat-search input').fill('Question 3');
  await page.keyboard.press('Escape');
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_threads').length)).toBeGreaterThan(limits.length);
  await showList();
  await expect(list.locator('.thread.on')).toContainText('Question 7');
  // Review of PR 771 by the verifier: picking another thread drops the older row at once, so
  // the list is the newest 200 again, without waiting for a reload.
  await list.locator('.thread', { hasText: /^Question 250\b/ }).click();
  await expect(page.locator('#page-chat .answer').first()).toHaveText('Answer 250');
  await showList();
  await expect(list.locator('.thread.on')).toContainText('Question 250');
  await expect(list.locator('.thread', { hasText: /^Question 7\b/ })).toHaveCount(0);
  await expect(list.locator('.thread')).toHaveCount(200);
  await page.keyboard.press('Escape');
  // AC-2: a thread already deleted opens the newest.
  await page.evaluate(() => window.openAt('chat/9999'));
  await expect(page.locator('#page-chat .answer').first()).toHaveText('Answer 250');
  await showList();
  await expect(list.locator('.thread.on')).toContainText('Question 250');
  await expect(list.locator('.thread', { hasText: /^Question 7\b/ })).toHaveCount(0);
});

// Review of PR 771 by the verifier: an older thread that a follow-up made one of the newest is an
// ordinary row from then on, so going to another thread keeps it listed, first.
test('home-chat-thread-past-200-follow-up', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const all = Array.from({ length: 250 }, (_, i) => {
      const id = 250 - i;
      return { id, started_ms: now - (i + 1) * 60000, updated_ms: now - (i + 1) * 60000, question: `Question ${id}`, turns: 1 };
    });
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
      ],
      chat_threads: ({ limit }) => all.slice(0, Math.min(limit, 200)),
      chat_thread: ({ thread }) => all.find((t) => t.id === thread) ?? null,
      chat_turns: ({ thread }) => all.some((t) => t.id === thread)
        ? [{ id: thread * 10, asked_ms: now, question: `Question ${thread}`, answer: `Answer ${thread}`, state: 'answered', message: null, model: 'fake', has_audio: false }]
        : [],
      // A follow-up makes its thread the newest.
      chat_ask: ({ thread }) => {
        const at = all.findIndex((t) => t.id === thread);
        const [row] = all.splice(at, 1);
        all.unshift({ ...row, updated_ms: now, turns: row.turns + 1 });
        return thread;
      },
    };
  });
  const list = page.locator('#page-chat [role="listbox"]');
  const showList = () => page.locator('#chat-list-button').click();
  await open(page, 'home.html#chat/7');
  await expect(page.locator('#page-chat .answer').first()).toHaveText('Answer 7');
  const field = page.getByPlaceholder('Ask a follow-up');
  await field.fill('And then?');
  await field.press('Enter');
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_threads').length)).toBe(2);
  await showList();
  await list.locator('.thread', { hasText: /^Question 250\b/ }).click();
  await expect(page.locator('#page-chat .answer').first()).toHaveText('Answer 250');
  await showList();
  await expect(list.locator('.thread').first()).toContainText('Question 7');
  await expect(list.locator('.thread')).toHaveCount(200);
});

// Spec 12 AC-97 (R-130): a follow-up whose chat was deleted meanwhile: the page says what it is told, and
// the words are in the field again.
test('home-chat-follow-up-in-a-deleted-chat', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    window.__mockOverrides = {
      home_sections: [{ id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' }],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: [{ id: 7, started_ms: now, updated_ms: now, question: 'Who leads?', turns: 1 }],
      chat_turns: [{ id: 70, asked_ms: now, question: 'Who leads?', answer: 'Ana', state: 'answered', message: null, model: 'fake', has_audio: false }],
      chat_ask: () => { throw 'Its chat was deleted'; },
    };
  });
  await open(page, 'home.html#chat/7');
  await expect(page.locator('#page-chat .answer')).toHaveText('Ana');
  const field = page.getByPlaceholder('Ask a follow-up');
  await field.fill('And who sells?');
  await field.press('Enter');
  await expect(page.locator('#page-chat [role="alert"]')).toHaveText('Its chat was deleted');
  await expect(field).toHaveValue('And who sells?');
});

// Layout amendment of spec 271 (L-2, L-4, L-5; review of PR 511): with more than five chats New
// question offers All chats…; the list is a combobox over a listbox; Tab or a click outside closes
// it, ↑ wraps, ↵ right after typing opens a row of what was typed, ⌘N closes it; the field grows to
// six lines, no more; and at 720 by 480 nothing runs out of its box.
test('home-chat-list-keys', async ({ page }) => {
  await page.addInitScript(() => {
    const now = Date.UTC(2026, 10, 27, 9, 30);
    const words = ['dentist', 'Peru', 'invoice', 'flight', 'standup', 'garden', 'piano'];
    const threads = words.map((w, i) => ({ id: i + 1, started_ms: now - i * 3600000, updated_ms: now - i * 3600000, question: `About the ${w}`, turns: 1 }));
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
        { id: 'history', title: 'History', page: 'home.html', shortcut: '⌘3' },
      ],
      chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
      chat_threads: threads,
      chat_search: ({ query }) => threads.filter((t) => t.question.toLowerCase().includes(query.trim().toLowerCase())),
      chat_turns: ({ thread }) => [{ id: thread * 10, asked_ms: now, question: threads[thread - 1].question, answer: `Answer ${thread}`, state: 'answered', message: null, model: 'fake', has_audio: false }],
    };
  });
  await open(page, 'home.html#chat');
  const button = page.locator('#chat-list-button');
  const list = page.locator('#page-chat [role="listbox"]');
  const search = page.locator('#chat-search input');
  await expect(page.locator('#page-chat .answer')).toHaveText('Answer 1');

  // A combobox over a listbox, the active row named by aria-activedescendant.
  await button.click();
  await expect(search).toHaveAttribute('role', 'combobox');
  await expect(search).toHaveAttribute('aria-controls', 'chat-options');
  await expect(list.locator('[role="option"]')).toHaveCount(7);
  await expect(search).toHaveAttribute('aria-activedescendant', 'chat-option-0');
  await expect(list.locator('#chat-option-0')).toHaveAttribute('aria-selected', 'true');
  // ↑ from the first row wraps to the last.
  await page.keyboard.press('ArrowUp');
  await expect(search).toHaveAttribute('aria-activedescendant', 'chat-option-6');
  await page.keyboard.press('ArrowDown');
  await expect(search).toHaveAttribute('aria-activedescendant', 'chat-option-0');
  // A click on a day label keeps the list; a click outside closes it.
  await list.locator('h2').first().click();
  await expect(list).toHaveCount(1);
  await page.locator('#page-chat h1').click();
  await expect(list).toHaveCount(0);
  // Tab out of the search closes the list too, so Esc never meets a list left open.
  await button.click();
  await page.keyboard.press('Tab');
  await expect(list).toHaveCount(0);
  // ↵ right after typing waits for the search: it opens the chat typed, not the old first row.
  await button.click();
  await search.pressSequentially('piano');
  await page.keyboard.press('Enter');
  await expect(list).toHaveCount(0);
  await expect(page.locator('#page-chat .answer')).toHaveText('Answer 7');
  // ⌘N closes an open list and starts a new question; more than five chats offer All chats….
  await button.click();
  await page.keyboard.press('Meta+n');
  await expect(list).toHaveCount(0);
  await expect(page.locator('#page-chat .landing .recent .thread')).toHaveCount(5);
  // Already in a new question: its button rests; the send button is the page's one violet action.
  await expect(page.getByRole('button', { name: 'New question (⌘N)' })).toBeDisabled();
  await page.locator('#page-chat .landing .all').click();
  await expect(list.locator('[role="option"]')).toHaveCount(7);
  await page.keyboard.press('Escape');
  await expect(button).toBeFocused();

  // The field grows line by line up to six lines, then scrolls.
  const textarea = page.locator('#page-chat textarea');
  const one = (await textarea.boundingBox()).height;
  await textarea.fill('1\n2\n3');
  await textarea.dispatchEvent('input');
  const three = (await textarea.boundingBox()).height;
  expect(three).toBeGreaterThan(one);
  await textarea.fill(Array.from({ length: 12 }, (_, i) => `line ${i}`).join('\n'));
  await textarea.dispatchEvent('input');
  const six = await textarea.evaluate((el) => {
    const s = getComputedStyle(el);
    return 6 * parseFloat(s.lineHeight) + parseFloat(s.paddingTop) + parseFloat(s.paddingBottom);
  });
  await expect.poll(async () => Math.round((await textarea.boundingBox()).height)).toBe(Math.round(six));

  // Home's minimum window: nothing runs out of its box, the list stays inside the window.
  await textarea.fill('');
  await textarea.dispatchEvent('input');
  await page.setViewportSize({ width: 720, height: 480 });
  await page.locator('#page-chat .landing .recent .thread').first().click();
  expect(await layoutProblems(page)).toEqual([]);
  await button.click();
  const box = await page.locator('#page-chat .popover').boundingBox();
  expect(box.y + box.height).toBeLessThanOrEqual(480);
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(await layoutProblems(page, '#page-chat .popover')).toEqual([]);
  await expect(page).toHaveScreenshot('home-chat-narrow.png');
  // At every size the list's right edge lines up with the Chats button's, and it opens below the
  // header's buttons, never over them (style coordinator, PR 511).
  for (const size of [{ width: 720, height: 480 }, { width: 900, height: 600 }, { width: 1400, height: 800 }]) {
    await page.setViewportSize(size);
    const b = await button.boundingBox();
    const pop = await page.locator('#page-chat .popover').boundingBox();
    expect(Math.abs(pop.x + pop.width - (b.x + b.width))).toBeLessThan(1);
    for (const control of await page.locator('#page-chat header .tools > *').all()) {
      const c = await control.boundingBox();
      if (c) expect(pop.y).toBeGreaterThanOrEqual(c.y + c.height);
    }
  }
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
  const rows = page.locator('#page-commands .row');
  await expect(page.locator('#page-commands h2').first()).toHaveText(/Today/);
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
  // The sheet keeps its content off its edges, at Home's default size and at its smallest
  // (home.rs, DEFAULT_SIZE and MIN_SIZE), in light and dark (owner's report, 5 December 2026).
  await expect(page).toHaveScreenshot('home-commands-details.png');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
  expect(await edgeProblems(page)).toEqual([]);
  await page.setViewportSize({ width: 720, height: 480 });
  await expect(page).toHaveScreenshot('home-commands-details-small.png');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
  expect(await edgeProblems(page)).toEqual([]);
  // Scrolled to its end, the buttons keep the same inset from the bottom.
  await page.locator('[role="dialog"]').evaluate((d) => (d.scrollTop = d.scrollHeight));
  await expect(page).toHaveScreenshot('home-commands-details-small-end.png');
  expect(await edgeProblems(page)).toEqual([]);
  await page.setViewportSize({ width: 900, height: 600 });
  // The command's own trace, by its row (review of PR 365), not the history id's.
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'command_trace').map((c) => c.args.id))).toEqual([4]);
});

// Spec 12, `learned.md`: an invented knowledge base, whose answers follow the clicks.
const mockKnowledge = (page, more = {}) => page.addInitScript((more) => {
  const at = (day, time) => new Date(`2026-11-${day}T${time}:00+01:00`).getTime();
  const seen = (fact, words, page = null, extra = {}) => ({ fact, words, page, ends: null, against: null, ...extra });
  const chat = (day) => ({ kind: 'chat', title: 'Chat', day: `2026-11-${day}` });
  const waits = (fact, words, said, asks, extra = {}) => ({ page: null, said, source: chat(27), asks, private: false, of_you: false, ...extra, seen: seen(fact, words, extra.page ? 'p1' : null, extra.seen) });
  const learned = (fact, words, page, when, extra = {}) => ({ seen: seen(fact, words, 'p1'), at_ms: when, page, state: 'current', private: false, stays_out: false, said: words.toLowerCase(), source: chat(27), chat: null, names: [], replaced: null, still_on: [], ...extra });
  const state = {
    closed: null, more: false, unread: 0, no_text: [], missing: [], not_gone: [], learns: true,
    pages: [{ id: 'alex1', name: 'Alex Example' }, { id: 'alex2', name: 'Alex Sample' }, { id: 'acme', name: 'Acme' }],
    waiting: [
      waits('w1', 'Kim Sample signs the offer', 'is it Kim Sample who signs the offer on Friday', { what: 'who_is', name: 'Kim Sample', kinds: ['person', 'company', 'project'] }),
      waits('w2', 'Alex reviews the contract before it is signed', 'Alex has to review the contract first', { what: 'whose', title: 'Which Alex?', pages: [{ id: 'alex1', name: 'Alex Example, Acme' }, { id: 'alex2', name: 'Alex Sample, Beta Studio' }] }),
      waits('w3', 'Sam Example is off until the 12th for an operation', 'Sam is off until the 12th for an operation', { what: 'private' }, { page: 'Sam Example', private: true, source: chat(26) }),
      waits('w4', 'Beta Studio\'s offer goes out on Friday', 'since the Beta offer goes out on Friday', { what: 'shown' }, { page: 'Beta Studio', seen: { ends: 'The offer goes out on Thursday' } }),
      waits('w5', 'Sends the report on Mondays', 'now that Alex sends the report on Mondays', { what: 'shown' }, { page: 'Alex Example' }),
      waits('w6', 'Works from Lisbon', 'since Alex works from Lisbon', { what: 'shown' }, { page: 'Alex Example' }),
      waits('w7', 'Runs the pilot', 'now that Alex runs the pilot', { what: 'shown' }, { page: 'Alex Example' }),
    ],
    disagree: [[
      { seen: seen('d1', 'Pays in 30 days', 'acme'), page: 'Acme', said: null, dates: '2026-11-03', told: true, source: null },
      { seen: seen('d2', 'Pays in 60 days', 'acme'), page: 'Acme', said: 'now that Acme pays in 60 days', dates: '2026-11-26', told: false, source: chat(26) },
    ]],
    learned: [
      learned('l1', 'Prefers calls to mail', 'Alex Example', at(27, '08:10'), { source: null, said: 'remember that Alex prefers calls to mail' }),
      learned('l2', 'The launch moves to 20 January', 'Website redesign', at(27, '07:32'), {
        said: 'the launch of the redesign moves to 20 January, so when do we invite people?', chat: 42, replaced: 'The launch is on 12 January',
        names: [{ said: 'the redesign', page: { id: 'web', name: 'Website redesign' }, why: 'the only project that fits' }, { said: 'Alex', page: null, why: null }],
      }),
      learned('l3', 'The launch is on 12 January', 'Website redesign', at(26, '17:05'), { state: 'replaced' }),
      learned('l4', 'Is on leave until March', 'Sam Example', at(26, '16:20'), { source: null, private: true }),
      learned('l5', 'Leads sales at Acme', 'Sam Example', at(26, '09:41'), { state: 'wrong' }),
    ],
    ...more,
  };
  window.__knowledge = state;
  const before = {};
  let undo = 0;
  const did = (what, undoIt = false) => ({ what, undo: undoIt ? undo : null, left: [] });
  const keep = () => (before[++undo] = JSON.stringify([state.waiting, state.disagree, state.learned]));
  const next = (cmd) => (window.__knowledgeSays || {})[cmd];
  window.__mockOverrides = {
    home_sections: ['Home', 'Chat', 'History', 'Commands', 'Dictionary', 'Insights', 'Calendar', 'Knowledge'].map((title, n) => ({ id: title.toLowerCase(), title, page: 'home.html', shortcut: `⌘${n + 1}` })),
    knowledge_waiting: () => state.waiting.length,
    knowledge_view: ({ query, limit, gone }) => {
      const has = (...words) => words.join(' ').toLowerCase().includes(query.toLowerCase());
      const isGone = (f) => f.state === 'deleted';
      const list = state.learned.filter((f) => (!gone || isGone(f)) && has(f.seen.words, f.page, f.said));
      return structuredClone({ ...state, waiting: state.waiting.filter((w) => has(w.seen.words, w.page, w.said)), disagree: query ? [] : state.disagree, learned: list.slice(0, limit), gone: state.learned.filter(isGone).length, more: list.length > limit });
    },
    knowledge_answer: ({ seen: s, answer }) => {
      const says = next('knowledge_answer');
      if (says) return says;
      keep();
      state.waiting = state.waiting.filter((w) => w.seen.fact !== s.fact);
      return did('done', answer.say !== 'keep');
    },
    knowledge_keep_all: ({ seen: list }) => {
      state.waiting = state.waiting.filter((w) => !list.some((s) => s.fact === w.seen.fact));
      return list.length;
    },
    knowledge_act: ({ seen: s, act }) => {
      const says = next('knowledge_act');
      if (says) return says;
      keep();
      const fact = state.learned.find((f) => f.seen.fact === s.fact);
      if (act.act === 'undo') {
        state.learned = state.learned.filter((f) => f !== fact && f.seen.words !== fact.replaced);
        return did('done');
      }
      if (act.act === 'wrong') fact.state = 'wrong';
      if (act.act === 'put_back') {
        fact.state = 'current';
        return did('done');
      }
      if (act.act === 'not_private') Object.assign(fact, { private: false, stays_out: true });
      if (act.act === 'link') fact.names = fact.names.map((n) => (n.said === act.said ? { said: n.said, page: act.to ? { id: act.to, name: 'Alex Sample' } : null, why: null } : n));
      return did('done', act.act !== 'link');
    },
    knowledge_choose: () => { keep(); state.disagree = []; return did('done', true); },
    knowledge_take_back: ({ undo: n }) => {
      const says = next('knowledge_take_back');
      if (says) return says;
      [state.waiting, state.disagree, state.learned] = JSON.parse(before[n]);
      return did('done');
    },
    knowledge_left: null,
    knowledge_reveal: null,
    knowledge_forget_card: () => structuredClone(window.__forget.card),
    // What the next yes says, or, with `wait`, once the test lets it.
    knowledge_forget: async () => {
      if (window.__forget.wait) await new Promise((go) => (window.__forget.go = go));
      const says = window.__forget.says;
      if (says.says === 'forgotten' || says.says === 'still') state.learned = state.learned.filter((f) => f.seen.fact !== (window.__forget.fact ?? 'l2'));
      return structuredClone(says);
    },
    knowledge_forget_close: null,
  };
}, more);
const asked = (page, cmd) => page.evaluate((cmd) => window.__mockInvokes.filter((c) => c.cmd === cmd).map((c) => c.args), cmd);

// Settings, Knowledge, whose answers follow the changes as `knowledge_settings_set` gives them.
const mockKnowledgeSettings = (page, more = {}) => page.addInitScript((more) => {
  const model = (model) => ({ provider: 'anthropic', provider_name: 'Anthropic', model });
  const state = { folder: 'HyperMe, in your home folder', made: true, synced: null, models: [model('claude-haiku-5-5'), model('claude-sonnet-5-6'), model('claude-sonnet-5-5')], model: null, month_usd: null, spent_usd: 0, chat: 'no_model', stopped: null, ...more };
  window.__learning = state;
  window.__mockOverrides = {
    ...window.__mockOverrides,
    knowledge_settings: () => {
      if (window.__learningUnread) throw 'disk I/O error';
      return structuredClone(state);
    },
    knowledge_settings_set: ({ set }) => {
      if (window.__learningRefuses) throw window.__learningRefuses;
      if (set.set === 'model') Object.assign(state, { model: model(set.model), chat: state.month_usd ? 'off' : 'no_limit' });
      if (set.set === 'month') Object.assign(state, { month_usd: set.usd, chat: set.usd === null ? 'no_limit' : state.chat === 'on' ? 'on' : state.model ? 'off' : 'no_model' });
      if (set.set === 'chat_on') state.chat = 'on';
      if (set.set === 'chat_off') state.chat = 'off';
    },
  };
}, more);
const openKnowledgeSettings = async (page) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('knowledge'));
  await expect(page.locator('#knowledge')).toBeVisible();
  await expect(page.locator('#knowledge .row').first()).toContainText('Folder');
};

// AC-81 (R-115, R-116): what is missing is said, the words he says yes to show before the switch is on,
// and only Chat has one.
test('knowledge-settings', async ({ page }) => {
  await mockKnowledgeSettings(page);
  await openKnowledgeSettings(page);
  const at = page.locator('#knowledge');
  const chat = at.getByRole('checkbox', { name: 'Learn from Chat' });
  const model = at.getByRole('combobox', { name: 'Learning model' });
  const limit = at.getByRole('textbox', { name: 'Monthly limit in dollars' });
  const sent = async () => (await asked(page, 'knowledge_settings_set')).map((a) => a.set);
  await expect(page.locator('.settings nav')).toHaveText(/Connectors\s*Knowledge\s*Privacy/i);
  await expect(at).toContainText('Choose a model and a limit first.');
  await expect(chat).toBeDisabled();
  await expect(page).toHaveScreenshot('settings-knowledge.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  // The rows that are not yet have no control, and a click on them asks for nothing.
  const notYet = at.locator('.not-yet');
  await expect(notYet).toHaveCount(3);
  await expect(notYet).toHaveText([/^Meetings.*Not yet$/s, /^Mail.*Not yet$/s, /^To-dos.*Not yet$/s]);
  await expect(notYet.locator('input, button, select, a')).toHaveCount(0);
  for (const row of await notYet.all()) await row.click();
  expect(await sent()).toEqual([]);
  await model.selectOption({ label: 'Anthropic claude-sonnet-5-6' });
  await expect(chat).toBeDisabled();
  // No limit is no number: it is not saved, and the field goes back.
  await limit.fill('three');
  await limit.blur();
  await expect(page.locator('#error')).toHaveText('Write the limit in dollars, such as 3.');
  await expect(limit).toHaveValue('');
  await limit.fill('3,5');
  await limit.blur();
  await expect(limit).toHaveValue('$3.50');
  await expect(page.locator('#error')).toHaveText('');
  await expect(at).toContainText('$0.00 spent in November.');
  // All is there: the words show, and the switch is still off.
  const words = 'When a chat names somebody or something Hyper knows, all your questions in it go to Anthropic, private matters too, with what Hyper knows about them and about you, except what is marked private. Only chats that begin from now on. What comes of it waits for your yes.';
  await expect(at.locator('.row', { has: page.getByRole('checkbox') })).toContainText(words);
  await expect(chat).toBeEnabled();
  await expect(chat).not.toBeChecked();
  await expect(page).toHaveScreenshot('settings-knowledge-ready.png');
  await chat.check();
  await expect(chat).toBeChecked();
  await expect(page).toHaveScreenshot('settings-knowledge-on.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  // Another model turns it off; so does an emptied limit.
  await model.selectOption({ label: 'Anthropic claude-haiku-5-5' });
  await expect(chat).not.toBeChecked();
  await chat.check();
  await limit.fill('');
  await limit.blur();
  await expect(chat).not.toBeChecked();
  await expect(chat).toBeDisabled();
  expect(await sent()).toEqual([
    { set: 'model', provider: 'anthropic', model: 'claude-sonnet-5-6' },
    { set: 'month', usd: 3.5 },
    { set: 'chat_on', provider: 'anthropic', model: 'claude-sonnet-5-6' },
    { set: 'model', provider: 'anthropic', model: 'claude-haiku-5-5' },
    { set: 'chat_on', provider: 'anthropic', model: 'claude-haiku-5-5' },
    { set: 'month', usd: null },
  ]);
});

// AC-109, AC-33 (R-144): in a place that a service syncs, the row of the folder says so, and whom it lets read.
test('knowledge-settings-synced', async ({ page }) => {
  await mockKnowledgeSettings(page, { made: true, synced: 'iCloud Drive' });
  await openKnowledgeSettings(page);
  const row = page.locator('#knowledge .row').first();
  await expect(row).toContainText(
    "This folder is in iCloud Drive, so your facts may be copied there, private ones and HyperMe’s log included. Anyone or any app with access to that account can read them.",
  );
  await expect(page).toHaveScreenshot('settings-knowledge-synced.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

// A yes that was refused leaves the switch off on the screen too.
test('knowledge-settings-change-refused', async ({ page }) => {
  const model = { provider: 'anthropic', provider_name: 'Anthropic', model: 'claude-sonnet-5-6' };
  await mockKnowledgeSettings(page, { model, month_usd: 3, chat: 'off' });
  await openKnowledgeSettings(page);
  await page.evaluate(() => (window.__learningRefuses = 'the model changed meanwhile'));
  const chat = page.getByRole('checkbox', { name: 'Learn from Chat' });
  await chat.click();
  await expect(page.locator('#error')).toContainText('changed meanwhile');
  await expect(chat).not.toBeChecked();
});

// A change that was written and then could not be read: the page does not say that learning is off.
test('knowledge-settings-unread', async ({ page }) => {
  const model = { provider: 'anthropic', provider_name: 'Anthropic', model: 'claude-sonnet-5-6' };
  await mockKnowledgeSettings(page, { model, month_usd: 3, spent_usd: null, chat: 'off' });
  await openKnowledgeSettings(page);
  const at = page.locator('#knowledge');
  const chat = page.getByRole('checkbox', { name: 'Learn from Chat' });
  await expect(at).toContainText('What was spent could not be read.');
  await page.evaluate(() => (window.__learningUnread = true));
  await chat.click();
  await expect(at).toContainText('Hyper could not read whether this is on.');
  await expect(chat).toHaveCount(0);
  await expect(page.locator('#error')).toContainText('disk I/O error');
  await page.evaluate(() => { window.__learningUnread = false; window.openSettings('privacy'); });
  await page.evaluate(() => window.openSettings('knowledge'));
  await expect(chat).toBeChecked();
  await expect(page.locator('#error')).toHaveText('');
});

// AC-85: a change keeps the keyboard where it is, and an answer that comes while he types leaves his words.
test('knowledge-settings-keyboard', async ({ page }) => {
  const model = { provider: 'anthropic', provider_name: 'Anthropic', model: 'claude-sonnet-5-6' };
  await mockKnowledgeSettings(page, { model, month_usd: 3, chat: 'off' });
  await openKnowledgeSettings(page);
  const chat = page.getByRole('checkbox', { name: 'Learn from Chat' });
  const limit = page.getByRole('textbox', { name: 'Monthly limit in dollars' });
  await expect(chat).toBeEnabled();
  await chat.focus();
  await page.keyboard.press('Space');
  await expect(page.locator('#knowledge')).toContainText('$0.00 spent');
  await expect.poll(async () => (await asked(page, 'knowledge_settings')).length).toBeGreaterThan(1);
  await expect(chat).toBeFocused();
  await page.keyboard.press('Space');
  await expect(chat).not.toBeChecked();
  await limit.focus();
  await page.keyboard.press('ControlOrMeta+a');
  await page.keyboard.type('4');
  await page.evaluate(() => { window.__learning.spent_usd = 0.25; const b = document.querySelector('#knowledge input[type=checkbox]'); b.checked = true; b.dispatchEvent(new Event('change', { bubbles: true })); });
  await expect(page.locator('#knowledge')).toContainText('$0.25 spent');
  await expect(limit).toHaveValue('4');
  await page.keyboard.press('Enter');
  await expect(limit).toHaveValue('$4.00');
});

// AC-82 (R-117) and what is missing: each reason has its line.
for (const [why, more, says] of [
  ['month', { chat: 'on', stopped: 'month' }, 'Too little is left of this month’s limit for another read. Learning starts again on 1 December, or with a higher limit.'],
  ['too-low', { chat: 'on', stopped: 'too_low' }, 'The limit is less than one read may cost, so Hyper learns nothing. Choose a higher one.'],
  ['day', { chat: 'on', stopped: 'day' }, 'Today’s reads are used up. Learning starts again tomorrow.'],
  ['refused', { chat: 'on', stopped: 'refused' }, 'Anthropic refused the key last time, or its own limit was reached.'],
  ['no-key', { chat: 'on', stopped: 'no_key' }, 'Anthropic has no key, so Hyper learns nothing.'],
  ['no-chats', { chat: 'no_chats' }, 'Your chats are not kept, so there is nothing to learn from.'],
  ['model-gone', { chat: 'model_gone', models: [{ provider: 'anthropic', provider_name: 'Anthropic', model: 'claude-haiku-5-5' }] }, 'The model above cannot be used any more. Choose another first.'],
  ['no-provider', { chat: 'model_gone', models: [] }, 'None of your providers can do it yet. Add a key in Language model first.'],
]) {
  test(`knowledge-settings-${why}`, async ({ page }) => {
    const model = { provider: 'anthropic', provider_name: 'Anthropic', model: 'claude-sonnet-5-6' };
    await mockKnowledgeSettings(page, { model, month_usd: 3, spent_usd: 2.98, ...more });
    await openKnowledgeSettings(page);
    await expect(page.locator('#knowledge')).toContainText(says);
    const chat = page.getByRole('checkbox', { name: 'Learn from Chat' });
    await expect(chat).toBeChecked({ checked: more.chat === 'on' });
    await expect(chat).toBeEnabled({ enabled: more.chat === 'on' });
    if (more.stopped) await expect(page.locator('#knowledge .warn')).toHaveCSS('color', await page.evaluate(() => { const e = document.body.appendChild(document.createElement('i')); e.style.color = 'var(--color-orange-text)'; const c = getComputedStyle(e).color; e.remove(); return c; }));
    if (why === 'month' || why === 'model-gone') await expect(page).toHaveScreenshot(`settings-knowledge-${why}.png`);
    expect(await layoutProblems(page, '.settings')).toEqual([]);
  });
}

// R-114, R-115: the empty page says that learning is off and leads to its settings; Privacy says what goes.
test('knowledge-empty-leads-to-settings', async ({ page }) => {
  await mockKnowledge(page, { waiting: [], disagree: [], learned: [], learns: false });
  await mockKnowledgeSettings(page);
  await open(page, 'home.html#knowledge');
  await expect(page.locator('#page-knowledge, main').first()).toContainText('Hyper can also learn from what you ask in Chat. It is off.');
  await expect(page).toHaveScreenshot('home-knowledge-empty-off.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.getByRole('link', { name: 'Open Settings' }).click();
  await expect(page.locator('#knowledge.on')).toBeVisible();
  await page.evaluate(() => window.openSettings('privacy'));
  await expect(page.locator('#privacy')).toContainText('all your questions in it go to the provider you chose there, private matters too');
  await page.locator('#privacy .row', { hasText: 'Learning from Chat' }).scrollIntoViewIfNeeded();
  await expect(page).toHaveScreenshot('settings-knowledge-privacy.png');
});

// R-122, L-3: Home's line and its dot, which go when nothing waits.
test('knowledge-home-line', async ({ page }) => {
  await mockKnowledge(page);
  await open(page, 'home.html#home');
  await expect(page.locator('#facts-line')).toHaveText('7 facts wait for you · Review');
  await expect(page.locator('#sections [data-id="home"] .dot')).toBeVisible();
  await expect(page).toHaveScreenshot('home-knowledge-line.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.evaluate(() => { window.__knowledge.waiting = []; window.__mockEmit('home://refresh', 'knowledge'); });
  await expect(page.locator('#facts-line')).toHaveCount(0);
  await expect(page.locator('#sections [data-id="home"] .dot')).toHaveCount(0);
});

// AC-74, AC-75, AC-86, AC-85 (R-106 to R-109, R-118, R-119).
test('knowledge', async ({ page }) => {
  await mockKnowledge(page);
  await open(page, 'home.html#knowledge');
  const rows = page.locator('#knowledge-waiting > [data-key]');
  const row = (key) => page.locator(`#knowledge-waiting > [data-key="${key}"]`);
  const button = (at, name) => at.getByRole('button', { name, exact: true });
  await expect(rows).toHaveCount(3);
  await expect(page.getByRole('button', { name: /^Keep all/ })).toHaveCount(0);
  await expect(page).toHaveScreenshot('home-knowledge.png');
  expect(await layoutProblems(page)).toEqual([]);
  await button(page, 'Show all 8').click();
  await expect(rows).toHaveCount(8);
  await page.setViewportSize({ width: 1200, height: 1500 });
  await expect(page).toHaveScreenshot('home-knowledge-all.png');
  expect(await layoutProblems(page)).toEqual([]);
  // Each asks its own question, with the exact words.
  await expect(row('w1')).toContainText('Who is Kim Sample?');
  await expect(row('w1')).toContainText('Chat, today · is it Kim Sample who signs the offer on Friday');
  await expect(row('w3')).toContainText('For Sam Example · Chat, yesterday');
  await expect(row('w3')).toContainText('Private: not used in drafts or summaries.');
  await expect(row('w4')).toContainText('Replaces: The offer goes out on Thursday');
  await expect(row('d1 d2')).toContainText('These two about Acme do not agree. Which is right?');
  await expect(row('d1 d2')).toContainText('You told Hyper, 3 November');
  await expect(row('d1 d2')).toContainText('Chat, yesterday · now that Acme pays in 60 days');
  // Keep all takes neither a private one nor one that ends another.
  await button(page, 'Keep all 3').click();
  expect((await asked(page, 'knowledge_keep_all'))[0].seen.map((s) => s.fact)).toEqual(['w5', 'w6', 'w7']);
  await expect(page.locator('.head')).toContainText('Kept 3');
  // The yes carries what it ends.
  await button(row('w4'), 'Keep').click();
  await expect(row('w4')).toHaveCount(0);
  await button(row('w1'), 'A company').click();
  await expect(row('w1')).toContainText('Kept, on a new page of Kim Sample');
  await button(row('w2'), 'Someone else…').click();
  await expect(page.getByRole('textbox', { name: 'Whose page' })).toBeFocused();
  await page.keyboard.type('alex');
  await expect(row('w2').locator('.pick').getByRole('button', { name: 'Alex Sample' })).toBeVisible();
  await expect(page).toHaveScreenshot('home-knowledge-someone-else.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.keyboard.type(' s');
  await button(row('w2'), 'Alex Sample').click();
  await expect(row('w2')).toContainText('Kept, on the page of Alex Sample');
  await button(row('w3'), 'Keep as private').click();
  await expect(row('w3')).toHaveCount(0);
  const answers = await asked(page, 'knowledge_answer');
  expect(answers.map((a) => a.answer)).toEqual([{ say: 'keep' }, { say: 'is', kind: 'company' }, { say: 'of', page: 'alex2' }, { say: 'keep' }]);
  expect(answers[0].seen).toEqual({ fact: 'w4', words: 'Beta Studio\'s offer goes out on Friday', page: 'p1', ends: 'The offer goes out on Thursday', against: null });
});

// Every control in `where` is reached, and shows that it has the keyboard.
// On the page `key` is Option-Tab: WebKit on a Mac goes to buttons with it, or with Tab once Full Keyboard Access is on.
// In a sheet it is Tab, which the sheet takes round all its controls; Option-Tab stops at the last one.
const walkByKeyboard = async (page, where, key) => {
  const all = await page.locator(where).evaluate((top) => {
    const can = 'button, a[href], input, select, textarea, [role="button"]';
    const list = [...top.querySelectorAll(can)].filter((e) => !e.disabled && e.getClientRects().length);
    list.forEach((e, n) => (e.dataset.walk = n));
    document.activeElement?.blur();
    return list.map((e) => e.getAttribute('aria-label') || e.innerText || e.type);
  });
  expect(all.length).toBeGreaterThan(0);
  const met = new Set();
  for (let n = 0; n < all.length + 60 && met.size < all.length; n++) {
    await page.keyboard.press(key);
    const at = await page.evaluate(() => {
      const e = document.activeElement;
      const s = e && getComputedStyle(e);
      const near = e?.parentElement && getComputedStyle(e.parentElement);
      const marked = (c) => c && ((c.outlineStyle !== 'none' && c.outlineWidth !== '0px') || c.boxShadow !== 'none');
      return e?.dataset.walk === undefined ? null : { n: Number(e.dataset.walk), seen: Boolean(marked(s) || marked(near)) };
    });
    if (!at) continue;
    expect(at.seen, `${all[at.n]} shows that it has the keyboard`).toBe(true);
    met.add(at.n);
  }
  expect(all.filter((_, n) => !met.has(n)), `not reached in ${where}`).toEqual([]);
};

// AC-85: every control is reached by keyboard and shows it, on the page and in the opened fact. Its settings wait for #1707.
test('knowledge-by-keyboard', async ({ page }) => {
  await mockKnowledge(page);
  await open(page, 'home.html#knowledge');
  await expect(page.locator('#knowledge-waiting > [data-key]')).toHaveCount(3);
  await page.getByRole('button', { name: 'Show all 8' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#knowledge-waiting > [data-key]')).toHaveCount(8);
  await walkByKeyboard(page, '#page-knowledge', 'Alt+Tab');
  await page.locator('.press[data-key="l2"]').focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#knowledge-fact')).toBeVisible();
  await walkByKeyboard(page, '#knowledge-fact', 'Tab');
});

// AC-87, AC-76, AC-78 (R-108, R-111, R-120): the row stays where it was, with Undo, until the page is left.
test('knowledge-wrong-click', async ({ page }) => {
  await mockKnowledge(page);
  await open(page, 'home.html#knowledge', { width: 900, height: 1200 });
  const rows = page.locator('#knowledge-waiting > [data-key]');
  const keys = () => rows.evaluateAll((all) => all.map((r) => r.dataset.key));
  await page.getByRole('button', { name: 'Show all 8' }).click();
  const before = await keys();
  await rows.nth(1).getByRole('button', { name: 'Discard' }).click();
  await expect(rows.nth(1)).toContainText('Discarded');
  await expect(rows.nth(1)).toBeFocused();
  await expect(rows.nth(1).getByRole('button')).toHaveText(['Undo']);
  await rows.nth(0).getByRole('button', { name: 'Discard' }).click();
  await expect(rows.nth(0)).toContainText('Discarded');
  expect(await keys()).toEqual(before);
  await expect(page).toHaveScreenshot('home-knowledge-undo.png');
  expect(await layoutProblems(page)).toEqual([]);
  await rows.nth(0).getByRole('button', { name: 'Undo' }).click();
  await expect(rows.nth(0)).toContainText('Who is Kim Sample?');
  // Choosing one of two sends that one as right, with the other's words.
  await rows.nth(7).getByRole('button', { name: 'This is right: Pays in 60 days' }).click();
  await expect(rows.nth(7)).toContainText('“Pays in 60 days” is right');
  const [choice] = await asked(page, 'knowledge_choose');
  expect([choice.right.fact, choice.other.fact, choice.both]).toEqual(['d2', 'd1', false]);
  // An Undo that did not work says so, and can be pressed again.
  for (const [did, words] of [
    [{ what: 'done', undo: null, left: ['Acme'] }, 'Not taken back everywhere. It may still stand on: Acme'],
    [{ what: 'no_history', undo: null, left: [] }, 'History cannot be read, so it was not taken back'],
  ]) {
    await page.evaluate((did) => (window.__knowledgeSays = { knowledge_take_back: did }), did);
    await rows.nth(7).getByRole('button', { name: 'Undo' }).click();
    await expect(rows.nth(7).getByRole('status')).toContainText(words);
    await expect(rows.nth(7).getByRole('button', { name: 'Undo' })).toBeEnabled();
  }
  // Its chat was deleted before the Undo.
  await page.evaluate(() => (window.__knowledgeSays = { knowledge_take_back: { what: 'chat_gone', undo: null, left: [] } }));
  await rows.nth(7).getByRole('button', { name: 'Undo' }).click();
  await expect(rows.nth(7)).toContainText('Its chat was deleted');
  await expect(rows.nth(7).getByRole('button')).toHaveCount(0);
  // What was not done says why, and the row still asks.
  for (const [what, words] of [['changed', 'It changed meanwhile'], ['no_history', 'History cannot be read, so nothing was kept'], ['owes_nothing', 'A project cannot owe something. Choose a person or a company.']]) {
    await page.evaluate((what) => (window.__knowledgeSays = { knowledge_answer: { what, undo: null, left: [] } }), what);
    await rows.nth(3).getByRole('button', { name: 'Keep', exact: true }).click();
    await expect(rows.nth(3).getByRole('status')).toHaveText(words);
    await expect(rows.nth(3).getByRole('button', { name: 'Keep', exact: true })).toBeVisible();
  }
  // Leaving drops all that is held.
  await page.evaluate(() => (location.hash = '#history'));
  await expect.poll(async () => (await asked(page, 'knowledge_left')).length).toBe(1);
});

// AC-77, AC-89, AC-85 (R-109, R-110): the opened fact, by keyboard.
test('knowledge-fact', async ({ page }) => {
  await mockKnowledge(page);
  await open(page, 'home.html#knowledge');
  const row = (key) => page.locator(`.press[data-key="${key}"]`);
  await expect(row('l3').getByRole('button')).toHaveCount(0);
  await expect(row('l3')).toContainText('Replaced');
  await expect(row('l5')).toContainText('Wrong');
  await row('l2').focus();
  await page.keyboard.press('Enter');
  const sheet = page.locator('#knowledge-fact');
  await expect(sheet).toContainText('Takes it back. “The launch is on 12 January” is current again.');
  await expect(sheet).toContainText('These words are not learned again about Website redesign. “The launch is on 12 January” does not come back; Undo does that.');
  await expect(sheet).toContainText('You, in Chat, today');
  await expect(sheet.getByRole('link', { name: 'Open the chat' })).toHaveAttribute('href', '#chat/42');
  await expect(page).toHaveScreenshot('home-knowledge-fact.png');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
  expect(await edgeProblems(page)).toEqual([]);
  // Undo pressed with the keyboard on a row does not open it.
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);
  await row('l2').focus();
  await page.keyboard.press('Enter');
  await sheet.getByRole('button', { name: 'Not this one' }).click();
  await expect(sheet.getByRole('button', { name: 'Say who' })).toHaveCount(2);
  await sheet.getByRole('button', { name: 'Say who' }).last().click();
  await expect(sheet.getByRole('textbox', { name: 'Whose page' })).toBeFocused();
  await page.keyboard.type('Sample');
  await sheet.getByRole('button', { name: 'Alex Sample' }).click();
  await expect(sheet).toContainText('Alex → Alex Sample');
  expect((await asked(page, 'knowledge_act')).map((a) => a.act)).toEqual([
    { act: 'link', said: 'the redesign', was: 'web', to: null },
    { act: 'link', said: 'Alex', was: null, to: 'alex2' },
  ]);
  await sheet.getByRole('button', { name: 'Wrong' }).click();
  await expect(sheet).toHaveCount(0);
  await expect(row('l2')).toContainText('Crossed out');
  await expect(page).toHaveScreenshot('home-knowledge-wrong.png');
  await row('l2').getByRole('button', { name: 'Undo' }).click();
  await expect(sheet).toHaveCount(0);
  await expect(row('l2')).not.toContainText('Crossed out');
  // The private mark is taken off only here, and the page says when the words stay out all the same.
  await row('l4').click();
  await expect(sheet).toContainText('Not used in drafts or summaries.');
  await expect(page).toHaveScreenshot('home-knowledge-private.png');
  await sheet.getByRole('button', { name: 'Not private' }).click();
  await expect(sheet).toContainText('Not marked private, but its words are about something private');
  await expect(sheet.getByRole('status')).toContainText('No longer private');
  await page.keyboard.press('Escape');
  // The keyboard's Undo on a row takes it back and opens nothing.
  await row('l1').getByRole('button', { name: 'Undo' }).focus();
  await page.keyboard.press('Enter');
  await expect(row('l1')).toHaveCount(0);
  await expect(sheet).toHaveCount(0);
});

// R-111: a click that did not work, or not everywhere, is always said, whichever row it was on.
test('knowledge-says-where', async ({ page }) => {
  await mockKnowledge(page);
  await open(page, 'home.html#knowledge', { width: 900, height: 600 });
  const rows = page.locator('#knowledge-waiting .row.top');
  const learned = (key) => page.locator(`.press[data-key="${key}"]`);
  const says = (what) => page.evaluate((what) => (window.__knowledgeSays = what), what);
  // Kept, and on its page: both rows of the fact are on screen.
  await page.evaluate(() => {
    const [w] = window.__knowledge.waiting.filter((w) => w.seen.fact === 'w2');
    window.__knowledge.learned.unshift({ ...window.__knowledge.learned[0], seen: { ...w.seen, page: 'alex1' }, names: [] });
  });
  await rows.nth(1).getByRole('button', { name: 'Alex Example, Acme' }).click();
  await expect(rows.nth(1)).toContainText('Kept, on the page of Alex Example');
  await expect(learned('w2')).toBeVisible();
  // Undo there, after its line was edited: said on that row, and it stays.
  await says({ knowledge_act: { what: 'changed', undo: null, left: [] } });
  await learned('w2').getByRole('button', { name: 'Undo' }).click();
  await expect(learned('w2').getByRole('status')).toHaveText('It changed meanwhile');
  // Taken back, but for a page that cannot be read: its row is gone, so the page says it.
  await page.evaluate(() => {
    window.__mockOverrides.knowledge_act = ({ seen }) => {
      window.__knowledge.learned = window.__knowledge.learned.filter((f) => f.seen.fact !== seen.fact);
      return { what: 'done', undo: null, left: ['Acme'] };
    };
  });
  await learned('l1').getByRole('button', { name: 'Undo' }).click();
  await expect(learned('l1')).toHaveCount(0);
  await expect(page.locator('#page-knowledge > [role="status"]')).toHaveText('Taken back. It may still stand on: Acme');
  // "Which Alex?" answered, then a Keep that did nothing: the answer can still be taken back.
  const kept = page.locator('[data-key="w3"]');
  await says({ knowledge_answer: { what: 'asks_more', undo: 7, left: [] } });
  await kept.getByRole('button', { name: 'Keep as private' }).click();
  await expect(kept.getByRole('button', { name: 'Undo' })).toBeVisible();
  await says({ knowledge_answer: { what: 'no_history', undo: null, left: [] } });
  await kept.getByRole('button', { name: 'Keep as private' }).click();
  await expect(kept.getByRole('status')).toContainText('History cannot be read, so nothing was kept');
  await expect(kept.getByRole('button', { name: 'Undo' })).toBeVisible();
});

// R-111, R-120: during a search too, for a fact far down the list, and for one that reaches its page late.
test('knowledge-says-in-a-search', async ({ page }) => {
  await mockKnowledge(page);
  await page.addInitScript(() => {
    const { learned } = window.__knowledge;
    const last = learned.at(-1);
    for (let n = 0; n < 60; n++) learned.push({ ...last, state: 'current', at_ms: last.at_ms - (n + 1) * 60000, seen: { ...last.seen, fact: `old${n}`, words: `Old fact ${n}` } });
  });
  await open(page, 'home.html#knowledge', { width: 900, height: 600 });
  const learned = (key) => page.locator(`.press[data-key="${key}"]`);
  const waits = (key) => page.locator(`#knowledge-waiting [data-key="${key}"]`);
  const top = page.locator('#page-knowledge > [role="status"]');
  const search = page.getByRole('searchbox', { name: 'Search knowledge' });
  const says = (what) => page.evaluate((what) => (window.__knowledgeSays = what), what);

  // Crossed out far down, then a search made and cleared: its Undo is still there.
  await page.getByRole('button', { name: 'Show more' }).click();
  await learned('old55').click();
  await page.locator('#knowledge-fact').getByRole('button', { name: 'Wrong' }).click();
  await expect(learned('old55')).toContainText('Crossed out');
  await search.fill('calls to mail');
  await expect(learned('l1')).toBeVisible();
  await expect(learned('l2')).toHaveCount(0);
  await search.fill('');
  await expect(learned('l2')).toBeVisible();
  await expect(top).toHaveCount(0);
  await page.getByRole('button', { name: 'Show more' }).click();
  await expect(learned('old55').getByRole('status').getByRole('button', { name: 'Undo' })).toBeVisible();

  // Kept, not on its page yet: when it gets there its Undo stays, and one that fails says so.
  await says({ knowledge_answer: { what: 'not_yet', undo: 9, left: [] } });
  await waits('w2').getByRole('button', { name: 'Alex Example, Acme' }).click();
  await expect(waits('w2')).toContainText('Kept, not on its page yet');
  await page.evaluate(() => {
    const state = window.__knowledge;
    const w = state.waiting.find((w) => w.seen.fact === 'w2');
    state.waiting = state.waiting.filter((x) => x !== w);
    state.learned.unshift({ ...state.learned[0], seen: { ...w.seen, page: 'alex1' }, names: [] });
  });
  await search.fill('contract');
  await expect(learned('w2')).toBeVisible();
  await search.fill('');
  await expect(learned('l1')).toBeVisible();
  await says({ knowledge_take_back: { what: 'done', undo: null, left: ['Acme'] } });
  await waits('w2').getByRole('button', { name: 'Undo' }).click();
  await expect(waits('w2')).toContainText('Not taken back everywhere. It may still stand on: Acme');

  // In a search: a waiting row that goes away with a no says it, and so does a learned one.
  await page.evaluate(() => {
    window.__knowledgeSays = {};
    window.__mockOverrides.knowledge_answer = ({ seen }) => {
      window.__knowledge.waiting = window.__knowledge.waiting.filter((w) => w.seen.fact !== seen.fact);
      return { what: 'wrong', undo: null, left: [] };
    };
    window.__mockOverrides.knowledge_act = ({ seen }) => {
      window.__knowledge.learned = window.__knowledge.learned.filter((f) => f.seen.fact !== seen.fact);
      return { what: 'done', undo: null, left: ['Acme'] };
    };
  });
  await search.fill('sam');
  await expect(learned('l1')).toHaveCount(0);
  await waits('w3').getByRole('button', { name: 'Keep as private' }).click();
  await expect(waits('w3')).toContainText('You called this wrong before, so it was not kept');
  await learned('l4').getByRole('button', { name: 'Undo' }).click();
  await expect(top).toHaveText('Taken back. It may still stand on: Acme');
});

// Spec 12, `by-hand.md`: AC-113 and AC-115, lines the user deleted in the files.
const mockGone = async (page, more = {}) => {
  await mockKnowledge(page, more);
  await page.addInitScript(() => {
    const { learned } = window.__knowledge;
    const like = (fact, words, page, state, still_on = []) => ({ ...learned[0], at_ms: learned[0].at_ms - 10 * 86_400_000, seen: { fact, words, page: 'p1', ends: null, against: null }, page, state, still_on });
    // Older than all that fits on the page.
    for (let n = 0; n < 60; n++) learned.push(like(`old${n}`, `Old fact ${n}`, 'Acme', 'current'));
    learned.push(
      like('g1', 'Pays in 30 days', 'Acme', 'deleted', [{ page: 'Beta Studio', otherwise: true }]),
      { ...like('g2', 'Works from Lisbon', 'Alex Example', 'deleted'), private: true },
      like('g3', 'Opens a shop in May', 'Acme', 'deleted', [{ page: 'Alex Example', otherwise: false }]),
    );
  });
};
test('knowledge-gone', async ({ page }) => {
  await mockGone(page);
  await page.addInitScript((card) => (window.__forget = { card, says: { says: 'forgotten' }, fact: 'g3' }), forgetCard(1));
  await open(page, 'home.html#knowledge', { width: 720, height: 480 });
  const row = (key) => page.locator(`.press[data-key="${key}"]`);
  const button = (name) => page.getByRole('button', { name, exact: true });
  const top = page.locator('#knowledge-gone');
  await expect(top).toHaveRole('status');
  await expect(top).toContainText('3 facts are gone from your pages, but HyperMe’s log still has their words.');
  await expect(row('g1')).toHaveCount(0);
  await button('Review').click();
  await expect(top).toContainText('Showing 3 facts gone from your pages');
  await expect(button('Show all facts')).toBeFocused();
  await expect(page.locator('.press[data-key]')).toHaveCount(3);
  await expect(page.locator('#knowledge-waiting')).toHaveCount(0);
  await expect(row('g1')).toContainText('Not on the page of Acme any more. Beta Studio still says it in other words. HyperMe’s log has the words. If you put it back, it will not be marked private.');
  await expect(row('g2')).toContainText('Not on its page any more. HyperMe’s log still has the words. If you put it back, it will be marked private.');
  await expect(row('g2').locator('.tag')).toHaveText('Private');
  await expect(row('g3')).toContainText('Not on the page of Acme any more. Alex Example still has it. HyperMe’s log has the words. If you put it back, it will not be marked private.');
  await expect(row('g1').locator('s')).toHaveText('Pays in 30 days');
  const color = (of) => of.evaluate((e) => getComputedStyle(e).color);
  expect(await color(row('g2').locator('.where'))).toBe(await color(page.locator('body')));
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot('home-knowledge-gone-review.png');
  expect(await layoutProblems(page)).toEqual([]);

  // A search looks only among them.
  const search = page.getByRole('searchbox', { name: 'Search knowledge' });
  await search.fill('acme');
  await expect(page.locator('.press[data-key]')).toHaveCount(2);
  await search.fill('');
  await expect(page.locator('.press[data-key]')).toHaveCount(3);

  // The opened fact says the same.
  const sheet = page.locator('#knowledge-fact');
  await row('g1').focus();
  await page.keyboard.press('Enter');
  await expect(sheet).toContainText('Hyper knew');
  await expect(sheet).toContainText('Was on the page of Acme');
  await expect(sheet).toContainText('Not on the page of Acme any more. Beta Studio still says it in other words. HyperMe’s log has the words. If you put it back, it will not be marked private.');
  await expect(sheet.getByRole('button')).toHaveText(['Put back', 'Forget…', 'Done']);
  // Only Today and Yesterday are written small, and the two buttons are one width.
  await expect(sheet).toContainText('You told Hyper, Tuesday 17 November at 08:10');
  const width = async (name) => (await sheet.getByRole('button', { name, exact: true }).boundingBox()).width;
  expect(await width('Forget…')).toBe(await width('Put back'));
  await expect(page).toHaveScreenshot('home-knowledge-gone-fact.png');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
  expect(await edgeProblems(page)).toEqual([]);
  await page.keyboard.press('Escape');

  // A Put back that could not write says so, and the row is as it was.
  await page.evaluate(() => (window.__knowledgeSays = { knowledge_act: { what: 'done', undo: null, left: ['Acme'] } }));
  await button('Put back: Pays in 30 days').click();
  await expect(row('g1').getByRole('status')).toHaveText('Not put back: the page of Acme cannot be written. Press Put back again when it can.');

  // AC-116: one that would not do what its row said does nothing. The row says so, and is as it is now.
  const marked = (to) => page.evaluate((to) => (window.__knowledge.learned.find((f) => f.seen.fact === 'g1').private = to), to);
  await page.evaluate(() => (window.__knowledgeSays = { knowledge_act: { what: 'changed', undo: null, left: [] } }));
  await marked(true);
  await expect(row('g1')).toContainText('it will not be marked private.');
  await button('Put back: Pays in 30 days').click();
  await expect(row('g1').getByRole('status')).toHaveText('It changed meanwhile');
  await expect(row('g1')).toContainText('it will be marked private.');
  await expect(row('g1').locator('.tag')).toHaveText('Private');
  await expect(button('Put back: Pays in 30 days')).toBeEnabled();
  await marked(false);
  await page.evaluate(() => (window.__knowledgeSays = {}));

  // By keyboard: no press opens the fact, and each time the next row has the keyboard, and then the list.
  await button('Put back: Pays in 30 days').focus();
  await page.keyboard.press('Enter');
  await expect(row('g1')).toHaveCount(0);
  await expect(row('g2')).toBeFocused();
  await expect(sheet).toHaveCount(0);
  await button('Forget: Opens a shop in May').focus();
  await page.keyboard.press('Enter');
  const card = page.locator('#forget');
  await expect(card.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await expect(sheet).toHaveCount(0);
  await card.getByRole('button', { name: 'Forget', exact: true }).click();
  await expect(card).toContainText('Forgotten');
  await card.getByRole('button', { name: 'Done' }).click();
  await expect(row('g3')).toHaveCount(0);
  await expect(button('Show all facts')).toBeFocused();
  await expect(top).toContainText('Showing 1 fact gone from your pages');
  expect((await asked(page, 'knowledge_act')).map((a) => [a.seen.fact, a.act])).toEqual([false, false, true].map((was) => ['g1', { act: 'put_back', private: was }]));

  // With none left, all facts are there again.
  await button('Put back: Works from Lisbon').click();
  expect((await asked(page, 'knowledge_act')).at(-1).act).toEqual({ act: 'put_back', private: true });
  await expect(top).toHaveCount(0);
  await expect(row('l1')).toBeVisible();
});

// AC-108, AC-115, R-143: a page that is not there, and every line at the top at once.
test('knowledge-gone-page', async ({ page }) => {
  await mockGone(page, { no_text: ['Beta Studio'], unread: 1, missing: ['Sam Example'], not_gone: [{ fact: 'gone', page: 'Acme', again: false }] });
  await page.addInitScript(() => (window.__knowledge.learned[3].state = 'no_page'));
  await open(page, 'home.html#knowledge', { width: 720, height: 480 });
  await expect(page.locator('#page-knowledge')).toContainText('The page of Beta Studio cannot be read, so Hyper cannot tell if lines were deleted.');
  // The last of them is the one of R-145.
  await expect(page.locator('#page-knowledge > :is([role="alert"], #knowledge-gone)').last()).toHaveId('knowledge-gone');
  await expect(page).toHaveScreenshot('home-knowledge-gone-lines.png');
  expect(await layoutProblems(page)).toEqual([]);
  const row = page.locator('.press[data-key="l4"]');
  await expect(row).toContainText('Its page is not in the folder. HyperMe’s log still has the words.');
  await expect(row).not.toContainText('If you put it back');
  await expect(row.locator('s')).toHaveCount(0);
  await expect(row.getByRole('button')).toHaveText(['Forget…']);
  await row.scrollIntoViewIfNeeded();
  await expect(page).toHaveScreenshot('home-knowledge-gone-page.png');
  await row.focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#knowledge-fact').getByRole('button')).toHaveText(['Forget…', 'Done']);
});

// Spec 12, `forget.md`, section 7: AC-91, AC-93, AC-94 and AC-98 on the page.
const forgetCard = (number, more = {}) => {
  const part = (what, day = null, ...words) => ({ what, day, words });
  return {
    says: 'card',
    card: {
      number, again: false, words: 'The launch moves to 20 January', page: 'Website redesign',
      goes: [part('On the page of Website redesign', null, 'The launch moves to 20 January'), part('How you told it', '2026-11-27', 'remember that the launch moves to 20 January')],
      choices: [
        { part: part('The whole question and its answer', '2026-11-18', '… the launch of the redesign moves to 20 January, so when do we …'), place: 'Chat', all: 'the launch of the redesign moves to 20 January, so when do we invite people?\n\nTwo weeks before.' },
        { part: part('The whole dictation, 5 min, with its sound', '2026-11-26', 'The launch moves to 20 January.'), place: null, all: 'Good morning.\nThe launch moves to 20 January.\nThe rest is as planned.' },
        { part: part('To-do', '2026-11-27', 'Tell Sam that the launch moves to 20 January'), place: null, all: null },
      ],
      stays: [part('What it replaced, in History', null, 'The launch is on 12 January')],
      notes: ['Not looked for: the same thing said in other words.', 'Nothing is deleted from your meetings.'],
      out_of_reach: ['What was already sent, mails you wrote, backups.', 'Threads of your deep tasks that Claude Code kept.'],
      ...more,
    },
  };
};
test('knowledge-forget', async ({ page }) => {
  await mockKnowledge(page);
  await page.addInitScript((card) => (window.__forget = { card, says: { says: 'forgotten' } }), forgetCard(3));
  await open(page, 'home.html#knowledge');
  const row = page.locator('.press[data-key="l2"]');
  const sheet = page.locator('#forget');
  const press = (name) => sheet.getByRole('button', { name, exact: true });
  const set = (what) => page.evaluate((what) => Object.assign(window.__forget, what), what);
  const yeses = async () => (await asked(page, 'knowledge_forget')).map(({ number, ticked }) => [number, ticked]);
  await row.click();
  await page.locator('#knowledge-fact').getByRole('button', { name: 'Forget…' }).click();

  // AC-91: all of it is named, nothing is ticked, and Cancel has the keyboard.
  await expect(sheet).toContainText('The whole question and its answer · Chat, 18 November');
  await expect(sheet).toContainText('The whole dictation, 5 min, with its sound · yesterday');
  await expect(sheet).toContainText('Threads of your deep tasks that Claude Code kept.');
  await expect(sheet.getByRole('checkbox', { checked: true })).toHaveCount(0);
  await expect(press('Choose all')).toHaveCount(0);
  await expect(press('Cancel')).toBeFocused();
  await expect(page).toHaveScreenshot('home-forget.png');
  // The rest scrolls under the buttons, so each is looked at by itself.
  expect(await layoutProblems(page, '#forget > :not(.foot), #forget > :not(.foot)')).toEqual([]);
  expect(await layoutProblems(page, '#forget > .foot')).toEqual([]);
  // At its end the buttons cover nothing.
  const scrolled = (end) => page.locator('.sheet:has(#forget)').evaluate((s, end) => { s.scrollTop = end ? s.scrollHeight : 0; return s.scrollTop; }, end);
  expect(await scrolled(true)).toBeGreaterThan(0);
  expect(await layoutProblems(page, '.sheet:has(#forget)')).toEqual([]);
  await scrolled(false);
  await sheet.getByRole('button', { name: 'Show all: The whole question and its answer' }).click();
  await expect(sheet).toContainText('Two weeks before.');

  // AC-94: Return does not say yes, Esc cancels and leaves the opened fact.
  await press('Forget').focus();
  await page.keyboard.press('Enter');
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);
  await expect(page.locator('#knowledge-fact')).toBeVisible();
  expect(await yeses()).toEqual([]);
  expect(await asked(page, 'knowledge_forget_close')).toHaveLength(1);

  // AC-93: something changed. The new card has no tick, and a second click does nothing to it.
  await page.locator('#knowledge-fact').getByRole('button', { name: 'Forget…' }).click();
  await set({ says: forgetCard(4, { again: true }) });
  await sheet.getByRole('checkbox').first().check();
  // The clock held, so Forget's second off passes only when the test says.
  await page.clock.pauseAt(new Date('2026-11-27T09:30:30+01:00'));
  await press('Forget').dblclick();
  await expect(sheet.getByRole('alert')).toHaveText('Something changed. Look again');
  await expect(sheet.getByRole('checkbox', { checked: true })).toHaveCount(0);
  await page.clock.runFor(999);
  await expect(press('Forget')).toBeDisabled();
  expect(await yeses()).toEqual([[3, [0]]]);
  await page.clock.runFor(1);
  await expect(press('Forget')).toBeEnabled();
  await page.clock.resume();

  // AC-94: while it works, neither Esc nor a click outside closes it.
  await set({ wait: true, says: { says: 'still', parts: [{ what: '1 to-do', day: '2026-11-27', words: [] }], may: [], short: false } });
  await sheet.getByRole('checkbox').nth(0).check();
  await sheet.getByRole('checkbox').nth(1).check();
  await press('Forget').click();
  await expect(sheet).toHaveAttribute('aria-busy', 'true');
  await page.keyboard.press('Escape');
  await page.mouse.click(5, 300);
  await expect(press('Cancel')).toBeDisabled();
  await page.evaluate(() => window.__forget.go());

  // AC-98: one was left, so it does not say "Forgotten" alone.
  await expect(sheet.getByRole('status')).toHaveText('Forgotten from your knowledge');
  await expect(sheet.getByRole('listitem')).toHaveText(['1 to-do, today']);
  expect((await yeses())[1]).toEqual([4, [0, 1]]);
  await expect(page).toHaveScreenshot('home-forget-still.png');
  await press('Done').click();
  await expect(sheet).toHaveCount(0);
  await expect(page.locator('#knowledge-fact')).toHaveCount(0);
  await expect(row).toHaveCount(0);
});

// R-127, R-128, R-129: each other end, and the page's own line while a page still has the fact.
test('knowledge-forget-not-all', async ({ page }) => {
  await mockKnowledge(page, { not_gone: [{ fact: 'l2', page: 'Acme', again: true }, { fact: 'gone', page: 'Beta Studio', again: false }] });
  await page.addInitScript((card) => (window.__forget = { card }), forgetCard(1, { choices: Array(4).fill(forgetCard(1).card.choices[2]) }));
  await open(page, 'home.html#knowledge', { width: 720, height: 480 });
  const lines = page.locator('#page-knowledge > [role="alert"]');
  await expect(lines).toHaveText([/Not all was forgotten: the page of Acme still has it\s*Look again/, /Not all was forgotten: the page of Beta Studio still has it\s*Show in Finder/]);
  await expect(page).toHaveScreenshot('home-forget-line.png');
  expect(await layoutProblems(page)).toEqual([]);
  const sheet = page.locator('#forget');
  const press = (name) => sheet.getByRole('button', { name, exact: true });
  const ends = async (says) => {
    await page.evaluate((says) => (window.__forget.says = says), says);
    await press('Forget').click();
  };
  await lines.first().getByRole('button', { name: 'Look again' }).click();
  await press('Choose all').click();
  await expect(sheet.getByRole('checkbox', { checked: true })).toHaveCount(4);
  // However long the card is, its buttons are in sight.
  await expect(press('Forget')).toBeInViewport();
  await expect(page).toHaveScreenshot('home-forget-small.png');
  await ends({ says: 'not_all', pages: [{ what: 'The page of Acme', day: null, words: ['The launch moves to 20 January'] }], again: true, still: [], may: [] });
  await expect(sheet.getByRole('alert')).toHaveText('Not all was forgotten');
  await expect(sheet).toContainText('The page of Acme');
  await expect(sheet).not.toContainText('Forgotten');
  // AC-93: the card made again is read from its top, however far down the yes was given.
  await press('Look again').click();
  await sheet.getByText('HyperMe cannot reach').scrollIntoViewIfNeeded();
  await expect(sheet.getByText('Forget this?')).not.toBeInViewport();
  await ends(forgetCard(2, { again: true }));
  await expect(sheet.getByRole('alert')).toBeInViewport({ ratio: 1 });
  await expect(press('Forget')).toBeEnabled();
  await expect(page).toHaveScreenshot('home-forget-again.png');
  await ends({ says: 'halfway', why: "Not finished: old copies of what was deleted are still in HyperMe's own files. Look again to finish", gone: [], left: [], learned: true });
  await expect(page).toHaveScreenshot('home-forget-copies.png');
  await press('Look again').click();
  await ends({ says: 'halfway', why: 'Not finished: something could not be deleted, so the fact is still there', gone: [{ what: '1 chat', day: '2026-11-18', words: [] }], left: [{ what: '1 dictation with its sound', day: null, words: [] }, { what: '1 to-do', day: null, words: [] }], learned: true });
  await expect(sheet).toContainText('something could not be deleted');
  await expect(sheet.getByRole('listitem')).toHaveText(['1 chat, 18 November', '1 dictation with its sound', '1 to-do']);
  await expect(sheet).toContainText('The fact is still in your knowledge.');
  await expect(page).toHaveScreenshot('home-forget-halfway.png');
  await press('Look again').click();
  await ends({ says: 'no', why: 'Not forgotten: Acme cannot be read', by_hand: true });
  await expect(sheet.getByRole('alert')).toHaveText('Not forgotten: Acme cannot be read');
  await expect(page).toHaveScreenshot('home-forget-no.png');
  await press('Show in Finder').click();
  expect(await asked(page, 'knowledge_reveal')).toHaveLength(1);
});

// AC-122, R-150, R-151: the new sentences, on the card, after the yes, and when there can be no card.
test('knowledge-forget-names', async ({ page }) => {
  await mockKnowledge(page);
  const named = 'Notes on The launch moves to 20 January';
  const file = 'A temporary file of HyperMe’s that could not be removed';
  const back = `The page of ${named}, if it comes back`;
  const stays = [
    { what: `On the page of ${named}`, day: null, words: [named] },
    { what: file, day: null, words: ['It may have these words.'] },
  ];
  const part = (what) => ({ what, day: null, words: [] });
  const says = { says: 'still', parts: [part(back)], may: [part(file)], short: false };
  await page.addInitScript(([card, says]) => (window.__forget = { card, says }), [forgetCard(1, { choices: [], stays }), says]);
  await open(page, 'home.html#knowledge');
  const sheet = page.locator('#forget');
  await page.locator('.press[data-key="l2"]').click();
  await page.locator('#knowledge-fact').getByRole('button', { name: 'Forget…' }).click();
  await expect(sheet.getByRole('heading', { name: 'This stays' })).toBeVisible();
  for (const { what, words } of stays) await expect(sheet.locator('.part').filter({ hasText: what }).locator('> span')).toHaveText([what, ...words]);
  await expect(sheet.getByRole('button')).toHaveText(['Cancel', 'Forget']);
  // "This stays" is near the end of the card.
  await page.locator('.sheet:has(#forget)').evaluate((s) => (s.scrollTop = s.scrollHeight));
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot('home-forget-names.png');
  expect(await layoutProblems(page, '.sheet:has(#forget)')).toEqual([]);

  await sheet.getByRole('button', { name: 'Forget', exact: true }).click();
  await expect(sheet.getByRole('status')).toHaveText('Forgotten from your knowledge');
  const under = (heading) => sheet.locator(`p:text-is("${heading}") + ul > li`);
  await expect(under('The words are still in:')).toHaveText([back]);
  await expect(under('They may also be in:')).toHaveText([file]);
  await expect(sheet.getByRole('button')).toHaveText(['Done']);
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot('home-forget-names-still.png');
  expect(await layoutProblems(page, '.sheet:has(#forget)')).toEqual([]);
});

// R-127, R-151, AC-122: what only may have the words is said apart from what has them.
test('knowledge-forget-may', async ({ page }) => {
  await mockKnowledge(page, { not_gone: [{ fact: 'l2', page: 'Acme', again: true }] });
  await page.addInitScript((card) => (window.__forget = { card }), forgetCard(1, { choices: [] }));
  await open(page, 'home.html#knowledge');
  const sheet = page.locator('#forget');
  const press = (name) => sheet.getByRole('button', { name, exact: true });
  const ends = async (says) => {
    await page.evaluate((says) => (window.__forget.says = says), says);
    await page.locator('#page-knowledge > [role="alert"]').getByRole('button', { name: 'Look again' }).click();
    await press('Forget').click();
  };
  const part = (what, ...words) => ({ what, day: null, words });
  const under = (heading) => sheet.locator(`p:text-is("${heading}") + ul > li`);
  const none = async (...headings) => {
    for (const heading of headings) await expect(sheet.getByText(heading, { exact: true })).toHaveCount(0);
  };
  const file = 'A temporary file of HyperMe’s that could not be removed';

  await ends({ says: 'still', parts: [], may: [part(file)], short: false });
  await expect(sheet.getByRole('status')).toHaveText('Forgotten from your knowledge');
  await expect(under('The words may still be in:')).toHaveText([file]);
  await none('The words are still in:', 'They may also be in:');
  await press('Done').click();

  await ends({ says: 'not_all', pages: [part('The page of Acme', 'The launch moves to 20 January')], again: true, still: [part('1 to-do')], may: [part('The page of New')] });
  await expect(sheet.locator('p:text-is("These still have it:") + p.part > span')).toHaveText(['The page of Acme', 'The launch moves to 20 January']);
  await expect(under('The words are also in:')).toHaveText(['1 to-do']);
  await expect(under('They may also be in:')).toHaveText(['The page of New']);
  await press('Done').click();

  await ends({ says: 'not_all', pages: [], again: false, still: [part('HyperMe’s own log')], may: [part('The page of New')] });
  await expect(under('The words are still in:')).toHaveText(['HyperMe’s own log']);
  await expect(under('They may also be in:')).toHaveText(['The page of New']);
  await none('These still have it:', 'The words are also in:');
});

test('knowledge-forget-changing', async ({ page }) => {
  await mockKnowledge(page);
  const why = 'Your knowledge is changing right now. Try again in a moment.';
  await page.addInitScript((why) => (window.__forget = { card: { says: 'no', why, by_hand: false } }), why);
  await open(page, 'home.html#knowledge');
  const sheet = page.locator('#forget');
  await page.locator('.press[data-key="l2"]').click();
  await page.locator('#knowledge-fact').getByRole('button', { name: 'Forget…' }).click();
  await expect(sheet.getByRole('heading')).toHaveText('Not forgotten');
  await expect(sheet.getByRole('alert')).toHaveText(why);
  await expect(sheet.getByRole('button')).toHaveText(['Done']);
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot('home-forget-changing.png');
  expect(await layoutProblems(page, '.sheet:has(#forget)')).toEqual([]);
});

// The smallest Home, with long words; and an error is said in the open fact, not behind it.
test('knowledge-small', async ({ page }) => {
  await mockKnowledge(page);
  await page.addInitScript(() => {
    const [first] = window.__knowledge.learned;
    first.page = 'Ayuntamiento de Villanueva del Ejemplo y alrededores';
    first.seen.words = 'Prefiere que las reuniones de seguimiento sean por la tarde, después de comer, y nunca los viernes si se puede evitar';
    first.names = [{ said: 'Ayuntamiento de Villanueva', page: { id: 'v', name: first.page }, why: 'the only company that fits' }];
    window.__knowledge.waiting = [];
    window.__knowledge.disagree = [];
  });
  await open(page, 'home.html#knowledge', { width: 720, height: 480 });
  await expect(page).toHaveScreenshot('home-knowledge-small.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.locator('.press[data-key="l1"]').click();
  const sheet = page.locator('#knowledge-fact');
  await page.evaluate(() => (window.__mockOverrides.knowledge_act = () => { throw 'Your knowledge folder cannot be read'; }));
  await sheet.getByRole('button', { name: 'Not this one' }).click();
  await expect(sheet.getByRole('alert')).toHaveText('Your knowledge folder cannot be read');
  // What was pressed has moved, so the pointer may be on something else or on nothing.
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot('home-knowledge-small-fact.png');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
  expect(await edgeProblems(page)).toEqual([]);
});

// AC-80, R-113, R-114, R-106.
test('knowledge-says-what-it-cannot', async ({ page }) => {
  await mockKnowledge(page, { waiting: [], disagree: [], learned: [] });
  await open(page, 'home.html#knowledge');
  await expect(page.locator('.empty')).toContainText('Say “Hyper, remember that Alex prefers calls” and it shows here.');
  await expect(page.locator('#page-knowledge h2')).toHaveCount(0);
  await expect(page).toHaveScreenshot('home-knowledge-empty.png');
  await page.getByRole('searchbox').fill('oranges');
  await expect(page.locator('.empty')).toHaveText('Nothing Hyper knows has those words.');
  await page.getByRole('searchbox').fill('');
  await page.evaluate(() => { Object.assign(window.__knowledge, { unread: 2, missing: ['Acme'] }); window.__mockEmit('home://refresh', 'knowledge'); });
  await expect(page.locator('#page-knowledge')).toContainText('2 pages or facts cannot be read');
  await expect(page.locator('#page-knowledge')).toContainText('The page of Acme is not in the folder; its facts are not used');
  await page.evaluate(() => { window.__knowledge.closed = 'This folder was not made by HyperMe'; window.__mockEmit('home://refresh', 'knowledge'); });
  await expect(page.locator('#knowledge-closed')).toContainText('This folder was not made by HyperMe');
  await expect(page.locator('.empty')).toHaveCount(0);
  await expect(page).toHaveScreenshot('home-knowledge-closed.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.getByRole('button', { name: 'Show in Finder' }).click();
  expect(await asked(page, 'knowledge_reveal')).toHaveLength(1);
});

// Spec 922 R-22 (slice 7, decision 10): the row of a to-do or an event the agent prepared keeps that and not what
// the user asked. It shows the to-do, with no Retry, which would have no words; its details name the to-do
// and do not say that history is off.
test('home-commands-agent-row', async ({ page }) => {
  await page.addInitScript(() => {
    const row = (id, field, outcome) => ({
      id, started_ms: Date.UTC(2026, 10, 27, 9, 30) - id * 60000, history_id: null, said: null, tool: 'add_tasks', label: 'Task', field,
      class: 'local', outcome, link: null, can_undo: outcome === 'confirmed', fields: null, steps: [], retry_of: null,
    });
    window.__mockOverrides = {
      home_info: { history: true, dictionary: true },
      home_sections: [{ id: 'commands', title: 'Commands', page: 'home.html', shortcut: '⌘3' }],
      commands_page: [row(1, 'Car check-up · Mon 30 Nov', 'confirmed'), row(2, 'Car check-up', 'dropped'),
        { ...row(3, 'Lucía · Thu 7 Jan 2027, 17:30–18:00', 'confirmed'), tool: 'create_event', label: 'Event', class: 'outside', can_undo: false }],
      command_trace: null,
    };
  });
  await open(page, 'home.html#commands');
  const rows = page.locator('#page-commands .row');
  await expect(rows.nth(0).locator('.what')).toHaveText('Task · Car check-up · Mon 30 Nov');
  await expect(rows.nth(0).getByRole('button', { name: 'Undo' })).toHaveCount(1);
  await expect(rows.nth(1).locator('.what')).toHaveText('Task · Car check-up');
  await expect(rows.nth(1).getByRole('button')).toHaveCount(0);
  await rows.nth(0).click();
  const sheet = page.locator('#command-details');
  await expect(sheet).toContainText('Task · Car check-up · Mon 30 Nov');
  await expect(sheet).not.toContainText('You said');
  await expect(sheet).not.toContainText('Not kept');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);
  await page.keyboard.press('Escape');
  await rows.nth(2).click();
  await expect(sheet).toContainText('Event · Lucía · Thu 7 Jan 2027, 17:30–18:00');
  await expect(sheet).not.toContainText('You said');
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
  // It only closes: the card does not come back that day (#1291).
  await expect(page.locator('#card .keys button').last()).toHaveText('Closeesc');
  await expect(page.locator('#card .hint')).toHaveCount(0);
  await page.evaluate(() => window.__mockEmit('card-keys', 'click'));
  await expect(main).toHaveText('Open Today');
  await expect(page.locator('#card .hint')).toHaveText('Click to confirm');
  await page.evaluate(() => window.__mockEmit('card-keys', 'unavailable'));
  await expect(page.locator('#card .hint')).toHaveText('Keys need Accessibility · click');
  // Spec 1291 (review of PR 1527): an alert whose words change keeps its keys, so what it says of
  // them stays.
  const alert = (detail) => ({ kind: 'alert', title: 'Weekly planning in 2 min', detail, action: 'Join', link: null, copy: null });
  await page.evaluate((c) => window.__mockEmit('card', c), alert('10:30–11:00'));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await page.evaluate((c) => window.__mockEmit('card', c), alert('10:30–11:00\nAlso: Call Ana'));
  await expect(page.locator('#card .line.strong')).toHaveText(['10:30–11:00', 'Also: Call Ana']);
  await expect(main).toHaveText('Join↵');
  // A new card starts unknown again until Rust says.
  await page.evaluate((c) => window.__mockEmit('card', c), morning);
  await expect(page.locator('#card .hint')).toHaveCount(0);
  expect(await layoutProblems(page)).toEqual([]);
});

// Spec 1293, AC-2 (R-1, R-20): "Copied" is only for the language that was copied, and Close does not
// count in the card's first 500 ms, so the second click of a double-click is not a no.
test('pill-meeting-card', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 300 });
  // The clock held, so the 500 ms pass only when the test says.
  await page.clock.pauseAt(new Date('2026-11-27T09:30:30+01:00'));
  await page.evaluate(() => { window.__mockOverrides = { meetings_copy_message: true }; });
  const show = (language, other_language) => page.evaluate((c) => window.__mockEmit('card', c), {
    kind: 'meeting', serial: 5, title: 'Transcribe?', language, other_language, who_reads: 'Nobody else gets the text.', keys: false,
  });
  const closed = () => page.evaluate(() => window.__mockCalls.filter((cmd) => cmd === 'card_dismiss').length);
  const close = page.locator('#card .keys button', { hasText: 'Close' });
  const copy = page.locator('#card .more-row').last().locator('button');
  await show('In Spanish', 'English');
  await expect(copy).toHaveText('Copy message');
  await page.clock.runFor(499);
  await close.click();
  expect(await closed()).toBe(0);

  await copy.click();
  await expect(copy).toHaveText('Copied');
  await show('In English', 'Spanish');
  await expect(copy).toHaveText('Copy message');
  await page.clock.runFor(1);
  await close.click();
  expect(await closed()).toBe(1);
});

// Spec 1293, R-3: the card in its other language still holds its keys, with no new event, and says
// so; another meeting's card names none until its own event.
test('pill-meeting-card-keys', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 300 });
  const show = (serial, language, other_language) => page.evaluate((c) => window.__mockEmit('card', c), {
    kind: 'meeting', serial, title: 'Transcribe?', language, other_language, who_reads: 'Nobody else gets the text.', keys: true,
  });
  const keys = page.locator('#card kbd');
  const hint = page.locator('#card .hint');
  await show(5, 'In Spanish', 'English');
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(keys).toHaveText(['⌘K', '↵', 'esc']);
  await show(5, 'In English', 'Spanish');
  await expect(page.locator('#card .line.strong')).toHaveText('In English');
  await expect(keys).toHaveText(['⌘K', '↵', 'esc']);
  await expect(hint).toHaveCount(0);
  await show(6, 'In English', 'Spanish');
  await expect(hint).toHaveText('Click to confirm');
  await expect(keys).toHaveCount(0);
});

// Spec 1293 AC-28 (R-46): a "Transcribe?" that came by itself names the call's app, shows no key and
// has the button that stops asking there; one somebody asked for has no such button.
test('pill-transcribe-card', async ({ page }) => {
  // 40 of padding, the title, four lines and the buttons (pill.rs).
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 4 * 20 + 42 });
  const card = (over) => ({
    kind: 'meeting', serial: 7, title: 'In a call in Chrome. Transcribe?', language: 'Language: Spanish', other_language: 'Change to English',
    who_reads: 'No service gets the text unless you press Make notes.', never: "Don't ask in Chrome", keys: false, ...over,
  });
  await page.evaluate((c) => window.__mockEmit('card', c), card({}));
  await expect(page.locator('#card h1')).toHaveText('In a call in Chrome. Transcribe?');
  await expect(page.locator('#card .keys button')).toHaveText(['Transcribe', 'Close', "Don't ask in Chrome"]);
  await expect(page.locator('#card kbd')).toHaveCount(0);
  await expect(page).toHaveScreenshot('pill-transcribe-card.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.locator('#card button', { hasText: "Don't ask in Chrome" }).click();
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'meetings_never_ask').map((c) => c.args))).toEqual([{ serial: 7 }]);

  await page.evaluate((c) => window.__mockEmit('card', c), card({ serial: 8, title: 'Transcribe?', never: null }));
  await expect(page.locator('#card .keys button')).toHaveText(['Transcribe', 'Close']);
  await expect(page.locator('#card .hint')).toHaveText('Click to confirm');
});

// Spec 271, AC-1 and AC-2 (page half), as amended by spec 391 R-29 and AC-13: the answer card
// shows its question and up to four lines, "Open in Chat ⌘O" whatever the answer's length, and
// the keys as buttons; Copy and Paste wait for the whole answer; a failure offers Retry and Paste
// as text.
test('pill-answer-card', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 206 });
  const twelve = Array.from({ length: 12 }, (_, i) => `Line ${i + 1} of the answer`).join('\n');
  const card = (over) => ({ kind: 'answer', thread: 7, title: 'What do I need for the trip?', text: twelve, done: true, failed: null, working: false, added: [], turn: 0, used: [], by_agent: false, ...over });
  await page.evaluate((c) => window.__mockEmit('card', c), card({}));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  const answer = page.locator('#card .answer');
  await expect(page.locator('#card h1')).toHaveText('What do I need for the trip?');
  const lines = await answer.evaluate((el) => Math.round(el.clientHeight / parseFloat(getComputedStyle(el).lineHeight)));
  expect(lines).toBe(4);
  await expect(page.locator('#card .more')).toHaveText('Open in Chat⌘O');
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
  await expect(page.locator('#card .more')).toHaveText('Open in Chat');
  expect(await layoutProblems(page)).toEqual([]);

  // Spec 391, AC-13: an answer of one line offers Open in Chat too; ⌘O shows only while the card
  // holds its keys, like every other button.
  await page.evaluate((c) => window.__mockEmit('card', c), card({ text: 'Lima.' }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'none'));
  await expect(page.locator('#card .more')).toHaveText('Open in Chat');
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#card .more')).toHaveText('Open in Chat⌘O');
  await page.locator('#card .more').click();
  expect((await page.evaluate(() => window.__mockCalls)).filter((c) => c === 'answer_open')).toHaveLength(2);

  await page.evaluate((c) => window.__mockEmit('card', c), card({ text: 'Thinking…', done: false }));
  await expect(page.locator('#card .more')).toHaveCount(1);
  await expect(page.locator('#card button', { hasText: 'Copy' })).toBeDisabled();

  await page.evaluate((c) => window.__mockEmit('card', c), card({ text: '', done: false, failed: 'Took too long' }));
  await expect(page.locator('#card .answer')).toHaveText('Took too long');
  // Review of PR 398: a failed answer takes ⌘O, so it shows Open in Chat too (R-29, "always").
  await page.evaluate(() => window.__mockEmit('card-keys', 'none'));
  await expect(page.locator('#card .more')).toHaveText('Open in Chat');
  await page.locator('#card button', { hasText: 'Retry' }).click();
  await expect(page.locator('#card button', { hasText: 'Paste as text' })).toBeVisible();
  expect(await page.evaluate(() => window.__mockCalls)).toContain('answer_retry');
});

// Spec 391 R-29 and spec 922 R-13a: Chat's own card names its keys while it holds them, from the
// first piece of the answer to the whole one, though Copy and Paste wait for the end. A note takes
// the place of ⌘O, and a card of another kind names no key until its own keys are told.
test('pill-chat-answer-keys', async ({ page }) => {
  const card = (over) => ({ kind: 'answer', thread: 7, title: 'What do I need for the trip?', text: 'Thinking…', done: false, failed: null, note: null, working: false, added: [], turn: 0, used: [], by_agent: false, ...over });
  const show = (over) => page.evaluate((c) => window.__mockEmit('card', c), card(over));
  const emitKeys = (state) => page.evaluate((k) => window.__mockEmit('card-keys', k), state);
  const names = page.locator('#card .keys button');
  const more = page.locator('#card .more');
  const copy = page.locator('#card .keys button', { hasText: 'Copy' });
  await open(page, 'pill.html', { width: 360, height: 206 });
  await show({});
  await emitKeys('held');
  for (const text of ['A passport', 'A passport and a charger']) {
    await show({ text });
    await expect(page.locator('#card .answer')).toHaveText(text);
    await expect(names).toHaveText(['Copy↵', 'Paste⌘↵', 'Closeesc']);
    await expect(more).toHaveText('Open in Chat⌘O');
    await expect(copy).toBeDisabled();
  }
  await expect(page).toHaveScreenshot('pill-chat-answer-writing.png');

  const whole = 'A passport and a charger. Take a coat too: the evenings are cold.';
  await show({ text: whole, done: true });
  await expect(page.locator('#card .answer')).toHaveText(whole);
  await expect(names).toHaveText(['Copy↵', 'Paste⌘↵', 'Closeesc']);
  await expect(more).toHaveText('Open in Chat⌘O');
  await expect(copy).toBeEnabled();
  await expect(page).toHaveScreenshot('pill-chat-answer-done.png');
  expect(await layoutProblems(page)).toEqual([]);

  const why = 'Copied, not pasted: another app is in front';
  await show({ text: whole, done: true, note: why });
  const note = page.locator('#card .more-row .note');
  await expect(note).toHaveText(why);
  await expect(more).toHaveText('Open in Chat');
  await expect(names).toHaveText(['Copy↵', 'Paste⌘↵', 'Closeesc']);
  expect(await note.evaluate((el) => el.scrollWidth > el.clientWidth + 1)).toBe(false);
  await expect(page).toHaveScreenshot('pill-chat-answer-note.png');

  await emitKeys('click');
  await show({ text: whole, done: true });
  await expect(page.locator('#card kbd')).toHaveCount(0);
  await expect(page.locator('#card')).toContainText('Click to confirm');

  // A failed answer keeps the line on its keys too; the longest one lies over none of its buttons.
  await emitKeys('unavailable');
  await show({ text: '', failed: 'Took too long' });
  await expect(page.locator('#card .keys .hint')).toHaveText('Keys need Accessibility · click');
  expect(await layoutProblems(page)).toEqual([]);

  await show({ text: whole, done: true });
  await emitKeys('held');
  await expect(page.locator('#card kbd')).not.toHaveCount(0);
  await page.evaluate((c) => window.__mockEmit('card', c), { kind: 'alert', title: 'Weekly planning in 2 min', detail: '10:30–11:00', action: 'Join', link: null, copy: null });
  await expect(names).toHaveText(['Join', 'Close']);
  await expect(page.locator('#card kbd')).toHaveCount(0);
  await emitKeys('held');
  await expect(names).toHaveText(['Join↵', 'Closeesc']);
});

// Spec 922 AC-14 (R-14, R-21): the agent's card shows its steps, quietly, then the answer with what
// HyperMe adds and what it used, three at most, each opening by its place in the list. The card is
// as high as pill.rs makes the panel, so nothing is cut. Invented data only.
test('pill-agent-answer', async ({ page }) => {
  const card = (over) => ({ kind: 'answer', thread: 7, title: 'When did I last have lunch with Lucía Prado?', text: '', done: false, failed: null, note: null, working: false, added: [], turn: 0, used: [], by_agent: true, ...over });
  const fits = () => page.evaluate(() => document.querySelector('#card').getBoundingClientRect().bottom <= window.innerHeight + 0.5
    && document.querySelector('#card').scrollHeight <= document.querySelector('#card').clientHeight + 1);
  await open(page, 'pill.html', { width: 360, height: 206 });
  await page.evaluate((c) => window.__mockEmit('card', c), card({ text: 'Looking at your calendar', working: true }));
  const answer = page.locator('#card .answer');
  await expect(answer).toHaveText('Looking at your calendar');
  await expect(answer).toHaveClass(/thinking/);
  await expect(page.locator('#card button', { hasText: 'Copy' })).toBeDisabled();
  await expect(page.locator('#card .line, #card .added')).toHaveCount(0);
  await expect(page).toHaveScreenshot('pill-agent-steps.png');
  expect(await layoutProblems(page)).toEqual([]);
  // AC-24 (R-33): before the answer the card takes no Enter, so it shows none.
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#card .keys button')).toHaveText(['Copy', 'Paste', 'Closeesc']);
  // Its next step is the same card, which says the same of its keys.
  const next = card({ text: 'Looking at your mail', working: true });
  await page.evaluate((c) => window.__mockEmit('card', c), next);
  await expect(answer).toHaveText('Looking at your mail');
  await expect(page.locator('#card .keys button')).toHaveText(['Copy', 'Paste', 'Closeesc']);
  await expect(page.locator('#card .more')).toHaveText(['Open in Chat⌘O', 'Paste as text']);
  await expect(page).toHaveScreenshot('pill-agent-steps-keys.png');
  await page.evaluate(() => window.__mockEmit('card-keys', 'click'));
  await page.evaluate((c) => window.__mockEmit('card', c), next);
  await expect(page.locator('#card')).toContainText('Click to confirm');

  // 206, one added line, the heading and three rows (pill.rs `Card::size`).
  await page.setViewportSize({ width: 360, height: 206 + 5 * 20 });
  const item = (title, { when, starts }, opens = true) => ({ title, when, starts, opens });
  await page.evaluate((c) => window.__mockEmit('card', c), card({
    text: 'You last had lunch with Lucía Prado on Tuesday 8 December, at 13:00.', done: true, turn: 9,
    added: ['I could not read this calendar: work.'],
    used: [
      item('Lunch with Lucía Prado', usedWhen.last_year_overnight),
      item('Lunch', usedWhen.days, false),
      item('Night train with Lucía Prado and everyone from the offsite', usedWhen.overnight),
      item('Lunch', usedWhen.lunch),
    ],
  }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(answer).not.toHaveClass(/thinking/);
  await expect(page.locator('#card .added')).toHaveText('I could not read this calendar: work.');
  await expect(page.locator('#card .line').first()).toHaveText('What Hyper used · 3 of 4');
  const rows = page.locator('#card button.similar');
  await expect(rows).toHaveCount(3);
  await expect(rows.nth(0)).toContainText('Mon 29 Dec 2025, 22:00');
  await expect(rows.nth(1)).toBeDisabled();
  // Review of PR 1430: an item with no page is still read; the card says when each starts, whole, and
  // its title has more than half of the row.
  await expect(rows.locator('.key')).toHaveText(['Mon 29 Dec 2025, 22:00', 'Thu 1 Oct', 'Fri 20 Nov, 22:00']);
  expect(await rows.locator('.key').evaluateAll((keys) => keys.filter((k) => k.scrollWidth > k.clientWidth + 1).length)).toBe(0);
  await expect(rows.nth(1)).toHaveCSS('opacity', '1');
  expect((await rows.nth(2).locator('.title').boundingBox()).width).toBeGreaterThan(160);
  // AC-18a (R-13a): beside Open in Chat, with no key, never among Copy, Paste and Close.
  await expect(page.locator('#card .more')).toHaveText(['Open in Chat⌘O', 'Paste as text']);
  await expect(page.locator('#card .keys button')).toHaveText(['Copy↵', 'Paste⌘↵', 'Closeesc']);
  await expect(page).toHaveScreenshot('pill-agent-answer.png');
  expect(await layoutProblems(page)).toEqual([]);
  expect(await fits()).toBe(true);
  await rows.nth(2).click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'chat_open_used').map((c) => c.args))).toEqual([{ thread: 7, turn: 9, at: 2 }]);

  // Spec 922 AC-15 (R-30): marks, an image and addresses stay the text they are.
  const text = '<img src="https://evil.example.test/a.png"> ![x](https://evil.example.test/b.png)';
  await page.evaluate((c) => window.__mockEmit('card', c), card({ text, done: true, used: [item('<b>Lunch</b>', usedWhen.all_day)] }));
  await expect(answer).toHaveText(text);
  await expect(rows.first()).toContainText('<b>Lunch</b>');
  await expect(page.locator('#card img, #card a, #card b')).toHaveCount(0);
});

// Spec 922: the lines under an answer that say a search was left out are read whole on the card,
// in English and in Spanish. The words are request.rs's own, for an account called "studio" and for one
// with the longest name there can be, 20 letters (connector_setup.rs).
test('pill-agent-left-out', async ({ page }) => {
  const card = (over) => ({ kind: 'answer', thread: 7, title: '', text: '', done: true, failed: null, note: null, working: false, added: [], turn: 0, used: [], by_agent: true, ...over });
  const fits = () => page.evaluate(() => document.querySelector('#card').getBoundingClientRect().bottom <= window.innerHeight + 0.5
    && document.querySelector('#card').scrollHeight <= document.querySelector('#card').clientHeight + 1);
  const en = { title: 'Where is Nora Quay now?', text: 'I found nothing about Nora Quay.' };
  const es = { title: '¿Dónde está Nora Quay?', text: 'No he encontrado nada sobre Nora Quay.' };
  const lines = [
    ['words-en', en, 'I left out one search in: studio. After an answer, I use only your words there. Write days over a year away like 2024-03-05. Try “Search for Nora Quay”.'],
    ['words-es', es, 'He dejado una búsqueda sin hacer en: studio. Después de una respuesta, ahí solo uso palabras tuyas. Escribe los días a más de un año así: 2024-03-05. Prueba con «Busca Nora Quay».'],
    ['long-name-en', en, 'I left out one search in: nora-quay-and-family. After an answer, I use only your words there. Write days over a year away like 2024-03-05. Try “Search for Nora Quay”.'],
    ['long-name-es', es, 'He dejado una búsqueda sin hacer en: nora-quay-and-family. Después de una respuesta, ahí solo uso palabras tuyas. Escribe los días a más de un año así: 2024-03-05. Prueba con «Busca Nora Quay».'],
    ['address-en', en, 'I left out one search: it had to do with an address, a number or a word with a digit, a dot or @ in it. Write all I should look for in one message, with nothing cut.'],
    ['address-es', es, 'He dejado una búsqueda sin hacer: tenía que ver con una dirección, un número o una palabra con cifras, punto o @. Escribe en un solo mensaje todo lo que deba buscar, sin cortar nada.'],
  ];
  // As pill.rs `Card::size` counts it: 206, 20 for each 46 letters of the line begun, then 20 for the
  // heading and 20 for the one used row: 326, and 346 for the longest, the long name in Spanish.
  const height = (line) => 206 + (Math.ceil([...line].length / 46) + 2) * 20;
  expect(lines.map(([, , line]) => height(line))).toEqual([326, 326, 326, 346, 326, 326]);
  await open(page, 'pill.html', { width: 360, height: 326 });
  const added = page.locator('#card .added');
  for (const [name, answer, line] of lines) {
    await page.setViewportSize({ width: 360, height: height(line) });
    await page.evaluate((c) => window.__mockEmit('card', c), card({ ...answer, added: [line], used: [{ title: 'Lunch with Nora Quay', ...usedWhen.days, opens: true }] }));
    await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
    await expect(added).toHaveText(line);
    await expect(page.locator('#card .keys button')).toHaveText(['Copy↵', 'Paste⌘↵', 'Closeesc']);
    expect(await fits(), name).toBe(true);
    expect(await layoutProblems(page), name).toEqual([]);
    // Where a line breaks depends on the font, and the app's own is only on a Mac: pages-look.yml runs
    // this on macos-26 for a pull request that changes a page, once it is ready. In Linux's they broke in two.
    if (process.platform === 'darwin' && name.endsWith('-es') && line.includes('«')) {
      const rows = await added.evaluate((el, words) => {
        const node = [...el.childNodes].find((n) => n.nodeType === 3 && n.textContent.includes(words));
        const range = document.createRange();
        range.setStart(node, node.textContent.indexOf(words));
        range.setEnd(node, node.textContent.indexOf(words) + words.length);
        return range.getClientRects().length;
      }, '«Busca Nora Quay»');
      expect(rows).toBe(1);
    }
    await expect(page).toHaveScreenshot(`pill-agent-left-out-${name}.png`);
  }
});

// Spec 922 AC-18a (R-13a): "Paste as text" sends the person's words, the card's title, from the first
// card on. A line that says something was copied is read whole in its place, on a stopped card too.
// Chat's own answer does not offer it.
test('pill-agent-paste-as-text', async ({ page }) => {
  const words = 'Ask Marta whether Thursday works for the review';
  const card = (over) => ({ kind: 'answer', thread: 7, title: words, text: 'Thinking…', done: false, failed: null, note: null, working: false, added: [], turn: 0, used: [], by_agent: true, ...over });
  const show = (over) => page.evaluate((c) => window.__mockEmit('card', c), card(over));
  const offer = page.locator('#card .more-row button', { hasText: 'Paste as text' });
  const note = page.locator('#card .more-row .note');
  const cut = () => note.evaluate((el) => el.scrollWidth > el.clientWidth + 1);
  await open(page, 'pill.html', { width: 360, height: 206 });
  for (const state of [{}, { text: 'Looking at your calendar', working: true }, { text: 'Thursday is free.', done: true }]) {
    await page.evaluate(() => { window.__mockInvokes.length = 0; });
    await show(state);
    await offer.click();
    expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd.startsWith('answer_')).map(({ cmd, args }) => ({ cmd, args })))).toEqual([{ cmd: 'answer_paste_words', args: { words } }]);
  }
  // chats.rs `copied_not_pasted`, all three: read whole beside "Open in Chat".
  for (const why of ['no permission', 'another app is in front', 'password field']) {
    await show({ text: '', failed: 'Stopped', note: `Copied, not pasted: ${why}` });
    await expect(note).toHaveText(`Copied, not pasted: ${why}`);
    expect(await cut(), why).toBe(false);
    // With the card's keys on show too: the key beside "Open in Chat" gives way to the note.
    await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
    await expect(page.locator('#card .keys kbd')).not.toHaveCount(0);
    expect(await cut(), `${why}, with keys`).toBe(false);
    await page.evaluate(() => window.__mockEmit('card-keys', 'none'));
    await expect(page.locator('#card .keys kbd')).toHaveCount(0);
  }
  await expect(offer).toHaveCount(0);
  await expect(page.locator('#card .keys button')).toHaveText(['Retry', 'Paste as text', 'Close']);
  await expect(page).toHaveScreenshot('pill-agent-stopped.png');
  expect(await layoutProblems(page)).toEqual([]);
  await show({ text: 'Thursday is free.', done: true, note: 'Copied, not pasted: another app is in front' });
  await expect(offer).toHaveCount(0);
  expect(await cut()).toBe(false);
  // Chat's own answer gives its key way to a note too, and has it back without one.
  await show({ text: 'Thursday is free.', done: true, by_agent: false, note: 'Copied' });
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#card .keys kbd')).not.toHaveCount(0);
  await expect(page.locator('#card .more-row kbd')).toHaveCount(0);
  await show({ text: 'Thursday is free.', done: true, by_agent: false });
  await expect(page.locator('#card .more')).toHaveText(['Open in Chat⌘O']);
});

// Issue 1361 AC-2, AC-4: a done card shows the time it has left as a line that fills a step a
// second and is full half a second before the card leaves; it stops where Rust says and goes on; a card that waits for an
// answer, or another card's time, shows none.
test('pill-time-line', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 20 + 42 });
  const command = (over) => ({ kind: 'command', serial: 3, step: 'done', title: 'Added', lines: ['Check the mark · today'], main: 'Undo', options: [], second: null, attention: null, similar: [], note: null, ...over });
  const time = (over) => ({ serial: 3, left_ms: 10000, total_ms: 10000, running: true, ...over });
  const line = page.locator('#card .time-left');
  const filled = () => line.evaluate((el) => Number(new DOMMatrix(getComputedStyle(el).transform).a.toFixed(2)));
  const at = (ms) => line.evaluate((el, ms) => { const [run] = el.getAnimations(); run.pause(); run.currentTime = ms; }, ms);
  await page.evaluate((c) => window.__mockEmit('card', c), command({}));
  await expect(line).toHaveCount(0);

  await page.evaluate((t) => window.__mockEmit('card-time', t), time({}));
  for (const [ms, wanted] of [[0, 0], [900, 0], [1100, 0.1], [9400, 0.9], [9500, 1]]) {
    await at(ms);
    expect(await filled(), `${ms} ms`).toBe(wanted);
  }

  await page.evaluate((t) => window.__mockEmit('card-time', t), time({ left_ms: 6000, running: false }));
  expect(await line.evaluate((el) => el.getAnimations().length)).toBe(0);
  expect(await filled()).toBe(0.4);
  await expect(page).toHaveScreenshot('pill-time-line.png');
  expect(await layoutProblems(page)).toEqual([]);

  await page.evaluate((t) => window.__mockEmit('card-time', t), time({ left_ms: 6000 }));
  await at(1100);
  expect(await filled()).toBe(0.5);

  await page.evaluate((c) => window.__mockEmit('card', c), command({ serial: 4, step: 'confirm', main: 'Create' }));
  await expect(line).toHaveCount(0);
});

// Spec 12, AC-103 (R-136): what "remember" saved says which it is, a to-do or a fact, and 1 makes it
// the other; what a fact may replace comes after, and Undo is there in both.
test('pill-remember-cards', async ({ page }) => {
  // pill.rs `Card::size`: the padding, the title, the lines, the choices and the keys.
  const card = async (serial, title, lines, options, note = null) => {
    await open(page, 'pill.html', { width: 360, height: 40 + 24 + 20 * (lines.length + (note ? 1 : 0)) + 32 * options.length + 42 });
    await page.evaluate((c) => window.__mockEmit('card', c), { kind: 'command', serial, step: 'done', title, lines, options, main: 'Undo', second: null, attention: null, similar: [], note });
    await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
    await expect(page.locator('#card h1')).toHaveText(title);
    await expect(page.locator('#card .keys button', { hasText: 'Undo' })).toHaveText('Undo\u2318Z');
    expect(await layoutProblems(page)).toEqual([]);
  };
  const picked = () => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'card_command_pick').map((c) => c.args));

  await card(3, 'To-do', ['El viernes entregamos el informe', 'Reminder Fri 1 Jan, 09:00'], ['Remember it instead']);
  await expect(page).toHaveScreenshot('pill-remember-to-do.png');
  await page.locator('#card button', { hasText: 'Remember it instead' }).click();
  expect(await picked()).toEqual([{ serial: 3, n: 1 }]);

  await card(4, 'Remembered', ['prefers a call', 'On: Alex Example'], ['Make it a to-do', 'Replaces: likes email']);
  await expect(page).toHaveScreenshot('pill-remember-fact.png');
  await page.locator('#card button', { hasText: 'Make it a to-do' }).click();
  expect(await picked()).toEqual([{ serial: 4, n: 1 }]);

  // A fact made a to-do, with a page in the folder that nobody could read.
  await card(5, 'To-do', ['El viernes entregamos el informe', 'Reminder Fri 1 Jan, 09:00'], ['Remember it instead'], 'The fact may still be on: Kim');
  await expect(page).toHaveScreenshot('pill-remember-to-do-left.png');
});

// #539 AC-1, AC-3, AC-6 (spec 27, R-15 and R-23 as amended 5 December 2026): a command's done
// card shows Undo as a plain button (no highlighted one), still ⌘Z; the "didn't understand" card
// for named words the model read as dictation shows the words, Try again (↵, the main button) and
// Paste as text (⌘↵), which pastes only on a click.
test('pill-command-cards', async ({ page }) => {
  // 2 × 20 pt padding, the title, one line and the keys (pill.rs `Card::size`).
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 20 + 42 });
  const command = (over) => ({ kind: 'command', serial: 3, options: [], second: null, attention: null, similar: [], note: null, ...over });
  await page.evaluate((c) => window.__mockEmit('card', c), command({ step: 'done', title: 'Added', lines: ['Check the mark · today'], main: 'Undo' }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  const undo = page.locator('#card .keys button', { hasText: 'Undo' });
  await expect(undo).toHaveText('Undo⌘Z');
  await expect(page.locator('#card .keys button.main')).toHaveCount(0);
  await expect(page).toHaveScreenshot('pill-command-done.png');
  expect(await layoutProblems(page)).toEqual([]);
  await undo.click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'card_command_main').map((c) => c.args.serial))).toEqual([3]);

  await page.evaluate((c) => window.__mockEmit('card', c), command({
    serial: 4, step: 'confirm', title: 'Didn\u2019t understand', lines: [], note: 'Hyper, add a task to check the mark today',
    main: 'Try again', second: 'Paste as text',
  }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#card h1')).toHaveText('Didn\u2019t understand');
  // The words in the quiet line (secondary colour), not a strong one.
  await expect(page.locator('#card .line')).toHaveText('Hyper, add a task to check the mark today');
  await expect(page.locator('#card .line.strong')).toHaveCount(0);
  await expect(page.locator('#card .keys button.main')).toHaveText('Try again↵');
  const paste = page.locator('#card .keys button', { hasText: 'Paste as text' });
  await expect(paste).toHaveText('Paste as text⌘↵');
  await expect(paste).not.toHaveClass(/main/);
  await expect(page).toHaveScreenshot('pill-command-unclear.png');
  expect(await layoutProblems(page)).toEqual([]);
  // Nothing is pasted until Paste as text is clicked.
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'card_command_second'))).toEqual([]);
  await page.locator('#card .keys button.main').click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'card_command_main').map((c) => c.args.serial))).toEqual([3, 4]);
  // A fresh card (Rust answers each card once): Paste as text sends its second action.
  await page.evaluate((c) => window.__mockEmit('card', c), command({
    serial: 5, step: 'confirm', title: 'Didn\u2019t understand', lines: [], note: 'Hyper, add a task to check the mark today',
    main: 'Try again', second: 'Paste as text',
  }));
  await paste.click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'card_command_second').map((c) => c.args.serial))).toEqual([5]);

  // #1567: a card that left the selected text out offers it on a row of its own (⇧↵), with the
  // panel's room for it (pill.rs `Card::size`): the title, one line, the words, that row, the keys.
  await page.setViewportSize({ width: 360, height: 40 + 24 + 3 * 20 + 42 });
  await page.evaluate((c) => window.__mockEmit('card', c), command({
    serial: 6, step: 'confirm', title: 'Didn\u2019t understand', main: 'Try again', second: 'Paste as text',
    lines: ['Selected text not used. To use it, say \u201cthis text\u201d'], note: 'Hyper, add a task to look into that',
    third: 'Include the selected text',
  }));
  // A new card shows no keys until Rust says who holds them.
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  const include = page.locator('#card .more-row button');
  await expect(include).toHaveText('Include the selected text\u21e7\u21b5');
  expect(await layoutProblems(page)).toEqual([]);
  // The last click left the mouse over a button.
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot('pill-command-selected-text.png');
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'card_command_third'))).toEqual([]);
  await include.click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'card_command_third').map((c) => c.args.serial))).toEqual([6]);
});

// Spec 922 AC-13 (R-7): with "Let Hyper work things out" on and no model for it, the "didn't
// understand" card names the setting above the words, whole on its one line.
test('pill-command-unclear-names-the-setting', async ({ page }) => {
  // 2 × 20 pt padding, the title, two lines and the keys (pill.rs `Card::size`).
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 2 * 20 + 42 });
  const setting = '“Let Hyper work things out” has no model yet';
  await page.evaluate((line) => window.__mockEmit('card', {
    kind: 'command', serial: 4, step: 'confirm', title: 'Didn\u2019t understand', lines: [line], options: [], attention: null, similar: [],
    note: 'Hyper, when did I last have lunch with Lucía', main: 'Try again', second: 'Paste as text',
  }), setting);
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#card .line')).toHaveText([setting, 'Hyper, when did I last have lunch with Lucía']);
  expect(await page.locator('#card .line').first().evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  await expect(page).toHaveScreenshot('pill-command-unclear-setting.png');
  expect(await layoutProblems(page)).toEqual([]);
});

// Spec 922 AC-25 (slice 7, decision 6): the card of a to-do the agent prepared shows every line whole:
// they wrap, a word of 120 wide letters too, and scroll when those need more than pill.rs counted
// (34 letters a line). It says to click once a key was pressed, has no Paste as text, and a ready
// command's card keeps its one line for each. Invented data only.
test('pill-card-agent', async ({ page }) => {
  const day = ['When: Mon 11 Jan', 'Hyper took the day from: "Car check-up", Tue 12 Jan, 10:00 (personal)'];
  const card = (lines, over = {}) => ({
    kind: 'command', serial: 4, step: 'confirm', title: 'Add this to-do?', lines, whole: true, options: [], attention: null,
    similar: [], note: null, main: 'Save', second: null, ...over,
  });
  const show = async (lines, over) => {
    const count = lines.reduce((sum, line) => sum + Math.ceil(line.length / 34), 0);
    await page.setViewportSize({ width: 360, height: 40 + 24 + count * 20 + 42 });
    await page.evaluate((c) => window.__mockEmit('card', c), card(lines, over));
    await expect(page.locator('#card .line.strong')).toHaveText(lines);
  };
  // Each line's own text is as wide and as high as its box, and all of them are in reach.
  const cut = () => page.evaluate(() => [...document.querySelectorAll('#card .line.strong')]
    .filter((el) => el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1).map((el) => el.textContent));
  const scrolls = () => page.locator('#card .whole').evaluate((el) => el.scrollHeight - el.clientHeight);
  await open(page, 'pill.html', { width: 360, height: 206 });

  await show(['Car\u2019s check-up', ...day]);
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#card .keys button')).toHaveText(['Save\u21b5', 'Closeesc']);
  expect(await cut()).toEqual([]);
  expect(await scrolls()).toBeLessThanOrEqual(0);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-card-agent.png');

  // The most a title holds, with no place to break it, in the widest letters.
  await show(['W'.repeat(120), ...day]);
  await page.evaluate(() => window.__mockEmit('card-keys', 'click'));
  await expect(page.locator('#card .keys button')).toHaveText(['Save', 'Close']);
  await expect(page.locator('#card .hint')).toHaveText('Click to confirm');
  expect(await cut()).toEqual([]);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-card-agent-wide.png');
  const reached = await page.locator('#card .whole').evaluate((el) => {
    el.scrollTop = el.scrollHeight;
    return el.lastElementChild.getBoundingClientRect().bottom <= el.getBoundingClientRect().bottom + 1;
  });
  expect(reached).toBe(true);
  await page.locator('#card .keys button.main').click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'card_command_main').map((c) => c.args.serial))).toEqual([4]);

  await show(['W'.repeat(120)], { whole: false, title: 'Added?' });
  expect(await page.locator('#card .line.strong').evaluate((el) => el.clientHeight)).toBe(20);
});

// #748 AC-1, AC-2, AC-7: a ticket for a tracker that cannot take it says so on a notice card,
// the problem as the title and where to fix it as the line, each whole (a card's lines are never
// wrapped, so neither may be cut), with no button that creates or saves anything.
test('pill-ticket-not-connected', async ({ page }) => {
  // 2 × 20 pt padding, the title, one line and the keys (pill.rs `Card::size`).
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 20 + 42 });
  const notice = (title, line) => ({
    kind: 'command', serial: 7, step: 'notice', title, lines: [line], options: [], main: null, second: null,
    attention: null, similar: [], note: null,
  });
  const whole = () => page.evaluate(() => [...document.querySelectorAll('#card h1, #card .line')]
    .filter((el) => el.scrollWidth > el.clientWidth + 1).map((el) => el.textContent));
  const cards = [
    ['Linear is not connected', 'Connect it in Settings → Connectors → Linear', 'pill-ticket-not-connected.png'],
    ['GitHub is not connected', 'Connect it in Settings → Connectors → GitHub', null],
    ['Linear needs you to sign in again', 'Sign in again in Settings → Connectors → Linear', 'pill-ticket-sign-in.png'],
    ['Tickets are off for Linear', 'Sign in again in Settings → Connectors → Linear', null],
    // #869: ticket words with no tracker connected or named.
    ['No tracker is connected', 'Connect GitHub or Linear in Settings → Connectors', null],
  ];
  for (const [title, line, shot] of cards) {
    await page.evaluate((c) => window.__mockEmit('card', c), notice(title, line));
    await expect(page.locator('#card h1')).toHaveText(title);
    await expect(page.locator('#card .line')).toHaveText(line);
    await expect(page.locator('#card .keys button.main')).toHaveCount(0);
    expect(await whole()).toEqual([]);
    expect(await layoutProblems(page)).toEqual([]);
    if (shot) await expect(page).toHaveScreenshot(shot);
  }
});

// Issue 868 AC-2: a typed "Hyper, …" whose router could not run on words that name an action
// says why on a notice card, the problem as the title and where to fix it as the line (as the
// ticket refusals, #748), each whole (a card's lines are never wrapped), with Paste as text.
// Only "Commands have no key" and "Commands could not start" have a main button, Open Settings
// (#1086, the owner: "Sí, con botón", twice), which sends the card's serial.
test('pill-command-not-done', async ({ page }) => {
  // 2 × 20 pt padding, the title, one line and the keys (pill.rs `Card::size`).
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 20 + 42 });
  const whole = () => page.evaluate(() => [...document.querySelectorAll('#card h1, #card .line')]
    .filter((el) => el.scrollWidth > el.clientWidth + 1).map((el) => el.textContent));
  const cards = [
    ['Commands have no key', 'Add one in Settings → AI models → Voice commands', 'pill-command-not-done.png'],
    ['Commands could not start', 'Check Settings → Advanced → Voice commands model', 'pill-command-could-not-start.png'],
    ['Not done', 'Took too long', null],
    // A provider's own words stay in the steps (review B of PR 872); before the providers
    // are built.
    ['Not done', 'See why on the Commands page in Home', null],
    ['No AI model has a key', 'Add one in Settings → AI models', null],
  ];
  let clicks = 0;
  for (const [title, line, shot] of cards) {
    const fix = title === 'Commands have no key' || title === 'Commands could not start';
    await page.evaluate((c) => window.__mockEmit('card', {
      kind: 'command', serial: 9, step: c[2] ? 'confirm' : 'notice', title: c[0], lines: [c[1]], options: [],
      main: c[2] ? 'Open Settings' : null, second: 'Paste as text', attention: null, similar: [], note: null,
    }), [title, line, fix]);
    await expect(page.locator('#card h1')).toHaveText(title);
    await expect(page.locator('#card .line')).toHaveText(line);
    await expect(page.locator('#card .keys button.main')).toHaveCount(fix ? 1 : 0);
    expect(await whole()).toEqual([]);
    expect(await layoutProblems(page)).toEqual([]);
    if (shot) await expect(page).toHaveScreenshot(shot);
    if (fix) {
      await page.locator('#card .keys button.main').click();
      const sent = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'card_command_main').map((c) => c.args));
      clicks += 1;
      // Each card's own click is one more call, so a card whose click sends nothing fails.
      expect(sent).toEqual(Array(clicks).fill({ serial: 9 }));
    }
  }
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

// Issue 1194: the voice bars draw once per display frame while recording (AC-1, no 30 fps cap),
// nothing while still (AC-2), and a recording takes the display's current resolution (AC-3).
test('pill-voice-rate', async ({ page }) => {
  // The page gets frames 8.3 ms apart by their timestamps (120 Hz), whatever the machine's display
  // runs at (a hosted VM gives about 23 a second). A cap that reads the frame time, such as the old
  // 30 fps one, then draws one frame in four on any machine; drawing once a frame draws them all.
  // As a real display does, every callback waiting for a frame runs in one batch with one timestamp,
  // and the clock moves on once a frame; performance.now() reads the same clock.
  await page.addInitScript(() => {
    let now = performance.now();
    performance.now = () => now;
    const waiting = new Map();
    let id = 0, timer = 0;
    const frame = () => {
      timer = 0;
      now += 1000 / 120;
      const batch = [...waiting.values()];
      waiting.clear();
      for (const cb of batch) cb(now);
    };
    window.requestAnimationFrame = (cb) => {
      waiting.set(++id, cb);
      if (!timer) timer = setTimeout(frame, 8);
      return id;
    };
    window.cancelAnimationFrame = (n) => { waiting.delete(n); };
  });
  await open(page, 'pill.html', { width: 120, height: 32 });
  // Every redraw clears the canvas first: count the clears in the next `count` frames, however long
  // the machine takes for them. Once a frame means a redraw in at least 90% of them.
  const draws = (count) => page.evaluate((count) => new Promise((r) => {
    const ctx = document.querySelector('#pill canvas').getContext('2d');
    let n = 0, frames = 0;
    const clear = ctx.clearRect;
    ctx.clearRect = function (...a) { n++; return clear.apply(this, a); };
    const tick = () => {
      if (++frames < count) return requestAnimationFrame(tick);
      ctx.clearRect = clear;
      r(n);
    };
    requestAnimationFrame(tick);
  }), count);
  const onceAFrame = async (count) => expect(await draws(count)).toBeGreaterThanOrEqual(Math.floor(0.9 * count));
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'recording', label: '', hide_after_ms: null, retry: false }));
  await page.evaluate(() => { for (let i = 0; i < 20; i++) setTimeout(() => window.__mockEmit('level', (i % 5) / 5), i * 50); });
  await onceAFrame(60);
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'working', label: '', hide_after_ms: null, retry: false }));
  await onceAFrame(30);
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'done', label: 'Pasted', hide_after_ms: null, retry: false }));
  await draws(12);
  expect(await draws(30)).toBe(0);
  // A screen of another resolution: the next recording sizes the canvas for it.
  await page.evaluate(() => Object.defineProperty(window, 'devicePixelRatio', { value: 3, configurable: true }));
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'recording', label: '', hide_after_ms: null, retry: false }));
  const size = await page.locator('#pill canvas').evaluate((c) => [c.width, c.height, c.style.width]);
  expect(size).toEqual([3 * parseFloat(size[2]), 3 * 20, size[2]]);
});

// Issue 1194, the halves of AC-1 and AC-2 the rate check does not reach. The test steps the frames
// itself (no timer), so: the bars move on time, not frames, and end the same at 60 and 120 Hz
// (AC-1); and nothing is drawn while the page is hidden, then drawing comes back (AC-2).
test('pill-voice-time', async ({ page }) => {
  await page.addInitScript(() => {
    let now = performance.now();
    performance.now = () => now;
    const waiting = new Map();
    let id = 0;
    window.requestAnimationFrame = (cb) => { waiting.set(++id, cb); return id; };
    window.cancelAnimationFrame = (n) => { waiting.delete(n); };
    window.__clock = (t) => { now = t; };
    window.__frames = (count, ms) => {
      for (let k = 0; k < count; k++) {
        now += ms;
        const batch = [...waiting.values()];
        waiting.clear();
        for (const cb of batch) cb(now);
      }
    };
  });
  await open(page, 'pill.html', { width: 120, height: 32 });
  const settle = () => page.evaluate(() => new Promise((r) => setTimeout(r, 50)));
  // The bar heights of the last frame drawn after 300 ms at a level of 0.8 and 120 ms at 0.1.
  const heightsAt = async (hz) => {
    await page.evaluate(() => window.__mockEmit('pill', { kind: 'done', label: 'Pasted', hide_after_ms: null, retry: false }));
    await settle();
    // Both runs start at the same clock time, as the bars' idle stir follows the time.
    await page.evaluate(() => window.__clock(100000));
    await page.evaluate(() => window.__mockEmit('pill', { kind: 'recording', label: '', hide_after_ms: null, retry: false }));
    await settle();
    return page.evaluate((hz) => {
      const ms = 1000 / hz;
      const ctx = document.querySelector('#pill canvas').getContext('2d');
      let bars = [];
      const round = ctx.roundRect;
      const clear = ctx.clearRect;
      ctx.clearRect = function (...a) { bars = []; return clear.apply(this, a); };
      ctx.roundRect = function (...a) { bars.push(a[3]); return round.apply(this, a); };
      window.__mockEmit('level', 0.8);
      window.__frames(Math.round(300 / ms), ms);
      window.__mockEmit('level', 0.1);
      window.__frames(Math.round(120 / ms), ms);
      ctx.roundRect = round;
      ctx.clearRect = clear;
      return bars;
    }, hz);
  };
  const fast = await heightsAt(120);
  const slow = await heightsAt(60);
  expect(fast.length).toBe(11);
  expect(slow.length).toBe(11);
  // The level reached the bars: the idle stir alone stays under 4.2 (3 is the lowest height).
  expect(Math.max(...fast)).toBeGreaterThan(6);
  for (let i = 0; i < 11; i++) expect(Math.abs(fast[i] - slow[i])).toBeLessThan(0.1);
  // Hidden: no redraw for half a second of frames; shown again: drawing comes back.
  const clears = (hidden) => page.evaluate((hidden) => {
    Object.defineProperty(document, 'hidden', { value: hidden, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
    const ctx = document.querySelector('#pill canvas').getContext('2d');
    let n = 0;
    const clear = ctx.clearRect;
    ctx.clearRect = function (...a) { n++; return clear.apply(this, a); };
    window.__frames(60, 1000 / 120);
    ctx.clearRect = clear;
    return n;
  }, hidden);
  expect(await clears(true)).toBe(0);
  expect(await clears(false)).toBeGreaterThan(50);
});

// #723, the owner's answer on #832: a dictation that moved away from a silent microphone says so on
// its closing pill, drawn as "Raw text" is, at the width pill.rs gives it (`width_for`: 60 pt and
// 7.2 pt a character, at most 420). The longest line, the display's with a full headset name,
// fits with no overflow.
test('pill-microphone-moved', async ({ page }) => {
  const width = (label) => Math.min(420, Math.round(60 + label.length * 7.2));
  const moved = "Mac mic silent · used Alexis's AirPods Pro Max";
  await open(page, 'pill.html', { width: width(moved), height: 32 });
  await page.evaluate((label) => window.__mockEmit('pill', { kind: 'raw', label }), moved);
  await expect(page.locator('.label')).toHaveText(moved);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-microphone-moved.png');
  const longest = "Display mic silent · used Alexis's AirPods Pro Max";
  await page.setViewportSize({ width: width(longest), height: 32 });
  await page.evaluate((label) => window.__mockEmit('pill', { kind: 'raw', label }), longest);
  await expect(page.locator('.label')).toHaveText(longest);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-microphone-moved-longest.png');
});

// #1486 AC-1: a dictation cancelled after the key was released offers Undo on the pill, at the width
// pill.rs gives it (`width_for`), and a click on it asks the app.
test('pill-cancelled-undo', async ({ page }) => {
  const label = 'Cancelled · Undo';
  await open(page, 'pill.html', { width: Math.round(60 + label.length * 7.2), height: 32 });
  await page.evaluate((label) => window.__mockEmit('pill', { kind: 'undo', label, hide_after_ms: 3000, retry: false }), label);
  await expect(page.locator('.label')).toHaveText(label);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-cancelled-undo.png');
  await page.locator('.label').click();
  await expect.poll(async () => (await invokes(page, 'pill_clicked')).length).toBe(1);
});

// Spec 12 AC-97 (R-130): what the pill says of a question refused by Forget fits whole with Retry, drawn
// at the width pill.rs gives it (`width_for`). The whole sentence does not, in the widest pill.
test('pill-question-refused-by-forget', async ({ page }) => {
  const width = (label) => Math.min(420, Math.round(60 + label.length * 7.2));
  const cut = async (label) => {
    await page.setViewportSize({ width: width(label), height: 32 });
    await page.evaluate((label) => window.__mockEmit('pill', { kind: 'retry', label, hide_after_ms: null, retry: true }), label);
    await expect(page.locator('.label')).toHaveText(label);
    return page.locator('.label').evaluate((el) => el.scrollWidth > el.clientWidth + 1);
  };
  await open(page, 'pill.html', { width: 420, height: 32 });
  expect(await cut('Your knowledge is changing right now. Try again in a moment. · Retry')).toBe(true);
  expect(await cut('Your knowledge is changing right now · Retry')).toBe(false);
  expect(await layoutProblems(page)).toEqual([]);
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

// Specs/1291-alerts AC-20, AC-21 (R-7, R-20, R-24): an alert with to-dos has Later (⌘K) beside
// Close; open, its choices are rows with their digits, "At 16:00" first as 0, and only Back is left.
// Each click names the to-dos the card showed. With no to-do there is no Later.
test('pill-alert-later', async ({ page }) => {
  const choices = [
    [0, 'At 16:00', ''], [1, 'In 30 minutes', '16:20'], [2, 'In 1 hour', '16:50'], [3, 'In 3 hours', '18:50'],
    [4, 'Tomorrow', 'Sat 28, 09:00'], [5, 'Monday', 'Mon 30, 09:00'], [6, 'Pick a day and time', ''],
  ].map(([key, label, at]) => ({ key, label, at }));
  const show = (later) => page.evaluate((c) => window.__mockEmit('card', c), {
    kind: 'alert', title: 'Send the numbers', detail: 'Due at 16:00 · in 10 min', action: 'Open Today', link: null, copy: null, later,
  });
  // pill.rs `Card::size`: the alert, and 32 pt for each choice.
  const height = 40 + 24 + 20 + 42;
  await open(page, 'pill.html', { width: 360, height });
  await show({ todos: [7], choices: [] });
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  const buttons = page.locator('#card .keys button');
  await expect(buttons).toHaveText(['Open Today↵', 'Later⌘K', 'Closeesc']);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-alert-todo.png');
  await buttons.nth(1).click();
  expect(await invokes(page, 'card_later')).toEqual([{ todos: [7] }]);

  await page.setViewportSize({ width: 360, height: height + 7 * 32 });
  await show({ todos: [7], choices });
  const rows = page.locator('#card .task.pick');
  await expect(rows).toHaveCount(7);
  await expect(rows.nth(0).locator('kbd')).toHaveText('0');
  await expect(rows.nth(0).locator('span')).toHaveText('At 16:00');
  await expect(rows.nth(0).locator('em')).toHaveCount(0);
  await expect(rows.nth(2)).toHaveText(/^\s*2\s*In 1 hour\s*16:50\s*$/);
  await expect(buttons).toHaveText(['Backesc']);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-alert-later.png');
  await rows.nth(2).click();
  expect(await invokes(page, 'card_later_pick')).toEqual([{ todos: [7], choice: 2 }]);
  await buttons.nth(0).click();
  expect(await invokes(page, 'card_later_back')).toHaveLength(1);
  expect(await invokes(page, 'card_dismiss')).toHaveLength(0);

  await show(null);
  await expect(buttons).toHaveText(['Open Today↵', 'Closeesc']);

  // R-10: a meeting comes first, with Join; the to-do is on a second line, so Later stays.
  await page.setViewportSize({ width: 360, height: height + 20 });
  await page.evaluate((c) => window.__mockEmit('card', c), {
    kind: 'alert', title: 'Weekly planning in 2 min', detail: '10:00–10:30\nAlso: Call Ana', action: 'Join', link: null, copy: null, later: { todos: [7], choices: [] },
  });
  await expect(buttons).toHaveText(['Join↵', 'Later⌘K', 'Closeesc']);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-alert-meeting.png');

  // A long title, of a to-do or a meeting, stays on its line: it never covers the time below it.
  await page.setViewportSize({ width: 360, height });
  await page.evaluate((c) => window.__mockEmit('card', c), {
    kind: 'alert', title: 'Send the numbers of the second half to the finance team', detail: 'Due at 16:00 · in 10 min', action: 'Open Today', link: null, copy: null, later: { todos: [7], choices: [] },
  });
  const title = page.locator('#card h1');
  await expect(title).toContainText('to the finance team');
  expect(await title.evaluate((el) => el.scrollHeight <= el.clientHeight && el.scrollWidth > el.clientWidth)).toBe(true);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-alert-long-title.png');
});

// Spec 1291, R-6: the pointer or a key on a card tells Rust it is in use, at most once a second, so
// it does not give way to an alert; with no card nothing is sent.
test('pill-card-touched', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 20 + 42 });
  await page.mouse.move(10, 10);
  await page.evaluate(() => window.__mockEmit('card', { kind: 'alert', title: 'Edited text', detail: 'Shorter text.', action: 'Copy', link: null, copy: 'Shorter text.' }));
  await expect(page.locator('#card .text')).toBeVisible();
  expect(await invokes(page, 'sheet_touched')).toHaveLength(0);
  await page.mouse.move(100, 40);
  await page.mouse.move(120, 50);
  await expect.poll(() => invokes(page, 'sheet_touched')).toHaveLength(1);
  // The page's clock stands still (open), and the limit is by that clock.
  await page.clock.setFixedTime(new Date('2026-11-27T09:30:01+01:00'));
  await page.keyboard.press('a');
  await expect.poll(() => invokes(page, 'sheet_touched')).toHaveLength(2);
});

// Issue 692: a missing permission is named on Hyper's card, one card for several, and its Fix
// opens Setup check. The words are permission_notice.rs `card` (its tests pin the same text).
for (const [name, title, detail] of [
  ['input-monitoring', "Hyper can't hear the dictation key", 'Input Monitoring is off for HyperMe.'],
  ['accessibility', "Hyper can't paste your words", 'Accessibility is off for HyperMe.'],
  ['microphone', "Hyper can't hear you", 'Microphone access is off for HyperMe.'],
  ['several', 'HyperMe needs 3 permissions', 'Input Monitoring, Accessibility, Microphone'],
  // #1550: the longer name of macOS 27.3.
  ['macos-27-3', "Hyper can't paste your words", 'System & App Protection Override is off.'],
  ['several-macos-27-3', 'HyperMe needs 3 permissions', 'System & App Protection Override and 2 more'],
]) {
  test(`pill-permission-card-${name}`, async ({ page }) => {
    // 2 × 20 pt padding, the title, one line and the keys (pill.rs `Card::size` for an alert).
    await open(page, 'pill.html', { width: 360, height: 40 + 24 + 20 + 42 });
    await page.evaluate((c) => window.__mockEmit('card', c), { kind: 'alert', title, detail, action: 'Fix', link: 'hyperme://settings/setup', copy: null });
    await expect(page.locator('#card')).toContainText(title);
    await expect(page.locator('#card')).toContainText(detail);
    await expect(page.locator('#card .keys button.main')).toHaveText('Fix');
    await expect(page.locator('#card .keys button').nth(1)).toBeVisible();
    expect(await layoutProblems(page)).toEqual([]);
    await expect(page).toHaveScreenshot(`pill-permission-card-${name}.png`);
    await page.locator('#card .keys button.main').click();
    expect(await page.evaluate(() => window.__mockCalls)).toContain('card_action');
  });
}

// --- The quick sheet (spec 391, slice 3) --------------------------------------------------------
// Rust opens it with the pill's `sheet` view when the native bubble is clicked; here a check
// sends that view itself. Sheet keys come from Rust's card-keys tap as `sheet-key` events.

const sheetNow = Date.UTC(2026, 10, 27, 9, 30);
const sheetTurn = (id, question, answer) => ({ id, asked_ms: sheetNow, question, answer, state: 'answered', message: null, model: 'fake', has_audio: false });
const sheetItem = (id, minutes, text, app, state = 'done') => ({
  id, started_ms: sheetNow - minutes * 60000, app, language: 'en', text, state, message: state === 'failed' ? 'No connection' : null,
  has_audio: true, sample: false, audio_ms: 12000, heard: null, instruction: null, actions: [],
});
// The Chat and Dictations tabs read through Home's own commands (sheet.rs, D-7).
const sheetFixtures = () => ({
  chat_threads: [{ id: 2, started_ms: sheetNow - 60000, updated_ms: sheetNow - 60000, question: 'When is the dentist?', turns: 2 }],
  chat_turns: [
    sheetTurn(21, 'When is the dentist?', 'Tomorrow at 10. <img src=x onerror="window.__xss=1"> https://example.com/visit'),
    sheetTurn(22, 'And the address?', 'Main Street 4, second floor.'),
  ],
  home_page: [
    sheetItem(14, 3, 'Send the weekly update to the team before lunch.', 'Mail'),
    sheetItem(13, 20, '', 'Slack', 'failed'),
    sheetItem(12, 95, 'Remind me to review the design tokens pull request, and to book the room for the offsite next month.', 'Notes'),
  ],
});

// `then` runs in the page after the fixtures are set, for overrides that are functions.
async function openSheet(page, size = { width: 420, height: 520 }, overrides = {}, then = null) {
  await page.addInitScript(({ fixtures, overrides }) => {
    window.__mockOverrides = { ...fixtures, ...overrides };
  }, { fixtures: sheetFixtures(), overrides });
  if (then) await page.addInitScript(then);
  await open(page, 'pill.html', size);
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'sheet', label: '', hide_after_ms: null, retry: false }));
  await expect(page.locator('#sheet [role="tab"]').first()).toBeVisible();
  // The sheet's rise (R-15) ends before anything is measured.
  await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished)));
}

const sheetKey = (page, key) => page.evaluate((k) => window.__mockEmit('sheet-key', k), key);
const invokes = (page, cmd) => page.evaluate((c) => window.__mockInvokes.filter((i) => i.cmd === c).map((i) => i.args), cmd);

// AC-15 (sheet images), R-15, R-16, R-18 to R-21: the sheet opens on the tab sheet_open names,
// with the date, Open in HyperMe, four tabs with Today's and Waiting's counts, and each tab's
// rows; dark in both appearances; tabs switch by click and by ⌘1 to ⌘4.
test('sheet', async ({ page, baseURL }) => {
  const outside = [];
  page.on('request', (r) => {
    if (!r.url().startsWith(`${baseURL}/`)) outside.push(r.url());
  });
  await openSheet(page);
  const sheet = page.locator('#sheet');
  await expect(sheet.locator('header')).toContainText('Friday 27 November');
  await expect(sheet.locator('header button.pop')).toHaveText('Open in HyperMe');
  await expect(sheet.locator('[role="tab"]')).toHaveText(['Today4', 'Waiting2', 'Chat', 'Dictations']);
  await expect(sheet.locator('[role="tab"][aria-selected="true"]')).toHaveText('Today4');
  // Today: the next event, the open tasks in Home's rows, and the done count folded.
  await expect(sheet.locator('[data-piece="meeting-line"]')).toHaveCount(1);
  await expect(sheet.locator('[data-piece="meeting-line"]')).toContainText('Design review');
  await expect(sheet.locator('[data-piece="task-row"] .title')).toHaveText([
    'Review the design tokens pull request', 'Send the weekly update', 'Book the team offsite room', 'Slides for the quarterly planning review',
  ]);
  // #1029 AC-1, AC-2, AC-4: the mail task's sender first, cut shorter than in Home; every row's
  // source; at rest no button but the checks, and no ⋯ (the sheet offers only Done).
  const mail = sheet.locator('[data-piece="task-row"][data-source="mail"]');
  await expect(mail.locator('.sender')).toHaveText('Alexandra Moreno-Villanueva');
  await expect(sheet.locator('[data-piece="task-row"] .source')).toHaveText(['GitHub', 'Linear', 'You', 'Mail']);
  await expect(sheet.locator('[data-piece="task-row"] .check')).toHaveCount(4);
  // Only the mail row has actions (Reply, Draft), folded at rest; no row has ⋯.
  await expect(sheet.locator('[data-piece="task-row"] .actions')).toHaveCount(1);
  expect(await opened(sheet.locator('[data-piece="task-row"][data-source="mail"]'))).toBe(false);
  await expect(sheet.locator('[data-piece="task-row"] .overflow')).toHaveCount(0);
  expect(await mail.locator('.sender').evaluate((el) => el.scrollWidth > el.clientWidth)).toBe(true);
  await expect(sheet.locator('.done-line')).toHaveText('2 done');
  // Dark in both appearances (R-15): the sheet's root takes the dark scope.
  expect(await sheet.evaluate((el) => getComputedStyle(el).getPropertyValue('--color-label').trim())).toMatch(/^(#ffffffd8|rgba\(255, 255, 255, 0\.847\))$/);
  await expect(page).toHaveScreenshot('sheet-today.png');
  expect(await layoutProblems(page)).toEqual([]);
  // #1029 AC-6 (owner on #1048: "Sí, también"): on hover the mail row shows Reply and Draft under
  // its text, the text where it was. (The panel never takes keyboard focus; its keys arrive as
  // `key()` events, so it offers them by pointer.)
  const mailReply = mail.getByRole('button', { name: 'Reply', exact: true });
  const mailText = await mail.locator('.text').boundingBox();
  await mail.hover();
  await expect(mailReply).toBeVisible();
  await expect(mail.getByRole('button', { name: 'Draft', exact: true })).toBeVisible();
  expect(await mail.locator('.text').boundingBox()).toEqual(mailText);
  expect((await mailReply.boundingBox()).y).toBeGreaterThanOrEqual(mailText.y + mailText.height - 1);
  expect(await layoutProblems(page)).toEqual([]);
  await page.mouse.move(0, 0);
  expect(await opened(mail)).toBe(false);

  // Waiting (R-19): each item with its source, one line and Review; ⌘2 shows it.
  await sheetKey(page, 'tab-2');
  await expect(sheet.locator('[role="tab"][aria-selected="true"]')).toHaveText('Waiting2');
  await expect(sheet.locator('[data-piece="waiting-row"]')).toHaveCount(2);
  await expect(sheet.locator('[data-piece="waiting-row"]').first()).toContainText('Allow HyperMe to create a draft?');
  await expect(sheet.locator('[data-piece="waiting-row"] button')).toHaveText(['Review', 'Review']);
  expect(await page.evaluate(() => window.__mockCalls)).toContain('home_waiting');
  await expect(page).toHaveScreenshot('sheet-waiting.png');
  expect(await layoutProblems(page)).toEqual([]);

  // Chat (R-20): the newest thread's turns as plain text, never HTML, and the way to older chats.
  await sheet.locator('[role="tab"]', { hasText: 'Chat' }).click();
  await expect(sheet.locator('[data-piece="chat-turn"]')).toHaveCount(2);
  const answer = sheet.locator('[data-piece="chat-turn"] .answer').first();
  await expect(answer).toContainText('<img src=x onerror=');
  await expect(answer.locator('img')).toHaveCount(0);
  expect(await page.evaluate(() => window.__xss)).toBeUndefined();
  await expect(sheet.locator('button.older')).toHaveText('Older chats in HyperMe');
  expect(await invokes(page, 'chat_threads')).toEqual([{ before: null, limit: 1 }]);
  await expect(page).toHaveScreenshot('sheet-chat.png');
  expect(await layoutProblems(page)).toEqual([]);
  // A link opens through Chat's own command (web links only).
  await answer.locator('a').click();
  expect(await invokes(page, 'chat_open_link')).toEqual([{ url: 'https://example.com/visit', thread: 2 }]);

  // Dictations (R-21): the last ten, one line each; a failed one shows Retry.
  await sheetKey(page, 'tab-4');
  await expect(sheet.locator('.dictation')).toHaveCount(3);
  expect(await invokes(page, 'home_page')).toEqual([{ before: null, limit: 10 }]);
  const lines = await sheet.locator('.dictation .text').evaluateAll((els) => els.map((e) => e.scrollHeight <= parseFloat(getComputedStyle(e).lineHeight) * 1.5));
  expect(lines).toEqual([true, true, true]);
  await expect(sheet.locator('.dictation button.retry')).toHaveCount(1);
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot('sheet-dictations.png');
  expect(await layoutProblems(page)).toEqual([]);
  await sheet.locator('.dictation button.retry').click();
  expect(await invokes(page, 'home_retry')).toEqual([{ id: 13 }]);
  await sheet.locator('.dictation').first().click();
  expect(await invokes(page, 'home_copy')).toEqual([{ id: 14 }]);
  await expect(sheet.locator('.note')).toHaveText('Copied');

  // Back to Today reads it again (R-28).
  await sheetKey(page, 'tab-1');
  await expect(sheet.locator('[role="tab"][aria-selected="true"]')).toHaveText('Today4');
  expect(await invokes(page, 'sheet_today')).toHaveLength(1);
  expect(outside).toEqual([]);
});

// AC-15, R-22: each tab with nothing to show says its one line.
test('sheet-empty', async ({ page }) => {
  const emptyToday = { lines: [], done_today: 0, waiting: [], tomorrow: '2026-11-28', today: '2026-11-27', meetings: [], has_new: false };
  await openSheet(page, undefined, {
    sheet_open: {
      tab: 'today', today: { page: emptyToday, count: 0 }, waiting: [],
      empty: ['Nothing for today yet. Ask "Hyper, add a task …"', 'Nothing waiting', 'No chats yet', 'No dictations yet'],
    },
    sheet_today: { page: emptyToday, count: 0 },
    home_waiting: [],
    chat_threads: [],
    home_page: [],
  });
  const sheet = page.locator('#sheet');
  await expect(sheet.locator('[role="tab"]')).toHaveText(['Today', 'Waiting', 'Chat', 'Dictations']);
  const empties = ['Nothing for today yet. Ask "Hyper, add a task …"', 'Nothing waiting', 'No chats yet', 'No dictations yet'];
  for (const [i, line] of empties.entries()) {
    await sheetKey(page, `tab-${i + 1}`);
    await expect(sheet.locator('.empty')).toHaveText(line);
    await expect(page).toHaveScreenshot(`sheet-empty-${i + 1}.png`);
    expect(await layoutProblems(page)).toEqual([]);
  }
  // No thread: Chat asks for no turns.
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('chat_turns');
});

// AC-15, R-39: each tab at the smallest size (360 by 400) and at a large one (900 by 800), with
// nothing clipped or overlapping.
for (const [name, size] of [['small', { width: 360, height: 400 }], ['large', { width: 900, height: 800 }]]) {
  test(`sheet-${name}`, async ({ page }) => {
    await openSheet(page, size);
    for (let tab = 1; tab <= 4; tab++) {
      await sheetKey(page, `tab-${tab}`);
      await expect(page.locator('#sheet [role="tab"]').nth(tab - 1)).toHaveAttribute('aria-selected', 'true');
      await expect(page.locator('#sheet .content > *').first()).toBeVisible();
      expect(await layoutProblems(page)).toEqual([]);
      const box = await page.locator('#sheet').boundingBox();
      expect([box.width, box.height]).toEqual([size.width, size.height]);
    }
    await sheetKey(page, 'tab-1');
    await expect(page).toHaveScreenshot(`sheet-${name}.png`);
  });
}

// AC-8, AC-10 (page half), R-25, R-27: ↑ and ↓ move between rows, ↵ does the row's main action
// (a task: done through Home's own command, ⌘Z undoes it), ⌘↵ its second, ⌘1 to ⌘4 switch tabs,
// ⌘↑ pops out to the same place in Home, Esc closes; the buttons show their keys only while the
// sheet holds them, and say to click once the user typed.
test('sheet-keys', async ({ page }) => {
  // Done on a mirrored issue returns "Close … in GitHub too?"; the first ⌘Z fails once.
  await openSheet(page, undefined, {}, () => {
    let failOnce = true;
    window.__mockOverrides.tasks_act = ({ id, action }) => {
      if (action === 'undone' && failOnce) {
        failOnce = false;
        throw new Error('The task list could not be written');
      }
      return action === 'done' ? { task: id, question: 'Close #12 in GitHub too?' } : null;
    };
  });
  const sheet = page.locator('#sheet');
  const rows = sheet.locator('[data-piece="task-row"]');
  // Review of PR 425: the sheet's rows offer only Done; no Tomorrow, Rename or Drop, and a
  // double-click never opens a field that would take the keyboard (R-24).
  await expect(rows.first().locator('.tools')).toHaveCount(0);
  await rows.first().locator('.title').dblclick();
  await expect(rows.locator('input')).toHaveCount(0);
  await sheetKey(page, 'down');
  await expect(rows.nth(0)).toHaveClass(/sel/);
  await sheetKey(page, 'down');
  await sheetKey(page, 'down');
  await sheetKey(page, 'down');
  await sheetKey(page, 'down');
  await expect(rows.nth(3)).toHaveClass(/sel/);
  await sheetKey(page, 'up');
  await sheetKey(page, 'up');
  await expect(rows.nth(1)).toHaveClass(/sel/);
  await expect(rows.nth(2)).not.toHaveClass(/sel/);
  // ↵ marks the selected task done, once even when pressed twice fast (review of PR 425), and
  // ⌘Z puts it back, both through tasks_act. A ⌘Z that fails can be pressed again.
  await page.evaluate(() => {
    window.__mockEmit('sheet-key', 'enter');
    window.__mockEmit('sheet-key', 'enter');
  });
  // A mirrored issue: the note line asks the offer's question (owner, 4 December 2026).
  await expect(sheet.locator('.note.ask')).toHaveText('Close #12 in GitHub too?');
  // ⌘Z is another key: the offer is left unanswered, and the done is undone.
  await sheetKey(page, 'undo');
  await expect(sheet.locator('.note')).toContainText('could not be written');
  await expect(sheet.locator('.note.ask')).toHaveCount(0);
  await sheetKey(page, 'undo');
  expect(await invokes(page, 'tasks_act')).toEqual([
    { id: 2, action: 'done', value: null },
    { id: 2, action: 'undone', value: null },
    { id: 2, action: 'undone', value: null },
  ]);
  // Nothing to say: the note line is empty and takes no room (D-17).
  await expect(sheet.locator('footer .note')).toHaveText('');
  await expect(sheet.locator('footer')).toHaveClass(/quiet/);
  // The GitHub offer left unanswered is never a silent No (review of PR 425).
  expect(await invokes(page, 'tasks_close_at_source')).toEqual([]);
  // Nothing more to undo.
  await sheetKey(page, 'undo');
  expect(await invokes(page, 'tasks_act')).toHaveLength(3);
  // A click on a row's check does the same as Home's.
  await rows.nth(0).locator('.check').click();
  expect((await invokes(page, 'tasks_act')).at(-1)).toEqual({ id: 1, action: 'done', value: null });

  // Waiting: ↵ is Review, which opens the item's place through Rust (R-19).
  await sheetKey(page, 'tab-2');
  await sheetKey(page, 'down');
  await sheetKey(page, 'enter');
  expect(await invokes(page, 'sheet_review')).toEqual([{ place: { kind: 'account', account: 'google:personal' } }]);

  // Dictations: ↵ copies, ⌘↵ pastes again into the app in front (R-21).
  await sheetKey(page, 'tab-4');
  await sheetKey(page, 'down');
  await sheetKey(page, 'enter');
  await sheetKey(page, 'cmd-enter');
  expect(await invokes(page, 'home_copy')).toEqual([{ id: 14 }]);
  expect(await invokes(page, 'home_paste')).toEqual([{ id: 14 }]);

  // The keys show only while the sheet holds them (R-25).
  const pop = sheet.locator('header button.pop');
  await expect(pop).toHaveText('Open in HyperMe');
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(pop).toHaveText('Open in HyperMe⌘↑');
  await expect(sheet.locator('.hint')).toHaveCount(0);
  await page.evaluate(() => window.__mockEmit('card-keys', 'click'));
  await expect(pop).toHaveText('Open in HyperMe');
  await expect(sheet.locator('.hint')).toHaveText('Click to choose');
  await page.evaluate(() => window.__mockEmit('card-keys', 'unavailable'));
  await expect(sheet.locator('.hint')).toHaveText('Keys need Accessibility · click');
  expect(await layoutProblems(page)).toEqual([]);

  // ⌘↑ on Chat opens Home on the thread shown, and the sheet closes on that tab.
  await sheetKey(page, 'tab-3');
  await expect(sheet.locator('[data-piece="chat-turn"]')).toHaveCount(2);
  await sheetKey(page, 'pop-out');
  expect(await invokes(page, 'sheet_pop_out')).toEqual([{ tab: 'chat', thread: 2 }]);
  await expect(sheet).toHaveCount(0);
  expect(await invokes(page, 'sheet_closed')).toEqual([{ tab: 'chat' }]);
});

// R-26, R-27: Esc closes the sheet on the tab shown; the header's button pops out from Today to
// Home's Home page; Older chats opens Home → Chat.
test('sheet-close', async ({ page }) => {
  await openSheet(page);
  await sheetKey(page, 'tab-2');
  // AC-11 (review of PR 425): the sheet view sent again while open leaves it as it is.
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'sheet', label: '', hide_after_ms: null, retry: false }));
  await expect(page.locator('#sheet [role="tab"][aria-selected="true"]')).toHaveText(/Waiting/);
  expect(await invokes(page, 'sheet_open')).toHaveLength(1);
  await sheetKey(page, 'escape');
  await expect(page.locator('#sheet')).toHaveCount(0);
  expect(await invokes(page, 'sheet_closed')).toEqual([{ tab: 'waiting' }]);
  // The page's close asks Rust to hide the panel (review of PR 425).
  expect(await invokes(page, 'sheet_close')).toHaveLength(1);
  // Opened again, Esc is no longer for the old sheet: one close per sheet.
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'sheet', label: '', hide_after_ms: null, retry: false }));
  await page.locator('#sheet header button.pop').click();
  expect(await invokes(page, 'sheet_pop_out')).toEqual([{ tab: 'today', thread: null }]);
  await expect(page.locator('#sheet')).toHaveCount(0);
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'sheet', label: '', hide_after_ms: null, retry: false }));
  await sheetKey(page, 'tab-3');
  await page.locator('#sheet button.older').click();
  expect((await invokes(page, 'sheet_pop_out')).at(-1)).toEqual({ tab: 'chat', thread: null });
  expect(await invokes(page, 'sheet_closed')).toEqual([{ tab: 'waiting' }, { tab: 'today' }, { tab: 'chat' }]);
  // A dictation's pill replaces the sheet, which closes on its tab too.
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'sheet', label: '', hide_after_ms: null, retry: false }));
  await expect(page.locator('#sheet')).toBeVisible();
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'recording', label: '', hide_after_ms: null, retry: false }));
  await expect(page.locator('#sheet')).toHaveCount(0);
  expect(await invokes(page, 'sheet_closed')).toHaveLength(4);
});

// R-18, the owner's decision of 4 December 2026 ("Ask in the panel"): after Done on a mirrored
// issue the note line asks "Close … in GitHub too?" with Yes. ↵ answers yes only once the
// question has been on screen 400 ms, and never when a key came while Done ran (click-only); an
// early ↵ is swallowed (review of PR 446). Yes always works by click. Any other key, a tab switch
// or closing the sheet leaves the offer unanswered, and the key does its own job. Nothing is
// closed in GitHub without that yes.
test('sheet-github-close', async ({ page }) => {
  await openSheet(page, undefined, {}, () => {
    window.__mockOverrides.tasks_act = ({ id, action }) => (action === 'done' ? { task: id, question: `Close #${id} in GitHub too?` } : null);
  });
  const sheet = page.locator('#sheet');
  const ask = sheet.locator('.note.ask');
  const yes = sheet.locator('footer button.yes');
  const closes = () => invokes(page, 'tasks_close_at_source');
  const acts = async () => (await invokes(page, 'tasks_act')).length;
  // A fast double ↵ (50 ms apart) marks one task done and closes nothing in GitHub.
  await sheetKey(page, 'down');
  await sheetKey(page, 'enter');
  await page.waitForTimeout(50);
  await sheetKey(page, 'enter');
  await expect(ask).toHaveText('Close #1 in GitHub too?');
  expect(await closes()).toEqual([]);
  expect(await acts()).toBe(1);
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(yes).toHaveText('Yes↵');
  expect(await layoutProblems(page)).toEqual([]);
  // After the delay, ↵ answers yes.
  await page.waitForTimeout(450);
  await sheetKey(page, 'enter');
  await expect(ask).toHaveCount(0);
  await expect(sheet.locator('.note')).toHaveText('Closed in GitHub');
  expect(await closes()).toEqual([{ task: 1, close: true }]);
  expect(await acts()).toBe(1);
  // Done then ↓ ↵ at once: the ↓ leaves the offer and moves, the ↵ marks the next row done; its
  // own offer then waits.
  await sheetKey(page, 'enter');
  await expect(ask).toBeVisible();
  await page.evaluate(() => {
    window.__mockEmit('sheet-key', 'down');
    window.__mockEmit('sheet-key', 'enter');
  });
  await expect(ask).toHaveText('Close #2 in GitHub too?');
  expect(await closes()).toHaveLength(1);
  // A key that came while Done ran makes the offer click-only: ↵ never answers it, Yes does.
  await page.evaluate(() => {
    window.__mockOverrides.tasks_act = ({ id, action }) =>
      new Promise((done) => setTimeout(() => done(action === 'done' ? { task: id, question: `Close #${id} in GitHub too?` } : null), 100));
  });
  await sheetKey(page, 'up');
  await page.evaluate(() => {
    window.__mockEmit('sheet-key', 'enter');
    setTimeout(() => window.__mockEmit('sheet-key', 'enter'), 30);
  });
  await expect(ask).toHaveText('Close #1 in GitHub too?');
  await expect(yes).toHaveText('Yes');
  await page.waitForTimeout(450);
  await sheetKey(page, 'enter');
  expect(await closes()).toHaveLength(1);
  await expect(ask).toBeVisible();
  await yes.click();
  expect(await closes()).toHaveLength(2);
  // A tab switch leaves it unanswered.
  await sheetKey(page, 'down');
  await sheetKey(page, 'enter');
  await expect(ask).toBeVisible();
  await sheetKey(page, 'tab-2');
  await expect(ask).toHaveCount(0);
  // Closing the sheet leaves it unanswered.
  await sheetKey(page, 'tab-1');
  await sheetKey(page, 'down');
  await sheetKey(page, 'enter');
  await expect(ask).toBeVisible();
  await page.evaluate(() => window.__mockEmit('pill-hidden', null));
  await expect(sheet).toHaveCount(0);
  expect(await closes()).toHaveLength(2);
});

// R-26: a key or a move of the pointer on the sheet tells Rust it is in use, so its two quiet
// minutes start again; moves reach Rust at most once a second.
test('sheet-touched', async ({ page }) => {
  await openSheet(page);
  await page.mouse.move(100, 200);
  await page.mouse.move(120, 220);
  await page.mouse.move(140, 240);
  await expect.poll(() => invokes(page, 'sheet_touched')).toHaveLength(1);
  await sheetKey(page, 'down');
  await expect.poll(() => invokes(page, 'sheet_touched')).toHaveLength(2);
});

// Design, failure modes: a store that cannot be read shows "Could not load" with Retry on that
// tab; the others work.
test('sheet-failures', async ({ page }) => {
  await openSheet(page, undefined, {
    sheet_open: {
      tab: 'today', today: null, waiting: [],
      empty: ['Nothing for today yet. Ask "Hyper, add a task …"', 'Nothing waiting', 'No chats yet', 'No dictations yet'],
    },
  }, () => {
    window.__mockOverrides.home_page = () => { throw new Error('The history could not be read'); };
  });
  const sheet = page.locator('#sheet');
  await expect(sheet.locator('.unread')).toContainText('Could not load');
  await sheet.locator('.unread button').click();
  await expect(sheet.locator('[data-piece="task-row"]')).toHaveCount(4);
  await sheetKey(page, 'tab-4');
  await expect(sheet.locator('.unread')).toContainText('Could not load');
  await sheetKey(page, 'tab-3');
  await expect(sheet.locator('[data-piece="chat-turn"]')).toHaveCount(2);
  expect(await layoutProblems(page)).toEqual([]);
});

// Review of PR 425: an answer still coming (a turn `asking`) says "Thinking…", as in Home.
test('sheet-chat-thinking', async ({ page }) => {
  await openSheet(page, undefined, {
    chat_turns: [{ id: 31, asked_ms: sheetNow, question: 'Where is the offsite?', answer: null, state: 'asking', message: null, model: 'fake', has_audio: false }],
  });
  await sheetKey(page, 'tab-3');
  await expect(page.locator('#sheet [data-piece="chat-turn"] .answer')).toHaveText('Thinking…');
  await expect(page.locator('#sheet [data-piece="chat-turn"]')).toHaveAttribute('aria-busy', 'true');
});

// --- The ask box (spec 391, slice 4) ------------------------------------------------------------

const askBox = (page) => page.locator('#sheet input.ask-box');

// QS-1, R-23, R-24, AC-9: one ask box on every tab, which takes the keyboard only when clicked;
// a question goes through the router and opens a thread on the Chat tab, a follow-up continues
// it, and a command's card takes the sheet's place (Rust replaces the view).
test('sheet-ask', async ({ page }) => {
  await openSheet(page, undefined, {}, () => {
    window.__mockOverrides.sheet_ask = ({ text }) => (text.startsWith('add a task') ? { kind: 'card' } : { kind: 'thread', thread: 2 });
  });
  const box = askBox(page);
  // On every tab, and opened by a click it does not have the cursor (R-24).
  for (const tab of [1, 2, 3, 4]) {
    await sheetKey(page, `tab-${tab}`);
    await expect(box).toBeVisible();
  }
  await sheetKey(page, 'tab-1');
  await expect(box).not.toBeFocused();
  expect(await invokes(page, 'sheet_ask_focus')).toHaveLength(0);
  // A click takes the cursor: Rust makes the panel key.
  await box.click();
  await expect(box).toBeFocused();
  expect(await invokes(page, 'sheet_ask_focus')).toHaveLength(1);
  // While the box has the cursor, no sheet key acts (AC-10).
  await sheetKey(page, 'down');
  await expect(page.locator('#sheet [data-piece="task-row"].sel')).toHaveCount(0);
  // A question from Today opens a thread, shown on the Chat tab.
  await box.fill('when is the dentist?');
  await box.press('Enter');
  expect(await invokes(page, 'sheet_ask')).toEqual([{ thread: null, text: 'when is the dentist?' }]);
  await expect(page.locator('#sheet [role="tab"][aria-selected="true"]')).toHaveText('Chat');
  await expect(box).toHaveValue('');
  await expect(box).toBeFocused();
  await expect(page.locator('#sheet [data-piece="chat-turn"]')).toHaveCount(2);
  // The follow-up continues the thread shown (R-20).
  await box.fill('and the address?');
  await box.press('Enter');
  expect((await invokes(page, 'sheet_ask')).at(-1)).toEqual({ thread: 2, text: 'and the address?' });
  // A command: its card replaces the sheet; the box is emptied.
  await box.fill('add a task call the bank');
  await box.press('Enter');
  expect((await invokes(page, 'sheet_ask')).at(-1)).toEqual({ thread: 2, text: 'add a task call the bank' });
  await expect(box).toHaveValue('');
  // Esc in the box gives the keyboard back, and the sheet stays (R-24).
  await box.press('Escape');
  await expect(box).not.toBeFocused();
  expect(await invokes(page, 'sheet_ask_release')).toEqual([{ escape: true }]);
  await expect(page.locator('#sheet')).toBeVisible();
  expect(await invokes(page, 'sheet_close')).toHaveLength(0);
  await expect(page).toHaveScreenshot('sheet-ask.png');
  expect(await layoutProblems(page)).toEqual([]);
});

// R-20: New on the Chat tab starts a thread; the next question does not continue the one shown.
test('sheet-ask-new-thread', async ({ page }) => {
  await openSheet(page, undefined, { sheet_ask: { kind: 'thread', thread: 3 } });
  await sheetKey(page, 'tab-3');
  await page.locator('#sheet button.new').click();
  await askBox(page).click();
  await askBox(page).fill('where is the offsite?');
  await askBox(page).press('Enter');
  expect(await invokes(page, 'sheet_ask')).toEqual([{ thread: null, text: 'where is the offsite?' }]);
});

// R-23: the answer streams into the Chat tab as `chat://progress`; a failed ask keeps the text
// and says why in the note line.
test('sheet-ask-streams-and-fails', async ({ page }) => {
  await openSheet(page, undefined, {}, () => {
    window.__mockOverrides.sheet_ask = ({ text }) => {
      if (text === 'fail') throw new Error('Commands need the speech and cleanup keys; add them in Settings');
      return new Promise(() => {});
    };
  });
  const box = askBox(page);
  // Asked from Today, a failure brings Today back with the words kept (review of PR 461).
  await box.click();
  await box.fill('fail');
  await box.press('Enter');
  await expect(page.locator('#sheet footer .note')).toContainText('Commands need the speech and cleanup keys');
  await expect(box).toHaveValue('fail');
  await expect(page.locator('#sheet [role="tab"][aria-selected="true"]')).toHaveText(/Today/);
  // The box has the cursor, so ⌘3 is not taken: the tab is clicked, and the box lets go once
  // the press is over, keeping the typing guard (review of PR 461).
  await page.locator('#sheet [role="tab"]', { hasText: 'Chat' }).click();
  await expect.poll(() => invokes(page, 'sheet_ask_release')).toEqual([{ escape: false }]);
  await box.fill('where is the offsite?');
  await box.press('Enter');
  // Continuing thread 2: another thread's answer (asked from Home) does not land here.
  await page.evaluate(() => window.__mockEmit('chat://progress', [9, 'Elsewhere']));
  await page.evaluate(() => window.__mockEmit('chat://progress', [2, 'At the lake']));
  await expect(page.locator('#sheet [data-piece="chat-turn"]').last()).toContainText('where is the offsite?');
  await expect(page.locator('#sheet [data-piece="chat-turn"] .answer').last()).toHaveText('At the lake');
});

// AC-17, R-6: opened by the shortcut, the box takes the cursor once Rust sends the sheet again
// with the `ask` label (never when the cursor was refused);
// AC-9, R-23: a dictation while it has the cursor lands in the box, and its progress shows there.
test('sheet-ask-shortcut-and-dictation', async ({ page }) => {
  await page.addInitScript((fixtures) => { window.__mockOverrides = fixtures; }, sheetFixtures());
  await open(page, 'pill.html', { width: 420, height: 520 });
  // Rust opens the sheet plainly, then sends it again with `ask` once the box has the cursor.
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'sheet', label: '', hide_after_ms: null, retry: false }));
  const box = askBox(page);
  await expect(page.locator('#sheet [role="tab"]').first()).toBeVisible();
  await expect(box).not.toBeFocused();
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'sheet', label: 'ask', hide_after_ms: null, retry: false }));
  await expect(box).toBeFocused();
  expect(await invokes(page, 'sheet_open')).toHaveLength(1);
  // Rust already took the cursor for the shortcut: the page does not ask again.
  expect(await invokes(page, 'sheet_ask_focus')).toHaveLength(0);
  await page.evaluate(() => window.__mockEmit('ask-status', 'Listening…'));
  await expect(box).toHaveAttribute('placeholder', 'Listening…');
  await page.evaluate(() => window.__mockEmit('ask-text', 'when is the dentist?'));
  await page.evaluate(() => window.__mockEmit('ask-status', ''));
  await expect(box).toHaveValue('when is the dentist?');
  await expect(box).toHaveAttribute('placeholder', 'Ask a question, or “Hyper, …” for a command');
  // With words in the box, the status shows in the field after them (D-17, 3A) and goes when
  // the dictation ends; the note line stays away.
  await page.evaluate(() => window.__mockEmit('ask-status', 'Writing…'));
  await expect(page.locator('#sheet .field .status')).toHaveText('Writing…');
  await expect(page.locator('#sheet footer')).toHaveClass(/quiet/);
  await page.evaluate(() => window.__mockEmit('ask-text', 'tomorrow'));
  await page.evaluate(() => window.__mockEmit('ask-status', ''));
  await expect(page.locator('#sheet .field .status')).toHaveText('');
  await expect(box).toHaveValue('when is the dentist? tomorrow');
});

// R-16, R-23 (the owner's "Only once it works", 5 December 2026; D-17, 3A): the box's microphone,
// a 16 pt glyph in a 20 pt button inside the field, in the secondary label colour. A click puts
// the cursor in the box and starts the box's dictation (Rust takes the cursor); it turns the
// recording colour while it listens; a second click ends it, the box keeping the cursor; the
// words land in the box and are sent only on Enter. Esc cancels the box's dictation and lets go.
test('sheet-ask-microphone', async ({ page }) => {
  await openSheet(page, undefined, {}, () => {
    let running = false;
    window.__mockOverrides.sheet_ask = () => ({ kind: 'thread', thread: 2 });
    window.__mockOverrides.sheet_ask_dictate = ({ cancel }) => {
      if (cancel) { running = false; return false; }
      running = !running;
      return running;
    };
  });
  const sheet = page.locator('#sheet');
  const box = askBox(page);
  const mic = sheet.locator('.field button.mic');
  const tokenIn = (name) => sheet.evaluate((el, n) => {
    const probe = document.createElement('i');
    probe.style.color = `var(${n})`;
    el.append(probe);
    const value = getComputedStyle(probe).color;
    probe.remove();
    return value;
  }, name);
  const colour = () => mic.evaluate((el) => getComputedStyle(el).color);
  // Its size and look, at rest.
  await expect(mic).toHaveCount(1);
  await expect(mic).toHaveAttribute('aria-label', 'Dictate');
  await expect(mic).toHaveAttribute('aria-pressed', 'false');
  const micBox = await mic.boundingBox();
  expect([micBox.width, micBox.height]).toEqual([20, 20]);
  const glyph = await mic.locator('svg').boundingBox();
  expect([glyph.width, glyph.height]).toEqual([16, 16]);
  expect(await colour()).toBe(await tokenIn('--color-label-secondary'));
  // Inside the field, after the box.
  const fieldBox = await sheet.locator('.field').boundingBox();
  expect(micBox.y).toBeGreaterThanOrEqual(fieldBox.y);
  expect(micBox.y + micBox.height).toBeLessThanOrEqual(fieldBox.y + fieldBox.height);
  expect(micBox.x).toBeGreaterThan((await box.boundingBox()).x);
  // Its hover and pressed fills stay inside the field's rounded edge (style coordinator,
  // 5 December 2026): 4 pt in from the right, top and bottom, with its own small radius.
  expect(fieldBox.x + fieldBox.width - (micBox.x + micBox.width)).toBeGreaterThanOrEqual(4);
  expect(micBox.y - fieldBox.y).toBeGreaterThanOrEqual(4);
  expect(fieldBox.y + fieldBox.height - (micBox.y + micBox.height)).toBeGreaterThanOrEqual(4);
  expect(await mic.evaluate((el) => getComputedStyle(el).borderTopRightRadius)).toBe('5px');
  await expect(box).not.toBeFocused();
  // A click starts the box's dictation; Rust takes the cursor, the box gets it.
  await mic.click();
  expect(await invokes(page, 'sheet_ask_dictate')).toEqual([{ cancel: false }]);
  await expect(box).toBeFocused();
  expect(await invokes(page, 'sheet_ask_focus')).toHaveLength(0);
  // Listening: the recording colour.
  await page.evaluate(() => window.__mockEmit('ask-phase', 'listening'));
  await page.evaluate(() => window.__mockEmit('ask-status', 'Listening…'));
  await expect(mic).toHaveAttribute('aria-pressed', 'true');
  await expect(mic).toHaveAttribute('aria-label', 'Dictate');
  await expect.poll(colour).toBe(await tokenIn('--color-recording'));
  await expect(box).toHaveAttribute('placeholder', 'Listening…');
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot('sheet-ask-microphone.png');
  // A second click ends it; the box keeps the cursor (no release).
  await mic.click();
  expect(await invokes(page, 'sheet_ask_dictate')).toEqual([{ cancel: false }, { cancel: false }]);
  await expect(box).toBeFocused();
  expect(await invokes(page, 'sheet_ask_release')).toHaveLength(0);
  await page.evaluate(() => window.__mockEmit('ask-phase', 'writing'));
  await page.evaluate(() => window.__mockEmit('ask-status', 'Writing…'));
  await expect(mic).toHaveAttribute('aria-pressed', 'false');
  await expect.poll(colour).toBe(await tokenIn('--color-label-secondary'));
  // The words land in the box and wait for Enter.
  await page.evaluate(() => window.__mockEmit('ask-text', 'when is the dentist?'));
  await page.evaluate(() => window.__mockEmit('ask-status', ''));
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  await expect(box).toHaveValue('when is the dentist?');
  expect(await invokes(page, 'sheet_ask')).toHaveLength(0);
  await box.press('Enter');
  expect(await invokes(page, 'sheet_ask')).toEqual([{ thread: null, text: 'when is the dentist?' }]);
  // Esc while it listens cancels the box's dictation and gives the keyboard back.
  await mic.click();
  await page.evaluate(() => window.__mockEmit('ask-phase', 'listening'));
  await box.press('Escape');
  expect((await invokes(page, 'sheet_ask_dictate')).at(-1)).toEqual({ cancel: true });
  await expect(box).not.toBeFocused();
  await expect.poll(() => invokes(page, 'sheet_ask_release')).toEqual([{ escape: true }]);
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  // Not in the Tab order: Tab would take the cursor out of the box.
  await expect(mic).toHaveAttribute('tabindex', '-1');
  // A fast double click is one click while the first is on its way.
  await page.evaluate(() => {
    window.__mockOverrides.sheet_ask_dictate = () => new Promise((done) => { window.__micDone = done; });
  });
  const before = (await invokes(page, 'sheet_ask_dictate')).length;
  await mic.click();
  await mic.click();
  expect((await invokes(page, 'sheet_ask_dictate')).length).toBe(before + 1);
  await page.evaluate(() => window.__micDone(true));
  await expect(box).toBeFocused();
  // A dictation held with the key while the box had the cursor: the microphone shows it and a
  // click ends it (Rust sends the key-up and the stop), with no error and the cursor kept.
  await page.evaluate(() => { window.__mockOverrides.sheet_ask_dictate = () => false; });
  await page.evaluate(() => window.__mockEmit('ask-phase', 'listening'));
  await expect(mic).toHaveAttribute('aria-pressed', 'true');
  await mic.click();
  await expect(sheet.locator('footer .note')).toHaveText('');
  await expect(box).toBeFocused();
  // A refused start says why; the box keeps the cursor it had, and the page tells Rust nothing.
  await page.evaluate(() => {
    window.__mockOverrides.sheet_ask_dictate = () => { throw new Error('Hyper is still busy with a dictation'); };
  });
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  const released = (await invokes(page, 'sheet_ask_release')).length;
  await mic.click();
  await expect(sheet.locator('footer .note')).toContainText('Hyper is still busy');
  await expect(box).toBeFocused();
  expect(await invokes(page, 'sheet_ask_release')).toHaveLength(released);
  expect(await layoutProblems(page)).toEqual([]);
});

// R-16, R-23 (owner, 5 December 2026, picked "Stop, words in box"): Enter while the box's
// dictation listens ends it, as a second click on the microphone would, and sends nothing, not
// even words already in the box. While its words are being written ("Writing…") Enter waits.
// Once they land, Enter sends the box as usual. A dictation held with the key into the box
// ends the same way; Esc while it listens cancels it with nothing inserted.
test('sheet-ask-microphone-enter', async ({ page }) => {
  await openSheet(page, undefined, {}, () => {
    let running = false;
    window.__mockOverrides.sheet_ask = () => ({ kind: 'thread', thread: 2 });
    window.__mockOverrides.sheet_ask_dictate = ({ cancel }) => {
      if (cancel) { running = false; return false; }
      running = !running;
      return running;
    };
  });
  const sheet = page.locator('#sheet');
  const box = askBox(page);
  const mic = sheet.locator('.field button.mic');
  await box.click();
  await box.fill('call the');
  await mic.click();
  expect(await invokes(page, 'sheet_ask_dictate')).toEqual([{ cancel: false }]);
  await expect(box).toBeFocused();
  // Started, but Rust's first phase has not come yet: Enter sends nothing and stops nothing.
  await box.press('Enter');
  expect(await invokes(page, 'sheet_ask')).toHaveLength(0);
  expect(await invokes(page, 'sheet_ask_dictate')).toHaveLength(1);
  await expect(box).toHaveValue('call the');
  await page.evaluate(() => window.__mockEmit('ask-phase', 'listening'));
  await page.evaluate(() => window.__mockEmit('ask-status', 'Listening…'));
  await expect(mic).toHaveAttribute('aria-pressed', 'true');
  // Enter stops listening, as the second click would; the old words stay and nothing is sent.
  await box.press('Enter');
  await expect.poll(() => invokes(page, 'sheet_ask_dictate')).toEqual([{ cancel: false }, { cancel: false }]);
  expect(await invokes(page, 'sheet_ask')).toHaveLength(0);
  await expect(box).toBeFocused();
  await expect(box).toHaveValue('call the');
  // Enter while the words are being written neither sends a partial box nor stops anything.
  // The guard is the phase Rust sends, not the box's line: no "Writing…" text is sent here.
  await page.evaluate(() => window.__mockEmit('ask-phase', 'writing'));
  await expect(mic).toHaveAttribute('aria-pressed', 'false');
  await box.press('Enter');
  expect(await invokes(page, 'sheet_ask')).toHaveLength(0);
  expect(await invokes(page, 'sheet_ask_dictate')).toHaveLength(2);
  // Nor does a "Writing…" line by itself hold Enter back once the phase is idle (below).
  await page.evaluate(() => window.__mockEmit('ask-status', 'Writing…'));
  // The words land and the phase goes idle; a second Enter sends the box, the line still saying
  // "Writing…".
  await page.evaluate(() => window.__mockEmit('ask-text', 'bank'));
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  await expect(box).toHaveValue('call the bank');
  await box.press('Enter');
  await page.evaluate(() => window.__mockEmit('ask-status', ''));
  expect(await invokes(page, 'sheet_ask')).toEqual([{ thread: null, text: 'call the bank' }]);
  // A dictation held with the key while the box has the cursor: Enter ends it the same way.
  await page.evaluate(() => { window.__mockOverrides.sheet_ask_dictate = () => false; });
  await box.fill('more');
  await page.evaluate(() => window.__mockEmit('ask-phase', 'listening'));
  await box.press('Enter');
  await expect.poll(async () => (await invokes(page, 'sheet_ask_dictate')).at(-1)).toEqual({ cancel: false });
  expect(await invokes(page, 'sheet_ask')).toHaveLength(1);
  // Esc while it listens cancels it: nothing lands, nothing is sent.
  const dictated = (await invokes(page, 'sheet_ask_dictate')).length;
  await box.press('Escape');
  expect((await invokes(page, 'sheet_ask_dictate')).slice(dictated)).toEqual([{ cancel: true }]);
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  await page.evaluate(() => window.__mockEmit('ask-status', ''));
  await expect(box).toHaveValue('more');
  expect(await invokes(page, 'sheet_ask')).toHaveLength(1);
  // A "Hyper, …" question or command spoken into the box is still working (review of PR 551):
  // Enter waits rather than sending the old draft beside it.
  await page.evaluate(() => window.__mockEmit('ask-phase', 'working'));
  await box.press('Enter');
  expect(await invokes(page, 'sheet_ask')).toHaveLength(1);
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  // A held Enter's repeats do nothing: the press that stopped listening never sends the words
  // once they land (review of PR 551).
  const repeat = () => box.evaluate((el) => el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', repeat: true, bubbles: true, cancelable: true })));
  await page.evaluate(() => window.__mockEmit('ask-phase', 'listening'));
  const before = (await invokes(page, 'sheet_ask_dictate')).length;
  await repeat();
  expect(await invokes(page, 'sheet_ask_dictate')).toHaveLength(before);
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  await repeat();
  expect(await invokes(page, 'sheet_ask')).toHaveLength(1);
});

// R-23 (owner, 5 December 2026, "Stop, words in box"): with the box let go while its dictation
// listens, the sheet's Enter ends it too, instead of acting on the selected row.
test('sheet-enter-stops-the-microphone', async ({ page }) => {
  await openSheet(page, undefined, {}, () => {
    window.__mockOverrides.sheet_ask_dictate = () => false;
  });
  // A row is selected, so without the dictation Enter would mark it done.
  await sheetKey(page, 'down');
  await expect(page.locator('#sheet .content .sel')).toHaveCount(1);
  await page.evaluate(() => window.__mockEmit('ask-phase', 'listening'));
  await sheetKey(page, 'enter');
  await expect.poll(() => invokes(page, 'sheet_ask_dictate')).toEqual([{ cancel: false }]);
  expect(await invokes(page, 'tasks_act')).toHaveLength(0);
  // While its words are written, or a question spoken into it works, neither ↵ nor ⌘↵ acts on
  // the selected row (review of PR 551).
  for (const phase of ['writing', 'working']) {
    await page.evaluate((p) => window.__mockEmit('ask-phase', p), phase);
    await sheetKey(page, 'enter');
  }
  expect(await invokes(page, 'tasks_act')).toHaveLength(0);
  expect(await invokes(page, 'sheet_ask_dictate')).toHaveLength(1);
  // ⌘↵ on Dictations pastes the selected one again, except while the box's dictation runs.
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  await sheetKey(page, 'tab-4');
  await sheetKey(page, 'down');
  await page.evaluate(() => window.__mockEmit('ask-phase', 'listening'));
  await sheetKey(page, 'cmd-enter');
  await page.evaluate(() => window.__mockEmit('ask-phase', 'writing'));
  await sheetKey(page, 'cmd-enter');
  expect(await invokes(page, 'home_paste')).toHaveLength(0);
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  await sheetKey(page, 'cmd-enter');
  await expect.poll(() => invokes(page, 'home_paste')).toHaveLength(1);
});

// Review of PR 551: a started dictation waits for Rust's first phase, but a second click while
// it waits still reaches Rust (the click is no longer on its way), so it can be stopped; a fast
// double click while the first is on its way is still one click.
test('sheet-microphone-click-waits-only-for-its-own-call', async ({ page }) => {
  await openSheet(page, undefined, {}, () => {
    window.__mockOverrides.sheet_ask_dictate = () => true;
  });
  const box = askBox(page);
  const mic = page.locator('#sheet .field button.mic');
  await mic.click();
  await expect(box).toBeFocused();
  await mic.click();
  await expect.poll(() => invokes(page, 'sheet_ask_dictate')).toHaveLength(2);
  // Enter still waits for the phase.
  await box.fill('old');
  await box.press('Enter');
  expect(await invokes(page, 'sheet_ask')).toHaveLength(0);
});

// R-25 (review of the microphone): Esc from the sheet's keys while the box's dictation listens
// (the box let go meanwhile) cancels it before the sheet closes, rather than the close ending
// it with its words kept on the clipboard.
// The close waits for the cancel, so the engine gets Esc before the close's key-up (review).
test('sheet-esc-cancels-the-microphone', async ({ page }) => {
  await openSheet(page, undefined, {}, () => {
    window.__mockOverrides.sheet_ask_dictate = () => new Promise((done) => { window.__cancelDone = done; });
  });
  await page.evaluate(() => window.__mockEmit('ask-phase', 'listening'));
  await sheetKey(page, 'escape');
  await expect.poll(() => invokes(page, 'sheet_ask_dictate')).toEqual([{ cancel: true }]);
  expect(await invokes(page, 'sheet_close')).toHaveLength(0);
  await page.evaluate(() => window.__cancelDone(false));
  await expect.poll(() => invokes(page, 'sheet_close')).toHaveLength(1);
});

// D-17 (the owner's picks of 5 December 2026, 1A, 3A and 4A): the line above the ask box shows
// only when it has something, and the 28 pt field sits right under the rows otherwise; when it
// shows, the rows' area shrinks by 24 pt (28 for a two-line error); an error is in the red text token on
// up to two lines; "Click to choose" and the placeholder in the secondary label colour; the
// microphone in the field; the selected segment and its count in Home's segmented colours. The note and the
// field's status stay in the page, empty, so VoiceOver announces what they come to say (review of
// PR 529).
test('sheet-note-line', async ({ page }) => {
  await openSheet(page, undefined, {}, () => {
    window.__mockOverrides.sheet_ask = () => {
      throw new Error('Commands need the speech and cleanup keys; add them in Settings, then try again from the box or say it after the name');
    };
  });
  const sheet = page.locator('#sheet');
  const line = sheet.locator('footer');
  const field = sheet.locator('.field');
  const note = line.locator('.note[aria-live="polite"]');
  const status = field.locator('.status[aria-live="polite"]');
  // The sheet's own (dark) value of a token.
  const tokenIn = (name) => sheet.evaluate((el, n) => {
    const probe = document.createElement('i');
    probe.style.color = `var(${n})`;
    el.append(probe);
    const value = getComputedStyle(probe).color;
    probe.remove();
    return value;
  }, name);
  const tokenBg = (name) => sheet.evaluate((el, n) => {
    const probe = document.createElement('i');
    probe.style.backgroundColor = `var(${n})`;
    el.append(probe);
    const value = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return value;
  }, name);
  const colour = (l) => l.evaluate((el) => getComputedStyle(el).color);
  // 1A: the selected segment on the control's own fill, its label and count in the label colour;
  // the others and their counts in the secondary label colour.
  const selected = sheet.locator('[role="tab"][aria-selected="true"]');
  expect(await selected.evaluate((el) => getComputedStyle(el).backgroundColor)).toBe(await tokenBg('--color-control-bg'));
  expect(await colour(selected)).toBe(await tokenIn('--color-label'));
  expect(await colour(selected.locator('.count'))).toBe(await tokenIn('--color-label'));
  expect(await colour(sheet.locator('[role="tab"]', { hasText: 'Waiting' }).locator('.count'))).toBe(await tokenIn('--color-label-secondary'));
  // 3A: the microphone, once it works (sheet-ask-microphone); the placeholder readable.
  await expect(field.locator('button')).toHaveCount(1);
  expect(await askBox(page).evaluate((el) => getComputedStyle(el, '::placeholder').color)).toBe(await tokenIn('--color-label-secondary'));
  // Nothing to say: the line takes no room, but its live note is there, empty.
  await expect(note).toHaveText('');
  await expect(status).toHaveText('');
  expect((await line.boundingBox())?.height ?? 0).toBe(0);
  expect((await field.boundingBox()).height).toBe(28);
  // The top of the bottom block, where the rows' area ends.
  const rowsEnd = async () => (await sheet.locator('.bottom').boundingBox()).y;
  const rest = await rowsEnd();
  // Keys not held: the line shows the hint alone, readable, and the rows' area shrinks 24 pt.
  await page.evaluate(() => window.__mockEmit('card-keys', 'click'));
  await expect(line.locator('.hint')).toHaveText('Click to choose');
  expect(await colour(line.locator('.hint'))).toBe(await tokenIn('--color-label-secondary'));
  expect(rest - (await rowsEnd())).toBe(24);
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(line.locator('.hint')).toHaveCount(0);
  expect(await rowsEnd()).toBe(rest);
  // A failed ask: the error in the live note above the field, red, two lines at most.
  await askBox(page).click();
  await askBox(page).fill('fail');
  await askBox(page).press('Enter');
  const error = line.locator('.note.error');
  await expect(note).toContainText('Commands need the speech');
  await expect(error).toHaveCount(1);
  expect(await colour(error)).toBe(await tokenIn('--color-red-text'));
  const [lineBox, fieldBox, errorBox] = [await line.boundingBox(), await field.boundingBox(), await error.boundingBox()];
  expect(lineBox.y + lineBox.height).toBeLessThanOrEqual(fieldBox.y);
  expect(errorBox.height).toBe(28);
  expect(rest - (await rowsEnd())).toBe(28);
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot('sheet-ask-error.png');
  expect(await layoutProblems(page)).toEqual([]);
  // A dictation's status lands in the field's live region, after the words.
  await page.evaluate(() => window.__mockEmit('ask-status', 'Writing…'));
  await expect(status).toHaveText('Writing…');
});

// A sheet that cannot open (Rust refuses its read) draws nothing.
test('sheet-open-fails', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = { sheet_open: () => { throw new Error('The quick sheet could not be read'); } };
  });
  await open(page, 'pill.html', { width: 420, height: 520 });
  await page.evaluate(() => window.__mockEmit('pill', { kind: 'sheet', label: '', hide_after_ms: null, retry: false }));
  await expect.poll(() => page.evaluate(() => window.__mockCalls)).toContain('sheet_open');
  await expect(page.locator('#sheet [role="tab"]')).toHaveCount(0);
  await expect(page.locator('#sheet')).toHaveCount(0);
});

// #1029 (owner on #1048): the quick panel's mail row offers Reply and Draft as Home's does; each
// sends the task's id and closes the sheet (Draft's card shows on the pill).
test('sheet-mail-reply', async ({ page }) => {
  for (const [word, cmd] of [['Reply', 'tasks_reply'], ['Draft', 'tasks_draft']]) {
    await openSheet(page);
    const mail = page.locator('#sheet [data-piece="task-row"][data-source="mail"]');
    await mail.hover();
    await mail.getByRole('button', { name: word, exact: true }).click();
    await expect.poll(async () => (await invokes(page, cmd)).at(-1)).toEqual({ id: 4 });
    await expect.poll(() => page.evaluate(() => window.__mockCalls)).toContain('sheet_close');
  }
});

// AC-19 (R-44): the sheet draws Home's own pieces, never a copy. The sheet's source imports each
// piece from lib/pieces and no other file draws one; at Home's width each piece in the sheet
// matches its picture in Home (dark, as the sheet always is).
test('sheet-pieces-are-home-pieces', async ({ page }) => {
  const fs = await import('node:fs');
  const path = await import('node:path');
  const web = path.resolve(import.meta.dirname, '../web/src');
  const sheetSrc = fs.readdirSync(path.join(web, 'pill/sheet')).map((f) => fs.readFileSync(path.join(web, 'pill/sheet', f), 'utf8')).join('\n');
  for (const piece of ['TaskRow', 'MeetingLine', 'ChatTurn', 'DictationText', 'WaitingRow']) {
    expect(sheetSrc).toContain(`lib/pieces/${piece}.svelte`);
  }
  const walk = (dir) => fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => e.isDirectory() ? walk(path.join(dir, e.name)) : [path.join(dir, e.name)]);
  const drawers = walk(web).filter((f) => f.endsWith('.svelte') && fs.readFileSync(f, 'utf8').includes('data-piece='));
  expect(drawers.map((f) => path.relative(web, f)).sort()).toEqual([
    'lib/pieces/ChatTurn.svelte', 'lib/pieces/DictationText.svelte', 'lib/pieces/MeetingLine.svelte',
    'lib/pieces/TaskRow.svelte', 'lib/pieces/WaitingRow.svelte',
  ]);

  await page.emulateMedia({ colorScheme: 'dark' });
  await page.addInitScript((fixtures) => {
    window.__mockOverrides = {
      ...fixtures,
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
        { id: 'history', title: 'History', page: 'home.html', shortcut: '⌘3' },
      ],
    };
  }, sheetFixtures());
  // Home: one picture of each piece, and its width.
  await open(page, 'home.html#home', { width: 1000, height: 700 });
  const homeRow = page.locator('#today-root [data-piece="task-row"]').nth(2);
  const homeMeet = page.locator('#today-root [data-piece="meeting-line"]').nth(1);
  const width = async (l) => (await l.boundingBox()).width;
  const rowW = await width(homeRow);
  const meetW = await width(homeMeet);
  const homeRowShot = await homeRow.screenshot();
  const homeMeetShot = await homeMeet.screenshot();
  await page.goto('home.html#chat');
  await page.waitForLoadState('networkidle');
  const homeQuestion = await page.locator('#page-chat [data-piece="chat-turn"] .question').first().screenshot();
  const homeAnswer = await page.locator('#page-chat [data-piece="chat-turn"] .answer').nth(1).screenshot();
  const answerW = await width(page.locator('#page-chat [data-piece="chat-turn"]').nth(1));
  // A History row's text and app (review of PR 425), on a plain background: History's rows are
  // cards and the sheet's are not, so only the piece's own drawing is compared.
  const plain = '.row, .dictation { background: transparent !important; }';
  await page.goto('home.html#history');
  await page.waitForLoadState('networkidle');
  await page.addStyleTag({ content: plain });
  await page.mouse.move(0, 0);
  const homeBody = page.locator('#page-history .row[data-id="14"] .body');
  const bodyW = await width(homeBody);
  const homeBodyShot = await homeBody.screenshot();

  // The sheet, sized so each piece is as wide as in Home.
  const sheetAt = async (pieceWidth, locate) => {
    await page.goto('pill.html');
    await page.waitForLoadState('networkidle');
    await page.evaluate(() => window.__mockEmit('pill', { kind: 'sheet', label: '', hide_after_ms: null, retry: false }));
    await expect(page.locator('#sheet [role="tab"]').first()).toBeVisible();
    await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished)));
    const piece = await locate();
    const extra = (await page.viewportSize()).width - (await width(piece));
    await page.setViewportSize({ width: Math.round(pieceWidth + extra), height: 700 });
    expect(await width(piece)).toBeCloseTo(pieceWidth, 0);
    return piece;
  };
  const row = await sheetAt(rowW, async () => page.locator('#sheet [data-piece="task-row"]').nth(2));
  expect(Buffer.compare(await row.screenshot(), homeRowShot)).toBe(0);
  const meet = await sheetAt(meetW, async () => page.locator('#sheet [data-piece="meeting-line"]'));
  expect(Buffer.compare(await meet.screenshot(), homeMeetShot)).toBe(0);
  const turn = await sheetAt(answerW, async () => {
    await sheetKey(page, 'tab-3');
    await expect(page.locator('#sheet [data-piece="chat-turn"]')).toHaveCount(2);
    return page.locator('#sheet [data-piece="chat-turn"]').nth(1);
  });
  expect(Buffer.compare(await page.locator('#sheet [data-piece="chat-turn"] .question').first().screenshot(), homeQuestion)).toBe(0);
  expect(Buffer.compare(await turn.locator('.answer').screenshot(), homeAnswer)).toBe(0);
  const body = await sheetAt(bodyW, async () => {
    await sheetKey(page, 'tab-4');
    await expect(page.locator('#sheet .dictation')).toHaveCount(3);
    await page.addStyleTag({ content: plain });
    await page.mouse.move(0, 0);
    return page.locator('#sheet .dictation').first().locator('.body');
  });
  expect(Buffer.compare(await body.screenshot(), homeBodyShot)).toBe(0);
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

// Issue 692: Setup check tells what the card tells. A missing Input Monitoring is "Not allowed",
// a blocked microphone says so, and the walkthrough's hint with Reopen HyperMe shows; with every
// permission granted neither shows.
for (const [name, setup] of [
  ['input-monitoring', { accessibility: true, input_monitoring: false, microphone_blocked: false, host_app: null }],
  ['microphone', { accessibility: true, input_monitoring: true, microphone_blocked: true, host_app: null }],
  ['several', { accessibility: false, input_monitoring: false, microphone_blocked: true, host_app: null }],
]) {
  test(`setup-permission-missing-${name}`, async ({ page }) => {
    await page.addInitScript((setup) => { window.__mockSettingsPatch = { setup }; }, setup);
    await open(page, 'home.html#home');
    await page.evaluate(() => window.openSettings('setup'));
    const im = page.locator('#setup .row[data-words^="input monitoring"]');
    const ax = page.locator('#setup .row[data-words^="accessibility"]');
    const mic = page.locator('#setup .row[data-words^="microphone"]');
    await expect(im).toContainText(setup.input_monitoring ? 'Allowed' : 'Not allowed');
    await expect(ax).toContainText(setup.accessibility ? 'Allowed' : 'Not allowed');
    if (setup.microphone_blocked) await expect(mic).toContainText('Not allowed');
    const hint = page.locator('#setup #reopen-row');
    await expect(hint).toContainText('remove it with −');
    expect(await layoutProblems(page, '.settings')).toEqual([]);
    await expect(page).toHaveScreenshot(`setup-permission-missing-${name}.png`);
    await hint.getByRole('button', { name: 'Reopen HyperMe', exact: true }).click();
    expect(await page.evaluate(() => window.__mockCalls)).toContain('app_restart');
  });
}

// #1550: on macOS 27.3 the permission to paste has another name and its own steps,
// in Setup check and in the walkthrough.
test('permission-to-paste-on-macos-27-3', async ({ page }) => {
  const steps = 'Open System & App Protection Override, click + and add HyperMe. Choose “Bypass System Protections”, not “Choose Apps”, then “Allow System & App Protection Override”.';
  await page.addInitScript((steps) => {
    window.__mockOverrides = { this_copy: { name: 'HyperMe', listens_to_keys: true, writing: { name: 'System & App Protection Override', steps } }, onboarding_checks: { accessibility: false, input_monitoring: true, host_app: null, bundled: true, speech_provider: 'groq', cleanup_provider: 'groq' } };
    window.__mockSettingsPatch = { setup: { accessibility: false, input_monitoring: true, microphone_blocked: false, host_app: null } };
  }, steps);
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('setup'));
  const row = page.locator('#setup .row[data-words^="accessibility"]');
  await expect(row).toContainText('System & App Protection Override');
  await expect(row).toContainText(steps);
  await expect(page.locator('#setup')).not.toContainText('Accessibility');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  await expect(page).toHaveScreenshot('setup-permission-missing-macos-27-3.png');
  await open(page, 'onboarding.html#permissions', { width: 640, height: 620 });
  await expect(page.locator('.perm').first()).toContainText(steps);
  await expect(page.locator('main, body').first()).not.toContainText('Accessibility');
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('onboarding-permissions-macos-27-3.png');
});

test('setup-permissions-all-granted', async ({ page }) => {
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('setup'));
  await expect(page.locator('#setup .row[data-words^="input monitoring"]')).toContainText('Allowed');
  await expect(page.locator('#setup .row[data-words^="microphone"]')).not.toContainText('Not allowed');
  await expect(page.locator('#setup #reopen-row')).toHaveCount(0);
});

// A run from a terminal has its own note about the terminal; the hint for HyperMe.app stays away.
test('setup-permission-missing-from-a-terminal', async ({ page }) => {
  await page.addInitScript(() => { window.__mockSettingsPatch = { setup: { accessibility: false, input_monitoring: false, microphone_blocked: false, host_app: 'Terminal' } }; });
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('setup'));
  await expect(page.locator('#setup #host-note')).toContainText('Terminal');
  await expect(page.locator('#setup #reopen-row')).toHaveCount(0);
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

// #369: the Dictionary page shows one row per word, its misspellings beside it. Saves echo what
// the page sends, so each check reads the entries `dictionary_save` got. `window.__dictStore`
// changes the stored list behind the page's back (a word learned, or fixed from History),
// `slowSave` makes each save take a while, to race two changes, and `learnAfterRead` stores a list
// just after the page's next read, before its save (#373). A save whose base is no longer the
// stored list is refused, as the store does; `refuseSaves` refuses every save.
async function openDictionary(page, view = {}, overrides = {}, size = undefined) {
  await page.addInitScript(({ view, overrides }) => {
    const base = {
      entries: [
        { written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix'] },
        { written: 'Quorbit', heard: ['corbit'] },
        { written: 'Ruiz', heard: [] },
      ],
      suggestions: [], learned: [], learning: true, error: null, path: '~/dictionary.toml',
    };
    let current = { ...base, ...view };
    window.__dictStore = (entries) => (current = { ...current, entries });
    const wait = (ms) => new Promise((done) => setTimeout(done, ms));
    // The order saves and the other dictionary commands finish in.
    window.__dictLog = [];
    let failures = overrides.failSaves ?? 0;
    window.__learnAfterRead = (entries) => (learnAfterRead = entries);
    let learnAfterRead = null;
    window.__mockOverrides = {
      dictionary_view: () => {
        const read = current;
        if (learnAfterRead) [current, learnAfterRead] = [{ ...current, entries: learnAfterRead }, null];
        return read;
      },
      dictionary_save: async ({ base, entries }) => {
        if (overrides.slowSave) await wait(300);
        if (overrides.refuseSaves || JSON.stringify(base) !== JSON.stringify(current.entries)) return null;
        if (failures > 0) {
          failures--;
          throw 'The dictionary could not be saved.';
        }
        window.__dictLog.push('save');
        return (current = { ...current, entries });
      },
      dictionary_suggestion: () => {
        window.__dictLog.push('suggestion');
        return current;
      },
      dictionary_import: () => {
        window.__dictLog.push('import');
        return current;
      },
      dictionary_is_common: ({ word }) => (overrides.common ?? []).includes(word),
      dictionary_export: '',
    };
  }, { view, overrides });
  await open(page, 'home.html#dictionary', size);
}
const saved = (page) =>
  page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'dictionary_save').map((c) => c.args.entries).at(-1));
const dictRow = (page, word) => page.locator('.dict-rows > .dict-row').filter({ has: page.locator('.dict-word', { hasText: new RegExp(`^${word}$`) }) });
const misspelling = (page, word, heard) => dictRow(page, word).getByRole('button', { name: heard, exact: true });
async function pick(page, word, heard, action) {
  await misspelling(page, word, heard).click();
  await page.getByRole('menuitem', { name: action }).click();
}

// AC-1: one row per word in the stored order, each misspelling an item of its own, — for none.
test('dictionary-one-row-per-word', async ({ page }) => {
  await openDictionary(page);
  await expect(page.locator('.dict-rows .dict-word')).toHaveText(['Zentrix', 'Quorbit', 'Ruiz']);
  for (const h of ['zen trix', 'sun trix', 'sentrix']) await expect(misspelling(page, 'Zentrix', h)).toBeVisible();
  await expect(misspelling(page, 'Quorbit', 'corbit')).toBeVisible();
  await expect(dictRow(page, 'Ruiz').locator('.dict-heard')).toHaveText('—');
});

// AC-1: entries whose words differ only in case or accents are one row, as the matcher sees them.
test('dictionary-groups-by-key', async ({ page }) => {
  await openDictionary(page, { entries: [{ written: 'Zentrix', heard: ['zen trix'] }, { written: 'Ruiz', heard: [] }, { written: 'zéntrix', heard: ['sun trix'] }] });
  await expect(page.locator('.dict-rows .dict-word')).toHaveText(['Zentrix', 'Ruiz']);
  await expect(misspelling(page, 'Zentrix', 'sun trix')).toBeVisible();
});

// AC-2: what fits on one line, then +N; +N shows the rest, and every misspelling is reachable by
// keyboard. The default fixture's Zentrix has ten.
test('dictionary-more', async ({ page }) => {
  await open(page, 'home.html#dictionary');
  const row = dictRow(page, 'Zentrix');
  const more = row.getByRole('button', { name: /^\+\d+ more misspellings of Zentrix$/ });
  await expect(more).toBeVisible();
  const n = Number((await more.textContent()).trim().slice(1));
  expect(n).toBeGreaterThan(0);
  await expect(row.locator('.dict-item:visible')).toHaveCount(10 - n);
  expect(await layoutProblems(page)).toEqual([]);
  await more.focus();
  await page.keyboard.press('Enter');
  await expect(row.getByRole('button', { name: 'centrix', exact: true })).toBeVisible();
  await expect(row.locator('.dict-item:visible')).toHaveCount(10);
  // The whole page with every misspelling showing, before a menu opens over them.
  expect(await layoutProblems(page)).toEqual([]);
  // Tab walks every misspelling, then Less (Option-Tab: WebKit on a Mac tabs to buttons with
  // it, or with Tab once Full Keyboard Access is on).
  await row.getByRole('button', { name: 'zen trix', exact: true }).focus();
  for (let i = 1; i < 10; i++) await page.keyboard.press('Alt+Tab');
  await expect(row.getByRole('button', { name: 'centrix', exact: true })).toBeFocused();
  await page.keyboard.press('Alt+Tab');
  await expect(row.getByRole('button', { name: 'Less for Zentrix' })).toBeFocused();
  // A misspelling's actions open from the keyboard too.
  await row.getByRole('button', { name: 'centrix', exact: true }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menuitem', { name: 'Edit' })).toBeVisible();
  await expect(row.getByRole('button', { name: 'centrix', exact: true })).toHaveAttribute('aria-expanded', 'true');
  // WCAG 2.5.3: the names hold the visible text.
  await expect(row.getByRole('button', { name: 'Less for Zentrix' })).toHaveText('Less');
  // The open menu lies over the misspellings below it, so only its own text is checked here;
  // the page's was checked above, before it opened.
  expect(await layoutProblems(page, '[role="menu"]')).toEqual([]);
});

// AC-3: edit one misspelling; it keeps its place and the others stay.
test('dictionary-edit-misspelling', async ({ page }) => {
  await openDictionary(page);
  await pick(page, 'Zentrix', 'sun trix', 'Edit');
  await expect(page.getByLabel('Misspelling', { exact: true })).toHaveValue('sun trix');
  await expect(page.getByLabel('Correct spelling', { exact: true })).toHaveValue('Zentrix');
  await page.getByLabel('Misspelling', { exact: true }).fill('sun tricks');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => saved(page)).toEqual([
    { written: 'Zentrix', heard: ['zen trix', 'sun tricks', 'sentrix'] },
    { written: 'Quorbit', heard: ['corbit'] },
    { written: 'Ruiz', heard: [] },
  ]);
  await expect(page.locator('.dict-rows .dict-word')).toHaveText(['Zentrix', 'Quorbit', 'Ruiz']);
});

// AC-3: remove one misspelling; removing the last one keeps the word.
test('dictionary-remove-misspelling', async ({ page }) => {
  await openDictionary(page);
  await pick(page, 'Zentrix', 'sun trix', 'Remove');
  await expect.poll(() => saved(page).then((e) => e?.[0])).toEqual({ written: 'Zentrix', heard: ['zen trix', 'sentrix'] });
  await pick(page, 'Quorbit', 'corbit', 'Remove');
  await expect.poll(() => saved(page).then((e) => e?.[1])).toEqual({ written: 'Quorbit', heard: [] });
  await expect(dictRow(page, 'Quorbit').locator('.dict-heard')).toHaveText('—');
});

// AC-3: remove the whole word, from the keyboard.
test('dictionary-remove-word', async ({ page }) => {
  await openDictionary(page);
  await dictRow(page, 'Ruiz').getByRole('button', { name: 'Edit Ruiz' }).focus();
  await page.keyboard.press('Alt+Tab');
  await expect(dictRow(page, 'Ruiz').getByRole('button', { name: 'Remove Ruiz' })).toBeFocused();
  await dictRow(page, 'Zentrix').hover();
  await dictRow(page, 'Zentrix').getByRole('button', { name: 'Remove Zentrix' }).click();
  await expect.poll(() => saved(page)).toEqual([{ written: 'Quorbit', heard: ['corbit'] }, { written: 'Ruiz', heard: [] }]);
});

// AC-3: renaming a word keeps its misspellings.
test('dictionary-edit-word', async ({ page }) => {
  await openDictionary(page);
  await dictRow(page, 'Quorbit').hover();
  await dictRow(page, 'Quorbit').getByRole('button', { name: 'Edit Quorbit' }).click();
  await expect(page.getByLabel('Word', { exact: true })).toHaveValue('Quorbit');
  await page.getByLabel('Word', { exact: true }).fill('QuorBit');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => saved(page).then((e) => e?.[1])).toEqual({ written: 'QuorBit', heard: ['corbit'] });
});

// AC-3 (R-18, R-19): a learned misspelling is marked, and Undo takes it out; the last learned
// misspelling of a word the user added keeps the word, of a learned word removes it.
test('dictionary-learned-undo', async ({ page }) => {
  await openDictionary(page, { learned: [{ written: 'Zentrix', heard: 'sentrix' }, { written: 'Quorbit', heard: 'corbit' }, { written: 'Quorbit', heard: '' }] });
  await expect(dictRow(page, 'Zentrix').locator('.dict-item', { hasText: 'sentrix' }).locator('.dict-learned')).toHaveText('learned');
  await expect(dictRow(page, 'Zentrix').locator('.dict-item', { hasText: 'zen trix' }).locator('.dict-learned')).toHaveCount(0);
  await misspelling(page, 'Zentrix', 'sentrix').click();
  await expect(page.getByRole('menuitem', { name: 'Remove' })).toHaveCount(0);
  await page.getByRole('menuitem', { name: 'Undo' }).click();
  await expect.poll(() => saved(page).then((e) => e?.[0])).toEqual({ written: 'Zentrix', heard: ['zen trix', 'sun trix'] });
  await pick(page, 'Quorbit', 'corbit', 'Undo');
  await expect.poll(() => saved(page)).toEqual([{ written: 'Zentrix', heard: ['zen trix', 'sun trix'] }, { written: 'Ruiz', heard: [] }]);
});

test('dictionary-learned-undo-keeps-word', async ({ page }) => {
  await openDictionary(page, { learned: [{ written: 'Quorbit', heard: 'corbit' }] });
  await pick(page, 'Quorbit', 'corbit', 'Undo');
  await expect.poll(() => saved(page).then((e) => e?.[1])).toEqual({ written: 'Quorbit', heard: [] });
});

// AC-4: a misspelling for a word already there joins its row, whatever the case or accents, and
// the word keeps its spelling.
test('dictionary-add-joins-row', async ({ page }) => {
  await openDictionary(page);
  await page.locator('.dict-switch').first().click();
  await page.getByLabel('Misspelling', { exact: true }).fill('zen tricks');
  await page.getByLabel('Correct spelling', { exact: true }).fill('zéntrix');
  await page.getByRole('button', { name: 'Add' }).click();
  await expect.poll(() => saved(page).then((e) => e?.[0])).toEqual({ written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix', 'zen tricks'] });
  await expect(page.locator('.dict-rows .dict-word')).toHaveText(['Zentrix', 'Quorbit', 'Ruiz']);
});

// AC-3 (R-17): a common misspelling needs a second press, then joins the word's row.
test('dictionary-common-word', async ({ page }) => {
  await openDictionary(page, {}, { common: ['sun'] });
  await page.locator('.dict-switch').first().click();
  await page.getByLabel('Misspelling', { exact: true }).fill('sun');
  await page.getByLabel('Correct spelling', { exact: true }).fill('Zentrix');
  await page.getByRole('button', { name: 'Add' }).click();
  await expect(page.locator('.dict-hint')).toContainText('is a common word');
  await page.getByRole('button', { name: 'Add anyway' }).click();
  await expect.poll(() => saved(page).then((e) => e?.[0].heard)).toEqual(['zen trix', 'sun trix', 'sentrix', 'sun']);
});

// AC-3: a search that matches a misspelling shows its word's row.
test('dictionary-search-misspelling', async ({ page }) => {
  await openDictionary(page);
  await page.getByLabel('Search your words').fill('corb');
  await expect(page.locator('.dict-rows .dict-word')).toHaveText(['Quorbit']);
  await page.getByLabel('Search your words').fill('zen');
  await expect(page.locator('.dict-rows .dict-word')).toHaveText(['Zentrix']);
});

// AC-3: suggestions, import and export still reach their commands.
test('dictionary-suggestions-export', async ({ page }) => {
  await openDictionary(page, { suggestions: [{ written: 'Quorbit', heard: 'cuore bit', seen: 2, app: 'Notes' }] });
  await page.locator('.dict-suggestion').getByRole('button', { name: 'Not now' }).click();
  await page.getByRole('button', { name: 'Export CSV' }).click();
  const calls = await page.evaluate(() => window.__mockInvokes.map((c) => c.cmd));
  expect(calls).toContain('dictionary_suggestion');
  expect(calls).toContain('dictionary_export');
});

// Review of #371: the Suggested block's Add and Not now show without hovering (Playwright counts
// opacity 0 as visible, so the check reads it).
test('dictionary-suggestion-buttons-show', async ({ page }) => {
  await openDictionary(page, { suggestions: [{ written: 'Quorbit', heard: 'cuore bit', seen: 2, app: 'Notes' }] });
  for (const name of ['Add', 'Not now']) {
    const button = page.locator('.dict-suggestion').getByRole('button', { name, exact: true });
    expect(await button.evaluate((b) => Number(getComputedStyle(b.parentElement).opacity))).toBe(1);
  }
});

// Review of #371: a word learned, or fixed from History, while the page is open is not saved away
// by the page's next change.
test('dictionary-keeps-words-added-elsewhere', async ({ page }) => {
  await openDictionary(page);
  await page.evaluate(() => window.__dictStore([
    { written: 'Vexor', heard: ['vex or'] },
    { written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix'] },
    { written: 'Quorbit', heard: ['corbit'] },
    { written: 'Ruiz', heard: [] },
  ]));
  await pick(page, 'Zentrix', 'sun trix', 'Remove');
  await expect.poll(() => saved(page)).toEqual([
    { written: 'Vexor', heard: ['vex or'] },
    { written: 'Zentrix', heard: ['zen trix', 'sentrix'] },
    { written: 'Quorbit', heard: ['corbit'] },
    { written: 'Ruiz', heard: [] },
  ]);
});

// #373: a word learned between the page's read and its save is not saved away: the store refuses
// the save, and the page applies its change again to a fresh read.
test('dictionary-keeps-a-word-learned-mid-save', async ({ page }) => {
  await openDictionary(page);
  await page.evaluate(() => window.__learnAfterRead([
    { written: 'Vexor', heard: ['vex or'] },
    { written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix'] },
    { written: 'Quorbit', heard: ['corbit'] },
    { written: 'Ruiz', heard: [] },
  ]));
  await pick(page, 'Zentrix', 'sun trix', 'Remove');
  await expect.poll(() => page.evaluate(() => window.__dictLog)).toEqual(['save']);
  await expect.poll(() => saved(page)).toEqual([
    { written: 'Vexor', heard: ['vex or'] },
    { written: 'Zentrix', heard: ['zen trix', 'sentrix'] },
    { written: 'Quorbit', heard: ['corbit'] },
    { written: 'Ruiz', heard: [] },
  ]);
  await expect(page.locator('.dict-rows .dict-word')).toHaveText(['Vexor', 'Zentrix', 'Quorbit', 'Ruiz']);
});

// #373: when every try is refused, the page says so and shows the list as last read.
test('dictionary-every-try-refused', async ({ page }) => {
  await openDictionary(page, {}, { refuseSaves: true });
  await page.evaluate(() => window.__dictStore([
    { written: 'Vexor', heard: ['vex or'] },
    { written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix'] },
  ]));
  await pick(page, 'Zentrix', 'sun trix', 'Remove');
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'dictionary_save').length)).toBe(3);
  await expect(page.locator('#dict-error')).toHaveText('The dictionary changed meanwhile. Try again.');
  await expect(page.locator('.dict-rows .dict-word')).toHaveText(['Vexor', 'Zentrix']);
  for (const h of ['zen trix', 'sun trix', 'sentrix']) await expect(misspelling(page, 'Zentrix', h)).toBeVisible();
});

// Review of #371: two quick changes both land; the second starts from the first one's result.
test('dictionary-quick-changes', async ({ page }) => {
  await openDictionary(page, {}, { slowSave: true });
  await dictRow(page, 'Ruiz').getByRole('button', { name: 'Remove Ruiz' }).click({ force: true });
  await dictRow(page, 'Quorbit').getByRole('button', { name: 'Remove Quorbit' }).click({ force: true });
  await expect.poll(() => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'dictionary_save').length)).toBe(2);
  await expect.poll(() => saved(page)).toEqual([{ written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix'] }]);
  await expect(page.locator('.dict-rows .dict-word')).toHaveText(['Zentrix']);
});

// Review of #371: a word's only misspelling given a new word renames the word; a new spelling of
// the same word (case or accents) renames it too.
test('dictionary-edit-renames-word', async ({ page }) => {
  await openDictionary(page);
  await pick(page, 'Quorbit', 'corbit', 'Edit');
  await page.getByLabel('Correct spelling', { exact: true }).fill('Korbit');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => saved(page)).toEqual([
    { written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix'] },
    { written: 'Korbit', heard: ['corbit'] },
    { written: 'Ruiz', heard: [] },
  ]);
  await pick(page, 'Zentrix', 'sun trix', 'Edit');
  await page.getByLabel('Correct spelling', { exact: true }).fill('ZenTrix');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => saved(page).then((e) => e?.[0])).toEqual({ written: 'ZenTrix', heard: ['zen trix', 'sun trix', 'sentrix'] });
});

// Review of #371: a misspelling moved to another word leaves this one and joins that one.
test('dictionary-move-misspelling', async ({ page }) => {
  await openDictionary(page);
  await pick(page, 'Zentrix', 'sentrix', 'Edit');
  await page.getByLabel('Correct spelling', { exact: true }).fill('quorbit');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => saved(page)).toEqual([
    { written: 'Zentrix', heard: ['zen trix', 'sun trix'] },
    { written: 'Quorbit', heard: ['corbit', 'sentrix'] },
    { written: 'Ruiz', heard: [] },
  ]);
});

// Review of #371: acting on a searched list changes the word shown, not the one in its place
// before the search.
test('dictionary-act-on-search', async ({ page }) => {
  await openDictionary(page);
  await page.getByLabel('Search your words').fill('corb');
  await pick(page, 'Quorbit', 'corbit', 'Remove');
  await expect.poll(() => saved(page).then((e) => e?.[1])).toEqual({ written: 'Quorbit', heard: [] });
  await page.getByLabel('Search your words').fill('ruiz');
  await dictRow(page, 'Ruiz').getByRole('button', { name: 'Edit Ruiz' }).click({ force: true });
  await page.getByLabel('Word', { exact: true }).fill('Ruíz');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => saved(page)).toEqual([
    { written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix'] },
    { written: 'Quorbit', heard: [] },
    { written: 'Ruíz', heard: [] },
  ]);
});

// Review of #371 (R-18, R-19): a learned word with no misspellings shows Undo, which removes it.
test('dictionary-undo-learned-word', async ({ page }) => {
  await openDictionary(page, { learned: [{ written: 'Ruiz', heard: '' }] });
  await expect(dictRow(page, 'Ruiz').locator('.dict-learned')).toHaveText('learned');
  await expect(dictRow(page, 'Ruiz').getByRole('button', { name: 'Remove Ruiz' })).toHaveCount(0);
  await dictRow(page, 'Ruiz').getByRole('button', { name: 'Undo Ruiz' }).click({ force: true });
  await expect.poll(() => saved(page)).toEqual([
    { written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix'] },
    { written: 'Quorbit', heard: ['corbit'] },
  ]);
});

// Review of #371: two words with the same misspelling: removing it from one leaves the other's.
test('dictionary-shared-misspelling', async ({ page }) => {
  await openDictionary(page, { entries: [{ written: 'Zentrix', heard: ['zen trix', 'corbit'] }, { written: 'Quorbit', heard: ['corbit'] }] });
  await pick(page, 'Zentrix', 'corbit', 'Remove');
  await expect.poll(() => saved(page)).toEqual([{ written: 'Zentrix', heard: ['zen trix'] }, { written: 'Quorbit', heard: ['corbit'] }]);
  await expect(misspelling(page, 'Quorbit', 'corbit')).toBeVisible();
});

// Second review of #371: a word's only misspelling moved to a word another row has joins that
// row, and its word stays; a word goes only by its own Remove or Undo.
test('dictionary-move-only-misspelling', async ({ page }) => {
  await openDictionary(page);
  await pick(page, 'Quorbit', 'corbit', 'Edit');
  await page.getByLabel('Correct spelling', { exact: true }).fill('Zentrix');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => saved(page)).toEqual([
    { written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix', 'corbit'] },
    { written: 'Quorbit', heard: [] },
    { written: 'Ruiz', heard: [] },
  ]);
});

// Second review of #371: an edit opened while a slow save runs is still open when it ends.
test('dictionary-edit-during-save', async ({ page }) => {
  await openDictionary(page, {}, { slowSave: true });
  await pick(page, 'Zentrix', 'sun trix', 'Edit');
  await page.getByLabel('Misspelling', { exact: true }).fill('sun tricks');
  await page.getByRole('button', { name: 'Save' }).click();
  await dictRow(page, 'Ruiz').getByRole('button', { name: 'Edit Ruiz' }).click({ force: true });
  await expect.poll(() => page.evaluate(() => window.__dictLog)).toEqual(['save']);
  await expect(page.getByLabel('Word', { exact: true })).toHaveValue('Ruiz');
  await expect(page.locator('.dict-sheet')).toHaveClass(/editing/);
});

// Second review of #371: a suggestion or an import waits for a save in flight.
// #1092: tall enough that the page does not scroll. At 900×600 it scrolled by 32 px, so removing
// Ruiz pulled the page down under the pointer: a save landing between the press and the release
// of "Not now" lost its click.
test('dictionary-changes-in-order', async ({ page }) => {
  await openDictionary(page, { suggestions: [{ written: 'Quorbit', heard: 'cuore bit', seen: 2, app: 'Notes' }] }, { slowSave: true }, { width: 900, height: 800 });
  expect(await page.locator('#main').evaluate((m) => m.scrollHeight <= m.clientHeight)).toBe(true);
  await dictRow(page, 'Ruiz').getByRole('button', { name: 'Remove Ruiz' }).click({ force: true });
  await page.locator('.dict-suggestion').getByRole('button', { name: 'Not now' }).click();
  await page.locator('.dict-foot input[type=file]').setInputFiles({ name: 'words.txt', mimeType: 'text/plain', buffer: Buffer.from('Vexor\n') });
  await expect.poll(() => page.evaluate(() => window.__dictLog)).toEqual(['save', 'suggestion', 'import']);
});

// Second review of #371: a failed save says why and keeps the form as typed; the next one saves.
test('dictionary-failed-save', async ({ page }) => {
  await openDictionary(page, {}, { failSaves: 1 });
  await page.locator('.dict-switch').first().click();
  await page.getByLabel('Misspelling', { exact: true }).fill('zen tricks');
  await page.getByLabel('Correct spelling', { exact: true }).fill('Zentrix');
  await page.getByRole('button', { name: 'Add' }).click();
  await expect(page.locator('#dict-error')).toHaveText('The dictionary could not be saved.');
  await expect(page.getByLabel('Misspelling', { exact: true })).toHaveValue('zen tricks');
  await expect(page.getByLabel('Correct spelling', { exact: true })).toHaveValue('Zentrix');
  await page.getByRole('button', { name: 'Add' }).click();
  await expect.poll(() => saved(page).then((e) => e?.[0])).toEqual({ written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix', 'zen tricks'] });
  await expect(page.locator('#dict-error')).toHaveText('');
  await expect(page.getByLabel('Misspelling', { exact: true })).toHaveValue('');
});

// Spec 232, slice A2: the Calendar section's Day view: Calendar seventh with ⌘7. Invented events only (mock-tauri.js).
const withCalendar = [
  { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
  { id: 'chat', title: 'Chat', page: 'home.html', shortcut: '⌘2' },
  { id: 'history', title: 'History', page: 'home.html', shortcut: '⌘3' },
  { id: 'commands', title: 'Commands', page: 'home.html', shortcut: '⌘4' },
  { id: 'dictionary', title: 'Dictionary', page: 'home-dictionary.html', shortcut: '⌘5' },
  { id: 'insights', title: 'Insights', page: 'home.html', shortcut: '⌘6' },
  { id: 'calendar', title: 'Calendar', page: 'home.html', shortcut: '⌘7' },
];
const calendarCalls = (page) =>
  page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'calendar_range').map((c) => c.args));

// AC-1, AC-3 (UI), AC-4: the Day view: strip with the all-day event and untimed tasks, one
// column with blocks side by side, a task chip at its time, the now line on today; the page
// opens from the cache with no fetch.
test('calendar', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = { home_sections: sections };
  }, withCalendar);
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('nav a[data-id="calendar"]')).toHaveClass(/on/);
  await expect(page.locator('nav a[data-id="calendar"] kbd')).toHaveText('⌘7');
  await expect(page.locator('#calendar-range')).toHaveText('Friday 27 November 2026');
  await expect(page.locator('#calendar-status')).toContainText('Updated 09:12');
  await expect(page.locator('.strip .allday')).toHaveText(['Offsite planning']);
  await expect(page.locator('.strip .task .title')).toHaveText(['Book the dentist', 'Renew the parking permit']);
  await expect(page.locator('.column')).toHaveCount(1);
  // The hour window at 09:30 is 06:00 to 16:00 (R-3a): the 17:00 dentist and the 16:00 task are
  // counted below it, not drawn (R-3d).
  expect(await hourWindow(page)).toMatchObject({ start: 6, hours: 10 });
  await expect(page.locator('.block')).toHaveCount(4);
  await expect(page.locator('.edge.later .note')).toHaveText(['2 later']);
  // The now line at 09:30, on today; Stand-up is past.
  await expect(page.locator('.now')).toHaveCount(1);
  expect(await nowAt(page)).toBeCloseTo(9.5, 2);
  await expect(page.locator('[data-key="google:personal/a"]')).toHaveClass(/past/);
  await expect(page).toHaveScreenshot('calendar.png');
  expect(await layoutProblems(page)).toEqual([]);
  // Two hours later (08:00 to 18:00) shows them.
  await page.keyboard.press('Shift+ArrowDown');
  await page.keyboard.press('Shift+ArrowDown');
  await expect(page.locator('.block')).toHaveCount(5);
  await expect(page.locator('.chip')).toHaveText(['Send the weekly update']);
  // Overlapping blocks share the column side by side.
  const call = await page.locator('[data-key="google:personal/b"]').boundingBox();
  const review = await page.locator('[data-key="google:personal/c"]').boundingBox();
  expect(review.x).toBeGreaterThan(call.x + call.width - 2);
  // No task inside an event (R-7): the chip lies under no block.
  const chip = await page.locator('.chip').boundingBox();
  for (const b of await page.locator('.block').all()) {
    const box = await b.boundingBox();
    expect(chip.y >= box.y + box.height || chip.y + chip.height <= box.y).toBe(true);
  }
  // R-12: opening read the cache only.
  expect((await calendarCalls(page)).map((a) => a.fetch)).toEqual([false]);
  // R-14, R-22: leaving Calendar drops the fetched range in Rust at once.
  await page.locator('nav a[data-id="history"]').click();
  await expect.poll(() => page.evaluate(() => window.__mockCalls.filter((c) => c === 'calendar_leave').length)).toBe(1);
});

// AC-6 (R-15): holding → across ten days fetches only the day stopped on, after 300 ms; the day
// shows "Loading…" until then, never an empty day that looks free (R-16).
test('calendar-fetch-on-stop', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = {
      home_sections: sections,
      // Google answers after a second.
      calendar_range: (args) =>
        args.fetch ? new Promise((done) => setTimeout(() => done(window.__fixtureCalendar(args)), 1000)) : window.__fixtureCalendar(args),
    };
  }, withCalendar);
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  for (let i = 0; i < 10; i++) await page.keyboard.press('ArrowRight');
  await expect(page.locator('#calendar-range')).toHaveText('Monday 7 December 2026');
  await expect(page.locator('#calendar-status')).toContainText('Loading…');
  await expect(page.locator('.loading')).toHaveText('Loading…');
  await expect(page.locator('.block')).toHaveCount(5);
  const fetched = (await calendarCalls(page)).filter((a) => a.fetch);
  expect(fetched).toEqual([{ from: '2026-12-07', to: '2026-12-08', fetch: true }]);
  await expect(page.locator('#calendar-status')).toContainText('Updated');
  // T returns to today, from the cache.
  await page.keyboard.press('t');
  await expect(page.locator('#calendar-range')).toHaveText('Friday 27 November 2026');
});

// AC-7, AC-8 (R-16, R-18, R-20, R-21): the failed, offline, withheld, connect and sign-in lines, with the
// day's tasks still shown.
test('calendar-states', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = {
      home_sections: sections,
      calendar_range: (args) => ({ ...window.__fixtureCalendar(args), no_account: true, sign_in: ['work'], failed: ['personal'], scope_missing: ['family'], offline: true, withheld: ['Wed 2 Dec', 'Fri 4 Dec'] }),
    };
  }, withCalendar);
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('#calendar-connect')).toContainText('Connect Google to see your calendar here');
  await expect(page.locator('#calendar-sign-in')).toContainText('Google asked you to sign in again (work)');
  await expect(page.locator('#calendar-failed')).toContainText('Could not reach Google Calendar (personal)');
  // AC-25: a read the account's grant does not allow has its own line, opening that account's row.
  await expect(page.locator('#calendar-scope')).toContainText("Google doesn't allow Hyper to read this account's calendar (family)");
  await expect(page.locator('#calendar-offline')).toHaveText('Offline: events not shown');
  // Issue #615, AC-5: the days Google withheld an event on, by name.
  await expect(page.locator('#calendar-withheld')).toHaveText('Google withheld an event on Wed 2 Dec, Fri 4 Dec (data protection)');
  await expect(page.locator('.strip .task')).toHaveCount(2);
  await page.locator('#calendar-failed button').click();
  expect((await calendarCalls(page)).some((a) => a.fetch)).toBe(true);
  expect(await layoutProblems(page)).toEqual([]);
});

// AC-5 (R-8, R-9): ↵ on an event with a meeting link opens it through Rust by its key; a link
// that is not a web link shows as text in the popover and opens nothing; Esc closes it.
test('calendar-open', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = { home_sections: sections };
  }, withCalendar);
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  const opened = () => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'calendar_open').map((c) => c.args.key));
  // ↓ walks the strip (the all-day event, then the two tasks), then Stand-up and Team call.
  for (let i = 0; i < 5; i++) await page.keyboard.press('ArrowDown');
  await expect(page.locator('[data-key="google:personal/b"]')).toHaveClass(/on/);
  await page.keyboard.press('Enter');
  expect(await opened()).toEqual(['google:personal/b']);
  await page.locator('[data-key="google:personal/c"]').click();
  await expect(page.locator('.details')).toContainText('zoommtg://example/123');
  await expect(page.locator('.details button', { hasText: 'Join' })).toHaveCount(0);
  await page.keyboard.press('Enter');
  expect(await opened()).toEqual(['google:personal/b']);
  await page.keyboard.press('Escape');
  await expect(page.locator('.details')).toHaveCount(0);
  await page.locator('[data-key="google:personal/b"]').click();
  await expect(page.locator('.details')).toHaveScreenshot('calendar-details.png');
});

// AC-4 (R-5, R-22): the now line moves once a minute while the page is visible, and no tick
// fires while it is hidden.
test('calendar-now-line', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = { home_sections: sections };
  }, withCalendar);
  await page.clock.install({ time: new Date('2026-11-27T09:30:00+01:00') });
  await page.setViewportSize({ width: 1100, height: 800 });
  await page.goto('home.html#calendar');
  await expect(page.locator('.now')).toHaveCount(1);
  const top = () => nowAt(page);
  expect(await top()).toBeCloseTo(9.5, 3);
  await page.clock.runFor(60_000);
  expect(await top()).toBeCloseTo(9.5 + 1 / 60, 3);
  await page.evaluate(() => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await page.clock.runFor(180_000);
  expect(await top()).toBeCloseTo(9.5 + 1 / 60, 3);
});

// AC-10 (spec 98 R-24): the Calendar pages keep nothing in web storage.
test('calendar-no-web-storage', async () => {
  const { readFileSync, readdirSync } = await import('node:fs');
  const dir = new URL('../web/src/home/', import.meta.url);
  const files = readdirSync(dir).filter((f) => /^(Calendar|EventDetails|calendar)/.test(f));
  expect(files.length).toBeGreaterThanOrEqual(4);
  for (const f of files) {
    expect(readFileSync(new URL(f, dir), 'utf8')).not.toMatch(/localStorage|sessionStorage|indexedDB/);
  }
});

// Spec 232, slice A3: the Week view. The page opens on the view Rust remembers (R-2); the
// mock's week (23 to 29 November 2026, today Friday 27) has two accounts, so each block carries
// its account word (R-6). Invented events only (mock-tauri.js).
const withWeek = (sections, extra = {}) => ({ home_sections: sections, calendar_view_get: 'week', ...extra });

// #1378: Week's strip. Each item as [sel, first day, last day, row], measured on screen against the
// day columns and the strip's rows, never read from the data the page was given.
const stripDrawn = (page) =>
  page.evaluate(() => {
    const columns = [...document.querySelectorAll('.grid .column')].map((c) => c.getBoundingClientRect());
    const cells = document.querySelector('.cells');
    if (!cells) return [];
    const gap = parseFloat(getComputedStyle(cells).rowGap);
    let y = cells.getBoundingClientRect().top;
    const rows = getComputedStyle(cells).gridTemplateRows.split(' ').map((h) => {
      const top = y;
      y += parseFloat(h) + gap;
      return top;
    });
    return [...cells.querySelectorAll('[data-sel]')].map((el) => {
      const r = el.getBoundingClientRect();
      const first = columns.findIndex((c) => r.left >= c.left - 1.5 && r.left < c.right - 1.5);
      const last = columns.findIndex((c) => r.right > c.left + 1.5 && r.right <= c.right + 1.5);
      return [el.dataset.sel, first, last, rows.findIndex((top) => Math.abs(top - r.top) < 2)];
    });
  });

// Opens Week (23 to 29 November 2026) with a strip of its own and empty hours. An event is
// { id, first, last } in days of the week, `before` or `after` when it goes on outside it; `tasks`
// has the titles of each day's tasks.
const openStrip = async (page, { events = [], tasks = {} }) => {
  await page.addInitScript(
    ([overrides, events, tasks]) => {
      const calendar_range = (args) => {
        const range = window.__fixtureCalendar(args);
        const one = range.days.length === 1;
        range.days.forEach((d) => {
          const i = (new Date(`${d.day}T12:00:00`).getDay() + 6) % 7;
          d.all_day = events
            .filter((e) => i >= e.first && i <= e.last)
            .map((e) => ({ key: `google:work/${e.id}`, title: e.id, account: null, colour: 0, time: 'All day', when: `${e.id}'s days, All day`, join: false, google: false, link_text: null }));
          d.tasks = (tasks[i] ?? []).map((title, n) => ({ id: 100 * (i + 1) + n, title, marks: [], stale: false, rolled: 0 }));
          d.timed = [];
        });
        range.bars = one ? [] : window.__fixtureBars(range.days, Object.fromEntries(events.map((e) => [`google:work/${e.id}`, { before: !!e.before, after: !!e.after }])));
        return range;
      };
      window.__mockOverrides = { ...overrides, calendar_range };
    },
    [withWeek(withCalendar), events, tasks],
  );
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('.cells')).toBeVisible();
};
const NOV = ['2026-11-23', '2026-11-24', '2026-11-25', '2026-11-26', '2026-11-27', '2026-11-28', '2026-11-29'];
const barAt = (id, first, last, row) => [`${NOV[first]}/google:work/${id}`, first, last, row];
const mores = (page) => page.locator('.cells .more').evaluateAll((els) => Object.fromEntries(els.map((el) => [el.dataset.day, el.textContent])));

// AC-1, AC-3, AC-4: one bar over its days, its title once, in one row; a straight end against the
// week's edge where the event goes on, a rounded one with a gap where it really ends.
test('calendar-week-bar-days', async ({ page }) => {
  await openStrip(page, {
    events: [
      { id: 'Trip', first: 0, last: 2, before: true },
      { id: 'Fair', first: 2, last: 4 },
      { id: 'Visit', first: 5, last: 6, after: true },
      { id: 'Leave', first: 0, last: 6, before: true, after: true },
      { id: 'Offsite', first: 3, last: 3 },
    ],
  });
  expect(await stripDrawn(page)).toEqual([
    barAt('Leave', 0, 6, 0),
    barAt('Trip', 0, 2, 1),
    barAt('Fair', 2, 4, 2),
    barAt('Offsite', 3, 3, 1),
    barAt('Visit', 5, 6, 1),
  ]);
  await expect(page.locator('.cells .allday .title')).toHaveText(['Leave', 'Trip', 'Fair', 'Offsite', 'Visit']);
  await expect(page.locator('.cells .more')).toHaveCount(0);
  const ends = await page.evaluate(() => {
    const columns = [...document.querySelectorAll('.grid .column')].map((c) => c.getBoundingClientRect());
    const near = (list, x) => Math.min(...list.map((v) => Math.abs(v - x)));
    return Object.fromEntries(
      [...document.querySelectorAll('.cells .allday')].map((el) => {
        const [r, cs] = [el.getBoundingClientRect(), getComputedStyle(el)];
        const left = [near(columns.map((c) => c.left), r.left) < 1.5, parseFloat(cs.borderTopLeftRadius) === 0];
        const right = [near(columns.map((c) => c.right), r.right) < 1.5, parseFloat(cs.borderTopRightRadius) === 0];
        return [el.querySelector('.title').textContent, { left, right }];
      }),
    );
  });
  // [against the edge, straight] at each end.
  const [cut, own] = [[true, true], [false, false]];
  expect(ends).toEqual({
    Leave: { left: cut, right: cut },
    Trip: { left: cut, right: own },
    Fair: { left: own, right: own },
    Offsite: { left: own, right: own },
    Visit: { left: own, right: cut },
  });
  // AC-9: the tooltip has the event's own days.
  await expect(page.locator('.cells .allday').nth(1)).toHaveAttribute('title', "Trip · Trip's days, All day");
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('calendar-week-bars.png');
});

// AC-5, AC-6: tasks take the free rows, also above a bar; a day with exactly four items hides
// nothing.
test('calendar-week-bar-tasks', async ({ page }) => {
  await openStrip(page, {
    events: [{ id: 'Fair', first: 0, last: 1 }, { id: 'Trip', first: 1, last: 4 }],
    tasks: { 1: ['One', 'Two'], 3: ['Three', 'Four', 'Five'] },
  });
  expect(await stripDrawn(page)).toEqual([
    barAt('Fair', 0, 1, 0),
    barAt('Trip', 1, 4, 1),
    [`${NOV[1]}/task/200`, 1, 1, 2],
    [`${NOV[1]}/task/201`, 1, 1, 3],
    [`${NOV[3]}/task/400`, 3, 3, 0],
    [`${NOV[3]}/task/401`, 3, 3, 2],
    [`${NOV[3]}/task/402`, 3, 3, 3],
  ]);
  await expect(page.locator('.cells .more')).toHaveCount(0);
});

// AC-6: a bar is hidden on all its days or on none, and each day counts what it does not show.
const WEEK = ['A', 'B', 'C', 'D'].map((id) => ({ id, first: 0, last: 6 }));
test('calendar-week-bar-hidden-by-a-task', async ({ page }) => {
  await openStrip(page, { events: WEEK, tasks: { 2: ['Pay'] } });
  expect(await stripDrawn(page)).toEqual([barAt('A', 0, 6, 0), barAt('B', 0, 6, 1), barAt('C', 0, 6, 2)]);
  expect(await mores(page)).toEqual(Object.fromEntries(NOV.map((day, i) => [day, i === 2 ? '+2 more' : '+1 more'])));
  // It opens its own day in Day view, which lists them all (AC-8).
  await page.locator(`.cells .more[data-day="${NOV[2]}"]`).click();
  await expect(page.locator('#calendar-range')).toHaveText('Wednesday 25 November 2026');
  await expect(page.locator('.strip .allday .title')).toHaveText(['A', 'B', 'C', 'D']);
  await expect(page.locator('.strip .task .title')).toHaveText(['Pay']);
});
test('calendar-week-bar-hidden-by-a-bar', async ({ page }) => {
  await openStrip(page, { events: [...['A', 'B', 'C', 'D'].map((id) => ({ id, first: 0, last: 1 })), { id: 'E', first: 1, last: 4 }], tasks: { 3: ['Pay'] } });
  // E is on row 5, so Tuesday is short of room and D, on row 4 there, goes too.
  expect(await stripDrawn(page)).toEqual([barAt('A', 0, 1, 0), barAt('B', 0, 1, 1), barAt('C', 0, 1, 2), [`${NOV[3]}/task/400`, 3, 3, 0]]);
  expect(await mores(page)).toEqual({ [NOV[0]]: '+1 more', [NOV[1]]: '+2 more', [NOV[2]]: '+1 more', [NOV[3]]: '+1 more', [NOV[4]]: '+1 more' });
});

// AC-7: ↑ and ↓ take each item once, in the order drawn, a day's hidden ones after its shown ones;
// a hidden one shows on a fifth row, over all its days, only while it is selected.
test('calendar-week-bar-keys', async ({ page }) => {
  await openStrip(page, { events: [...WEEK, { id: 'F', first: 4, last: 5 }], tasks: { 2: ['Pay'] } });
  const reached = () =>
    page.evaluate(() => [...document.querySelectorAll('[data-sel]')].filter((el) => el.matches('.on') || el.querySelector('.sel')).map((el) => el.dataset.sel));
  const shown = [barAt('A', 0, 6, 0), barAt('B', 0, 6, 1), barAt('C', 0, 6, 2)];
  // A click on any day of a bar selects the one bar and opens its details.
  const box = await page.locator('[data-key="google:work/A"]').boundingBox();
  await page.mouse.click(box.x + box.width * 0.8, box.y + box.height / 2);
  await expect(page.locator('.details')).toContainText("A's days, All day");
  await page.keyboard.press('Escape');
  const order = [barAt('A', 0)[0], barAt('B', 0)[0], barAt('C', 0)[0], barAt('D', 0)[0], `${NOV[2]}/task/300`, barAt('F', 4)[0]];
  expect(await reached()).toEqual([order[0]]);
  const walk = [order[0]];
  const more = {};
  for (let i = 1; i < order.length; i++) {
    await page.keyboard.press('ArrowDown');
    const now = await reached();
    expect(now).toHaveLength(1);
    walk.push(now[0]);
    more[now[0]] = await mores(page);
    const fifth = { [order[3]]: [order[3], 0, 6, 4], [order[4]]: [order[4], 2, 2, 4], [order[5]]: [order[5], 4, 5, 4] }[now[0]];
    const drawn = await stripDrawn(page);
    expect(drawn.filter((item) => item[3] < 4)).toEqual(shown);
    expect(drawn.filter((item) => item[3] >= 4)).toEqual(fifth ? [fifth] : []);
    if (now[0] === order[3]) {
      // ⌘K opens beside it.
      await page.keyboard.press('Meta+k');
      const [bar, menu] = [await page.locator('[data-key="google:work/D"]').boundingBox(), await page.locator('.menu').boundingBox()];
      expect(Math.abs(menu.x - Math.max(12, bar.x))).toBeLessThan(2);
      expect(Math.abs(menu.y - (bar.y + bar.height + 4))).toBeLessThan(2);
      await page.keyboard.press('Escape');
    }
  }
  expect(walk).toEqual(order);
  // The count goes down by one on the days the shown one covers, and "+0 more" is never drawn.
  expect(more[order[1]]).toEqual({ [NOV[0]]: '+1 more', [NOV[1]]: '+1 more', [NOV[2]]: '+2 more', [NOV[3]]: '+1 more', [NOV[4]]: '+2 more', [NOV[5]]: '+2 more', [NOV[6]]: '+1 more' });
  expect(more[order[3]]).toEqual({ [NOV[2]]: '+1 more', [NOV[4]]: '+1 more', [NOV[5]]: '+1 more' });
  expect(more[order[4]]).toEqual({ ...more[order[1]], [NOV[2]]: '+1 more' });
  await page.keyboard.press('ArrowDown');
  expect(await reached()).toEqual([order[5]]);
  for (let i = order.length - 2; i >= 0; i--) {
    await page.keyboard.press('ArrowUp');
    expect(await reached()).toEqual([order[i]]);
  }
});
// AC-7: of a day's hidden items, its bars come before its tasks.
test('calendar-week-bar-keys-hidden-bar-first', async ({ page }) => {
  await openStrip(page, { events: WEEK, tasks: { 0: ['Pay'] } });
  await page.locator('[data-key="google:work/C"]').click();
  await page.keyboard.press('Escape');
  for (const sel of [barAt('D', 0)[0], `${NOV[0]}/task/100`]) {
    await page.keyboard.press('ArrowDown');
    expect((await stripDrawn(page)).filter((item) => item[3] >= 4).map((item) => item[0])).toEqual([sel]);
  }
});

// #478 (AC-12): Calendar adds no layer of its own. WebKit drew one for a sticky head inside the
// grid, one for the grid's border and, while it scrolled, kept all 24 hours drawn; so nothing in
// the grid is sticky, fixed, promoted (will-change, 3D transform) or blurred, it has no border,
// it does not scroll (R-3a), and the head's columns line up with the grid's.
test('calendar-grid-layers', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = overrides;
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('.grid .block').first()).toBeVisible();
  const promoted = await page.evaluate(() => {
    const grid = document.querySelector('.grid');
    const top = document.querySelector('.frame .top');
    const found = [];
    for (const el of [top, ...top.querySelectorAll('*'), grid, ...grid.querySelectorAll('*')]) {
      const cs = getComputedStyle(el);
      const name = `${el.tagName.toLowerCase()}.${el.className}`;
      if (['sticky', 'fixed'].includes(cs.position)) found.push(`${name}: position ${cs.position}`);
      if (cs.willChange !== 'auto') found.push(`${name}: will-change ${cs.willChange}`);
      if (cs.transform.startsWith('matrix3d')) found.push(`${name}: 3D transform`);
      if (cs.backdropFilter && cs.backdropFilter !== 'none') found.push(`${name}: backdrop-filter`);
      if (cs.filter !== 'none') found.push(`${name}: filter`);
    }
    const b = getComputedStyle(grid);
    for (const side of ['Top', 'Right', 'Bottom', 'Left']) {
      if (parseFloat(b[`border${side}Width`]) > 0) found.push(`.grid: border-${side.toLowerCase()}`);
    }
    return found;
  });
  expect(promoted).toEqual([]);
  // The head is outside the grid, and the grid does not scroll at all (R-3a): a script setting
  // its scroll position moves nothing.
  expect(await page.locator('.grid .top, .grid .heads').count()).toBe(0);
  expect(await page.locator('.grid').evaluate((g) => { g.scrollTop = 500; return g.scrollTop; })).toBe(0);
  // With scrollbars that take room (Always show scroll bars), the grid still has none, so the
  // head needs no gutter to line up (review of PR 484).
  await page.addStyleTag({ content: '.grid::-webkit-scrollbar { width: 15px; }' });
  expect(await page.locator('.grid').evaluate((g) => g.offsetWidth - g.clientWidth)).toBe(0);
  // Each day head lines up with its column.
  for (const day of ['2026-11-23', '2026-11-27', '2026-11-29']) {
    const head = await page.locator(`.week .head[data-day="${day}"]`).boundingBox();
    const column = await page.locator(`.grid .column[data-day="${day}"]`).boundingBox();
    expect(Math.abs(head.x - column.x)).toBeLessThan(1.5);
    expect(Math.abs(head.width - column.width)).toBeLessThan(1.5);
  }
});

// The hour window (R-3a to R-3e, D-10): what the grid shows and where an item sits in it.
const hourWindow = (page) =>
  page.locator('.grid').evaluate((g) => ({ start: Number(g.dataset.start), hours: Number(g.dataset.hours), hour: g.clientHeight / Number(g.dataset.hours) }));
const hourLabels = (page) => page.locator('.grid .hour').allTextContents();
const nowAt = async (page) => {
  const w = await hourWindow(page);
  const top = await page.locator('.now').evaluate((el) => parseFloat(el.style.top));
  return w.start + top / w.hour;
};
const openWeekAt = async (page, time, size = { width: 1100, height: 800 }, ready = '.grid .block') => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = overrides;
  }, withWeek(withCalendar));
  await page.clock.install({ time: new Date(time) });
  await page.setViewportSize(size);
  await page.goto('home.html#calendar');
  await expect(page.locator(ready).first()).toBeVisible();
};

// AC-21 (R-3a, R-3e): today's window runs from 3 hours before the current hour to 7 after and
// moves with the clock; a week without today shows 08:00 to 18:00; the grid never scrolls and
// draws no hour outside its window.
test('calendar-hour-window', async ({ page }) => {
  await openWeekAt(page, '2026-11-27T11:20:00+01:00');
  expect(await hourWindow(page)).toMatchObject({ start: 8, hours: 10 });
  expect(await hourLabels(page)).toEqual(['09:00', '10:00', '11:00', '12:00', '13:00', '14:00', '15:00', '16:00', '17:00']);
  expect(await nowAt(page)).toBeCloseTo(8 + 200 / 60, 2);
  expect(await page.locator('.grid').evaluate((g) => g.scrollHeight <= g.clientHeight && getComputedStyle(g).overflowY !== 'auto' && getComputedStyle(g).overflowY !== 'scroll')).toBe(true);
  // At 12:00 the tick moves the window to 09:00 to 19:00.
  await page.clock.runFor(40 * 60_000);
  await expect.poll(() => hourWindow(page).then((w) => w.start)).toBe(9);
  // The next week has no today: 08:00 to 18:00.
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('#calendar-range')).toHaveText('30 November – 6 December 2026');
  await expect.poll(() => hourWindow(page).then((w) => w.start)).toBe(8);
  await expect(page.locator('.now')).toHaveCount(0);
});

// AC-21 (R-3a): late in the day the window keeps its 10 hours inside the day; Day view too.
test('calendar-hour-window-late', async ({ page }) => {
  await openWeekAt(page, '2026-11-27T22:30:00+01:00');
  expect(await hourWindow(page)).toMatchObject({ start: 14, hours: 10 });
  expect(await nowAt(page)).toBeCloseTo(22.5, 2);
  await page.keyboard.press('d');
  await expect(page.locator('.grid .column')).toHaveCount(1);
  expect(await hourWindow(page)).toMatchObject({ start: 14, hours: 10 });
  // Another day in Day view: 08:00 to 18:00.
  await page.keyboard.press('ArrowLeft');
  await expect.poll(() => hourWindow(page).then((w) => w.start)).toBe(8);
});

// R-3e, R-5 (the owner did not see the now line in a test copy that had walked 20 weeks ahead):
// the red line is on today's column at the current time in Week and Day, stays there while the
// window is shifted and still holds the time, goes when the time leaves the window, and is back
// with T.
test('calendar-hour-window-now-line', async ({ page }) => {
  await openWeekAt(page, '2026-11-27T11:20:00+01:00');
  const line = page.locator('.column[data-day="2026-11-27"] .now');
  await expect(page.locator('.now')).toHaveCount(1);
  await expect(line).toBeVisible();
  // Polled: right after a shift or a change of view the grid can be drawn before the line's
  // offset follows its new height, so one read may land in between (12.13 h after D, under load).
  await expect.poll(() => nowAt(page)).toBeCloseTo(11 + 20 / 60, 2);
  // Shifted two hours earlier (06:00 to 16:00): still in the window, at the same time.
  await page.keyboard.press('Shift+ArrowUp');
  await page.keyboard.press('Shift+ArrowUp');
  await expect(line).toBeVisible();
  await expect.poll(() => nowAt(page)).toBeCloseTo(11 + 20 / 60, 2);
  // Shifted until 11:20 is above the window (12:00 to 22:00): no line, as for any hidden item.
  for (let i = 0; i < 6; i++) await page.keyboard.press('Shift+ArrowDown');
  expect((await hourWindow(page)).start).toBe(12);
  await expect(page.locator('.now')).toHaveCount(0);
  // T brings today's window back, and the line with it; Day view shows it too.
  await page.keyboard.press('t');
  await expect(line).toBeVisible();
  await page.keyboard.press('d');
  await expect(page.locator('.column')).toHaveCount(1);
  await expect(line).toBeVisible();
  await expect.poll(() => nowAt(page)).toBeCloseTo(11 + 20 / 60, 2);
  await page.getByRole('button', { name: 'Earlier hours' }).click();
  await expect(line).toBeVisible();
  await expect.poll(() => nowAt(page)).toBeCloseTo(11 + 20 / 60, 2);
});

// AC-22 (R-3c): Earlier, Later, ⇧↑, ⇧↓ and a scroll of one hour each shift the window an hour;
// it stops at 00:00 and 24:00; another week, or T, resets it.
test('calendar-hour-window-shift', async ({ page }) => {
  await openWeekAt(page, '2026-11-27T11:20:00+01:00');
  const start = () => hourWindow(page).then((w) => w.start);
  await page.getByRole('button', { name: 'Earlier hours' }).click();
  expect(await start()).toBe(7);
  await page.getByRole('button', { name: 'Later hours' }).click();
  await page.keyboard.press('Shift+ArrowDown');
  expect(await start()).toBe(9);
  await page.keyboard.press('Shift+ArrowUp');
  expect(await start()).toBe(8);
  const { hour } = await hourWindow(page);
  await page.locator('.grid').hover();
  await page.mouse.wheel(0, hour + 1);
  await expect.poll(start).toBe(9);
  for (let i = 0; i < 12; i++) await page.keyboard.press('Shift+ArrowUp');
  expect(await start()).toBe(0);
  await expect(page.getByRole('button', { name: 'Earlier hours' })).toBeDisabled();
  for (let i = 0; i < 20; i++) await page.keyboard.press('Shift+ArrowDown');
  expect(await start()).toBe(14);
  await expect(page.getByRole('button', { name: 'Later hours' })).toBeDisabled();
  // T goes back to today's window.
  await page.keyboard.press('t');
  await expect.poll(start).toBe(8);
  // Another week resets it too.
  await page.keyboard.press('Shift+ArrowDown');
  await page.keyboard.press('ArrowRight');
  await expect.poll(start).toBe(8);
});

// #1191 AC-6, AC-7 (R-3c, kept with AC-21 and AC-22): a trackpad scroll of less than an hour moves
// the hours and the items by as many points while the gesture lasts, drawing only what the grid
// shows; when it ends the window settles on the nearer whole hour; at 00:00 it does not move up.
test('calendar-hour-window-smooth-scroll', async ({ page }) => {
  await openWeekAt(page, '2026-11-27T11:20:00+01:00');
  // The clock held, so the gesture's end comes only when the test says.
  await page.clock.pauseAt(new Date('2026-11-27T11:20:30+01:00'));
  const { hour } = await hourWindow(page);
  const drawn = () => page.locator('.grid').evaluate((g) => ({
    room: g.clientHeight,
    labels: Object.fromEntries([...g.querySelectorAll('.hour')].map((el) => [el.textContent, parseFloat(el.style.top)])),
    blocks: [...g.querySelectorAll('.block')].map((el) => ({ key: el.dataset.key, top: parseFloat(el.style.top), height: parseFloat(el.style.height) })),
  }));
  const rest = await drawn();
  expect(rest.labels['09:00']).toBeCloseTo(hour, 1);
  await page.locator('.grid').hover();
  const delta = Math.round(hour * 0.4);
  await page.mouse.wheel(0, delta);
  // Mid-gesture: still the 08:00 window, everything drawn `delta` points higher, nothing outside.
  await expect.poll(() => drawn().then((d) => d.labels['09:00'])).toBeCloseTo(hour - delta, 0);
  const mid = await drawn();
  expect((await hourWindow(page)).start).toBe(8);
  for (const top of Object.values(mid.labels)) expect(top > 0 && top < mid.room).toBe(true);
  for (const b of mid.blocks) {
    expect(b.top).toBeGreaterThanOrEqual(-0.5);
    expect(b.top + b.height).toBeLessThanOrEqual(mid.room + 0.5);
    const before = rest.blocks.find((r) => r.key === b.key);
    if (before && before.top >= delta && before.top + before.height <= rest.room) expect(b.top).toBeCloseTo(before.top - delta, 0);
  }
  // The gesture ends: 0.4 of an hour settles back on 08:00.
  await page.clock.runFor(1000);
  await expect.poll(() => drawn().then((d) => d.labels['09:00'])).toBeCloseTo(hour, 1);
  expect((await hourWindow(page)).start).toBe(8);
  // 0.6 of an hour settles on the next one.
  await page.mouse.wheel(0, Math.round(hour * 0.6));
  await page.clock.runFor(1000);
  await expect.poll(start(page)).toBe(9);
  expect((await drawn()).labels['10:00']).toBeCloseTo(hour, 1);
  // At 00:00 a scroll up moves nothing.
  for (let i = 0; i < 12; i++) await page.keyboard.press('Shift+ArrowUp');
  expect((await hourWindow(page)).start).toBe(0);
  // Read once the grid has handled the wheel (a listener added after the grid's own runs after
  // it), so the check cannot pass by reading before the event lands.
  await page.locator('.grid').evaluate((g) => { window.__wheeled = new Promise((done) => g.addEventListener('wheel', () => done(), { once: true })); });
  await page.mouse.wheel(0, -delta);
  await page.evaluate(() => window.__wheeled);
  expect((await drawn()).labels['01:00']).toBeCloseTo(hour, 1);
  await page.clock.runFor(1000);
  expect((await hourWindow(page)).start).toBe(0);
});
const start = (page) => () => hourWindow(page).then((w) => w.start);

// AC-23 (R-3d, R-22a): items wholly outside the window are counted at the column's edge, not drawn;
// one partly inside is cut at the edge; a note shows its nearest item; ↓ to a hidden item shows it.
test('calendar-hour-window-hidden', async ({ page }) => {
  // 09:30: today's window is 06:00 to 16:00.
  await openWeekAt(page, '2026-11-27T09:30:00+01:00');
  expect(await hourWindow(page)).toMatchObject({ start: 6, hours: 10 });
  const fri = '2026-11-27', thu = '2026-11-26';
  const note = (day, edge) => page.locator(`.edge.${edge} .note[data-day="${day}"]`);
  await expect(note(fri, 'earlier')).toHaveText('1 earlier');
  await expect(note(fri, 'later')).toHaveText('1 later');
  await expect(note(thu, 'later')).toHaveText('2 later');
  await expect(note(thu, 'earlier')).toHaveText('');
  await expect(page.locator('[data-key="google:work/deploy"]')).toHaveCount(0);
  await expect(page.locator('.chip', { hasText: 'Send the weekly update' })).toHaveCount(0);
  await expect(page.locator(`[data-key="google:work/${thu}-one"]`)).toHaveCount(1);
  // Four hours earlier (02:00 to 12:00): the 11:30 to 12:30 review is cut at 12:00.
  for (let i = 0; i < 4; i++) await page.keyboard.press('Shift+ArrowUp');
  const w = await hourWindow(page);
  expect(w.start).toBe(2);
  const review = await page.locator(`[data-key="google:work/${fri}-review"]`).boundingBox();
  const grid = await page.locator('.grid').boundingBox();
  expect(review.y + review.height).toBeLessThanOrEqual(grid.y + grid.height + 0.5);
  expect(review.height).toBeCloseTo(w.hour / 2, 0);
  // From 11:00 (five hours later than 06:00): Tuesday's 10:00 to 11:30 planning starts before the
  // window and is drawn from its top, half an hour tall.
  await page.keyboard.press('t');
  await expect.poll(() => hourWindow(page).then((x) => x.start)).toBe(6);
  for (let i = 0; i < 5; i++) await page.keyboard.press('Shift+ArrowDown');
  const late = await hourWindow(page);
  expect(late.start).toBe(11);
  const plan = page.locator('[data-key="google:work/2026-11-24-plan"]');
  const [planTop, planHeight] = await plan.evaluate((el) => [parseFloat(el.style.top), parseFloat(el.style.height)]);
  expect(planTop).toBe(0);
  expect(planHeight / late.hour).toBeCloseTo(0.5, 3);
  await expect(page.locator('.edge.earlier .note[data-day="2026-11-24"]')).toHaveText('1 earlier');
  // Back to today's window; "1 earlier" on Friday shows the night deploy.
  await page.keyboard.press('t');
  await expect.poll(() => hourWindow(page).then((x) => x.start)).toBe(6);
  await note(fri, 'earlier').getByRole('button').click();
  await expect(page.locator('[data-key="google:work/deploy"]')).toHaveCount(1);
  expect((await hourWindow(page)).start).toBe(0);
  // ↓ through the week reaches Friday's 16:00 task chip, and the window moves to show it.
  await page.keyboard.press('t');
  await expect.poll(() => hourWindow(page).then((x) => x.start)).toBe(6);
  for (let i = 0; i < 40 && !(await page.locator('.chip.on', { hasText: 'Send the weekly update' }).count()); i++) {
    await page.keyboard.press('ArrowDown');
  }
  await expect(page.locator('.chip.on', { hasText: 'Send the weekly update' })).toBeVisible();
  expect((await hourWindow(page)).start).toBeGreaterThan(6);
});

// AC-24 (R-3b): in a short page the window shows as many whole hours as fit at 24 pt, at least 4.
test('calendar-hour-window-short', async ({ page }) => {
  await openWeekAt(page, '2026-11-27T11:20:00+01:00', { width: 900, height: 480 });
  const w = await hourWindow(page);
  expect(w.hours).toBeGreaterThanOrEqual(4);
  expect(w.hours).toBeLessThanOrEqual(10);
  expect(w.hour).toBeGreaterThanOrEqual(24);
  if (w.hours < 10) expect(w.hour * (w.hours + 1)).toBeGreaterThan(await page.locator('.grid').evaluate((g) => g.clientHeight));
  expect(await layoutProblems(page)).toEqual([]);
});

// AC-24 (R-3b), review of PR 498: a shorter window on today still holds the current time, late
// and early in the day, in Week and Day.
for (const [name, time, hour] of [['late', '2026-11-27T23:30:00+01:00', 23.5], ['early', '2026-11-27T01:00:00+01:00', 1]]) {
  test(`calendar-hour-window-short-${name}`, async ({ page }) => {
    // Wait for the columns: at 01:00 the window holds no event.
    await openWeekAt(page, time, { width: 720, height: 480 }, '.grid .column');
    await expect(page.locator('#calendar-range')).toHaveText('23 – 29 November 2026');
    const w = await hourWindow(page);
    expect(w.hours).toBeLessThan(10);
    expect(w.start).toBeLessThanOrEqual(Math.floor(hour));
    expect(w.start + w.hours).toBeGreaterThan(hour);
    await expect(page.locator('.column[data-day="2026-11-27"] .now')).toBeVisible();
    expect(await nowAt(page)).toBeCloseTo(hour, 2);
    await page.keyboard.press('d');
    await expect(page.locator('.column')).toHaveCount(1);
    // The day's own answer, not the blank day shown until it comes (#499).
    await expect(page.locator('#calendar-range')).toHaveText('Friday 27 November 2026');
    await expect(page.locator('.now')).toBeVisible();
    await expect.poll(() => nowAt(page)).toBeCloseTo(hour, 2);
  });
}

// AC-2 (UI), AC-4 (UI): seven day heads with today marked; each day's all-day events and
// untimed tasks in its own strip, up to four rows; timed events and task chips in their day's
// column at their time, overlaps side by side, account words; the now line in today's column
// only; the hour window of R-3a; one cache read for the whole week.
test('calendar-week', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = overrides;
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('#calendar-range')).toHaveText('23 – 29 November 2026');
  expect(await calendarCalls(page)).toEqual([{ from: '2026-11-23', to: '2026-11-30', fetch: false }]);
  await expect(page.locator('#calendar-view input:checked')).toHaveValue('week');
  // Day heads, Monday first; today's date marked.
  await expect(page.locator('.week .head .weekday')).toHaveText(['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']);
  await expect(page.locator('.week .head .date')).toHaveText(['23', '24', '25', '26', '27', '28', '29']);
  await expect(page.locator('.week .head .date.today')).toHaveText(['27']);
  // The strip: each day's all-day events, then its tasks without a due time.
  const cell = (day) => page.locator(`.cells .cell[data-day="${day}"]`);
  const tasks = (day) => page.locator(`.cells [data-sel^="${day}/task/"]`);
  await expect(page.locator('.cells .allday .title')).toHaveText(['Trip to Lisbon', 'Offsite planning']);
  await expect(tasks('2026-11-27').locator('.title')).toHaveText(['Book the dentist', 'Renew the parking permit']);
  await expect(tasks('2026-11-23').locator('.title')).toHaveText(['Pay the electricity bill']);
  expect(await stripDrawn(page)).toEqual([
    ['2026-11-23/task/21', 0, 0, 0],
    ['2026-11-24/task/22', 1, 1, 0],
    ['2026-11-24/task/23', 1, 1, 1],
    ['2026-11-24/task/24', 1, 1, 2],
    ['2026-11-25/google:personal/trip', 2, 4, 0],
    ['2026-11-27/google:work/2026-11-27-off', 4, 4, 1],
    ['2026-11-27/task/11', 4, 4, 2],
    ['2026-11-27/task/12', 4, 4, 3],
  ]);
  // Five tasks on Tuesday: three rows and "+2 more" (four rows in all).
  await expect(tasks('2026-11-24')).toHaveCount(3);
  await expect(page.locator('.cells .more')).toHaveText(['+2 more']);
  // Seven columns of the hour grid; each item in its own day.
  const column = (day) => page.locator(`.column[data-day="${day}"]`);
  await expect(page.locator('.column')).toHaveCount(7);
  // The hour window at 09:30 is 06:00 to 16:00 (R-3a): Friday's night deploy is counted above
  // it and the 16:00 task below (R-3d).
  const w = await hourWindow(page);
  expect(w).toMatchObject({ start: 6, hours: 10 });
  await expect(column('2026-11-27').locator('.block .title')).toHaveText(['Stand-up', 'Team call', 'Design review', 'Lunch with Sam']);
  await expect(page.locator('.edge.earlier .note[data-day="2026-11-27"]')).toHaveText('1 earlier');
  await expect(page.locator('.edge.later .note[data-day="2026-11-27"]')).toHaveText('1 later');
  await expect(column('2026-11-24').locator('.block .title')).toHaveText(['Stand-up', 'Sprint planning']);
  await expect(column('2026-11-28').locator('.block .title')).toHaveText(['Long run']);
  await expect(column('2026-11-29').locator('.block, .chip')).toHaveCount(0);
  // At its time and length: Sprint planning, 10:00–11:30, is 4 hours below 06:00 and 1.5 hours tall.
  const plan = column('2026-11-24').locator('.block', { hasText: 'Sprint planning' });
  const [planTop, planHeight] = await plan.evaluate((el) => [parseFloat(el.style.top), parseFloat(el.style.height)]);
  expect(planTop / w.hour).toBeCloseTo(4, 3);
  expect(planHeight / w.hour).toBeCloseTo(1.5, 3);
  // Overlapping events share Friday's column side by side.
  const call = await page.locator('[data-key="google:work/2026-11-27-call"]').boundingBox();
  const review = await page.locator('[data-key="google:work/2026-11-27-review"]').boundingBox();
  expect(review.x).toBeGreaterThan(call.x + call.width - 2);
  expect(Math.abs(review.y - call.y - w.hour / 2)).toBeLessThan(2);
  // Two accounts: the account word on the block, never colour alone (R-6).
  await expect(page.locator('[data-key="google:personal/2026-11-27-lunch"] .account')).toHaveText(/personal$/);
  // Heads, strip cells and columns line up.
  for (const day of ['2026-11-23', '2026-11-27', '2026-11-29']) {
    const head = await page.locator(`.week .head[data-day="${day}"]`).boundingBox();
    const box = await column(day).boundingBox();
    const strip = await cell(day).boundingBox();
    expect(Math.abs(head.x - box.x)).toBeLessThan(2);
    expect(Math.abs(head.width - box.width)).toBeLessThan(2);
    expect(Math.abs(strip.x - box.x)).toBeLessThan(2);
  }
  // The now line at 09:30 in today's column, and in no other (R-5).
  await expect(page.locator('.now')).toHaveCount(1);
  await expect(column('2026-11-27').locator('.now')).toHaveCount(1);
  expect(await nowAt(page)).toBeCloseTo(9.5, 2);
  await expect(page.locator('[data-key="google:work/2026-11-27-standup"]')).toHaveClass(/past/);
  await expect(page).toHaveScreenshot('calendar-week.png');
  expect(await layoutProblems(page)).toEqual([]);
  // "+2 more" opens that day in Day view.
  await page.locator('.cells .more').click();
  await expect(page.locator('#calendar-range')).toHaveText('Tuesday 24 November 2026');
  await expect(page.locator('.column')).toHaveCount(1);
});

// The alpha of a computed CSS colour in the forms WebKit gives (`rgb()`, `rgba()`, and
// `color(srgb r g b [/ a])` for a `color-mix`), from 0 to 1; null for any other form, so a test
// that reads it fails on a colour it cannot judge rather than passing it (#1171).
function alphaOf(css) {
  const n = String.raw`(-?[\d.]+(?:[eE][-+]?\d+)?)`;
  const rgb = new RegExp(String.raw`^rgba?\(\s*${n},\s*${n},\s*${n}\s*(?:,\s*${n}\s*)?\)$`).exec(css);
  if (rgb) return rgb[4] === undefined ? 1 : Number(rgb[4]);
  const srgb = new RegExp(String.raw`^color\(srgb\s+${n}\s+${n}\s+${n}\s*(?:/\s*${n}\s*)?\)$`).exec(css);
  if (srgb) return srgb[4] === undefined ? 1 : Number(srgb[4]);
  return null;
}

// #1130: each event block paints one opaque colour, never a tint layered over a background colour:
// WebKit sometimes painted the colour over the tint, and the blocks showed no tint at all.
// #1171: the colour is judged from the computed style itself. A 1-pixel canvas read back
// 0,0,0,0 on the Look runner for blocks whose computed colour was opaque.
test('calendar-blocks-paint-one-colour', async ({ page }) => {
  // The judge itself: an opaque colour reads 1, a tint its alpha, and an unknown form null.
  expect(['rgb(1, 2, 3)', 'rgba(1, 2, 3, 0.5)', 'rgba(0, 0, 0, 0)', 'color(srgb 0.1 2e-7 0.3)', 'color(srgb 0.1 0.2 0.3 / 0.4)', 'rgb(1 2 3 / 0.5)', 'color(display-p3 0.1 0.2 0.3)'].map(alphaOf))
    .toEqual([1, 0.5, 0, 1, 0.4, null, null]);
  await page.addInitScript((overrides) => {
    window.__mockOverrides = overrides;
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('.block')).not.toHaveCount(0);
  await page.locator('.block').first().click();
  await expect(page.locator('.block.on')).toHaveCount(1);
  const paints = await page.locator('.block').evaluateAll((blocks) =>
    blocks.map((el) => {
      const s = getComputedStyle(el);
      return { label: el.getAttribute('aria-label'), color: s.backgroundColor, image: s.backgroundImage };
    }),
  );
  for (const { label, color, image } of paints) {
    expect({ image, alpha: alphaOf(color) }, `${label}: ${color}`).toEqual({ image: 'none', alpha: 1 });
  }
});

// AC-2: with one account connected, Rust sends no account word, and the week shows none.
test('calendar-week-one-account', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = {
      ...overrides,
      calendar_range: (args) => {
        const range = window.__fixtureCalendar(args);
        for (const d of range.days) {
          for (const e of d.all_day) Object.assign(e, { account: null, colour: 0 });
          for (const t of d.timed) if (t.event) Object.assign(t.event, { account: null, colour: 0 });
        }
        return range;
      },
    };
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('.column')).toHaveCount(7);
  await expect(page.locator('.block')).not.toHaveCount(0);
  await expect(page.locator('.block .account, .allday .account')).toHaveCount(0);
  await expect(page).toHaveScreenshot('calendar-look-one-account.png');
});

// #1363: the calendar's look. Contrast is judged from the computed colours, on what is behind them.
const contrastOf = (locator) =>
  locator.evaluateAll((all) => {
    const parse = (css) => {
      const n = css.match(/-?[\d.]+(?:e[-+]?\d+)?/gi).map(Number);
      const c = css.startsWith('color(srgb') ? n.slice(0, 3).map((v) => v * 255) : n.slice(0, 3);
      return { c, a: n[3] ?? 1 };
    };
    const over = (top, under) => ({ c: top.c.map((v, i) => v * top.a + under.c[i] * (1 - top.a)), a: 1 });
    const behind = (el) => {
      const layers = [];
      for (let at = el; at; at = at.parentElement) {
        const bg = parse(getComputedStyle(at).backgroundColor);
        if (bg.a > 0) layers.push(bg);
        if (bg.a === 1) break;
      }
      return layers.reverse().reduce((under, top) => over(top, under), { c: [255, 255, 255], a: 1 });
    };
    const lum = ({ c }) => {
      const [r, g, b] = c.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    return all.map((el) => {
      const bg = behind(el);
      const [hi, lo] = [lum(over(parse(getComputedStyle(el).color), bg)), lum(bg)].sort((a, b) => b - a);
      return { text: el.textContent.trim(), ratio: (hi + 0.05) / (lo + 0.05) };
    });
  });
const colourOf = (locator) => locator.evaluate((el) => getComputedStyle(el).backgroundColor);

// #1363 AC-1, AC-2, AC-3, AC-5: every event is a solid block of its account's colour, or a pale tint
// when it is past today; each word on it reaches 4.5:1, also when it is selected and in Join.
for (const view of ['week', 'day']) {
  test(`calendar-look-contrast-${view}`, async ({ page }) => {
    await page.addInitScript((overrides) => {
      window.__mockOverrides = overrides;
    }, view === 'week' ? withWeek(withCalendar) : { home_sections: withCalendar });
    await open(page, 'home.html#calendar', { width: 1100, height: 800 });
    await expect(page.locator('.block')).not.toHaveCount(0);
    const words = page.locator('.event :is(.title, .meta, .account, .join)');
    await expect(words).not.toHaveCount(0);
    for (const { text, ratio } of await contrastOf(words)) expect(ratio, text).toBeGreaterThanOrEqual(4.5);
    if (view === 'day') {
      // Join stays readable under the pointer, on a pale block too, and its focus ring has the
      // colour of the block's words: the page's violet ring is lost on a violet block.
      for (const join of await page.locator('.block .join').all()) {
        for (const past of [false, true]) {
          await join.evaluate((el, past) => el.closest('.block').classList.toggle('past', past), past);
          await join.hover();
          for (const { text, ratio } of await contrastOf(join)) expect(ratio, `${text}, past ${past}`).toBeGreaterThanOrEqual(4.5);
          await page.keyboard.press('Shift');
          await join.focus();
          expect(await join.evaluate((el) => el.matches(':focus-visible'))).toBe(true);
          const [ring, ink] = await join.evaluate((el) => [getComputedStyle(el).outlineColor, getComputedStyle(el.closest('.block')).color]);
          expect(ring, `focus ring, past ${past}`).toBe(ink);
        }
      }
      return;
    }
    const violet = page.locator('[data-key="google:work/2026-11-27-call"]');
    const blue = page.locator('[data-key="google:personal/2026-11-27-lunch"]');
    expect(await colourOf(violet)).not.toBe(await colourOf(blue));
    // The strip's bars have the blocks' colours.
    expect(await colourOf(page.locator('.allday', { hasText: 'Offsite planning' }))).toBe(await colourOf(violet));
    expect(await colourOf(page.locator('.allday', { hasText: 'Trip to Lisbon' }).first())).toBe(await colourOf(blue));
    // Past today is pale; the same event yesterday is not (R-5).
    const standup = (day) => page.locator(`[data-key="google:work/${day}-standup"]`);
    expect(await colourOf(standup('2026-11-27'))).not.toBe(await colourOf(violet));
    expect(await colourOf(standup('2026-11-26'))).toBe(await colourOf(violet));
    // The second account's pale block is readable too.
    await blue.evaluate((el) => el.classList.add('past'));
    for (const { text, ratio } of await contrastOf(blue.locator('.title, .meta'))) expect(ratio, `${text}, past`).toBeGreaterThanOrEqual(4.5);
    // Selected: a ring of its own inside the block, on solid and on pale.
    for (const block of [violet, standup('2026-11-27')]) {
      const before = await block.evaluate((el) => getComputedStyle(el).boxShadow);
      await block.click();
      await page.keyboard.press('Escape');
      await expect(block).toHaveClass(/on/);
      const after = await block.evaluate((el) => getComputedStyle(el).boxShadow);
      expect(before).toBe('none');
      expect(after).toContain('inset');
      for (const { text, ratio } of await contrastOf(block.locator('.title, .meta'))) expect(ratio, text).toBeGreaterThanOrEqual(4.5);
    }
  });
}

// #1363 AC-4: the title gets the width. In a tall block it wraps, and the time stays under it; in a
// short one it is alone unless the start time fits beside it.
const LONG = 'Revisión del presupuesto y planificación del próximo trimestre';
test('calendar-look-titles', async ({ page }) => {
  await page.addInitScript(
    ([overrides, long]) => {
      const calendar_range = (args) => {
        const range = window.__fixtureCalendar(args);
        for (const d of range.days) {
          for (const e of d.all_day) if (e.title === 'Offsite planning') e.title = 'Jornada de planificación fuera de la oficina';
          for (const { event } of d.timed) {
            if (event?.title === 'Sprint planning') event.title = long;
            if (event?.title === 'Stand-up' && d.weekday === 'Wednesday') event.title = 'Reunión diaria del equipo de plataforma';
            if (event?.title === 'Stand-up' && d.weekday === 'Thursday') event.title = 'Sync';
          }
        }
        return range;
      };
      window.__mockOverrides = { ...overrides, calendar_range };
    },
    [withWeek(withCalendar), LONG],
  );
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  const tall = page.locator('.block', { hasText: LONG });
  const box = (l) => l.evaluate((el) => el.getBoundingClientRect().toJSON());
  const lines = await tall.locator('.title').evaluate((el) => Math.round(el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight)));
  expect(lines).toBeGreaterThan(1);
  const [block, meta] = [await box(tall), await box(tall.locator('.meta').last())];
  expect(meta.bottom).toBeLessThanOrEqual(block.bottom);
  // A short block: a long title takes the whole line, and the time is not half drawn beside it.
  const shown = (day) =>
    page.locator(`[data-key="google:work/${day}-standup"]`).evaluate((el) => {
      const text = el.querySelector('.text').getBoundingClientRect();
      const inside = (r) => r.top < text.bottom - 1 && r.right <= text.right + 1;
      return { titleWidth: el.querySelector('.title').getBoundingClientRect().width / text.width, time: inside(el.querySelector('.time').getBoundingClientRect()) };
    });
  const long = await shown('2026-11-25');
  expect(long.time).toBe(false);
  expect(long.titleWidth).toBeGreaterThan(0.95);
  expect((await shown('2026-11-26')).time).toBe(true);
  await expect(page).toHaveScreenshot('calendar-look-titles.png');
  expect(await layoutProblems(page)).toEqual([]);
});

// #1363 AC-4: whatever a block's height and width, its time and its account are drawn whole or not
// at all: a time cut through a digit reads as another time. Events of 45 minutes, two and three at
// once, and one with room for its start in the smallest window, whose hours end at 14:00. An account
// on a line of its own may end in "…". The bars of Week's strip follow the same rule.
for (const view of ['week', 'day']) {
  test(`calendar-look-whole-words-${view}`, async ({ page }) => {
    await page.addInitScript((overrides) => {
      const calendar_range = (args) => {
        const range = window.__fixtureCalendar(args);
        for (const d of range.days) {
          const like = d.timed.find((t) => t.event);
          if (!like) continue;
          const at = (id, start, minutes, column, columns) => {
            const hhmm = (m) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
            const event = { ...like.event, key: `google:personal/${d.day}-${id}`, title: id, account: 'personal', colour: 1, time: `${hhmm(start)}–${hhmm(start + minutes)}` };
            return { ...like, event, start, end: start + minutes, column, columns, past: false };
          };
          d.timed = [at('Review', 510, 45, 0, 1), at('Plan', 570, 60, 0, 2), at('Call', 570, 60, 1, 2), at('One', 630, 90, 0, 3), at('Two', 630, 90, 1, 3), at('Three', 630, 90, 2, 3), at('Workshop', 720, 120, 0, 1)];
        }
        return range;
      };
      window.__mockOverrides = { ...overrides, calendar_range };
    }, view === 'week' ? withWeek(withCalendar) : { home_sections: withCalendar });
    for (const [width, height] of [[1100, 800], [900, 600], [720, 480]]) {
      await open(page, 'home.html#calendar', { width, height });
      await expect(page.locator('.block', { hasText: 'Review' })).not.toHaveCount(0);
      const { cut, whole } = await page.locator('.block :is(.time, .end, .account), .week .allday .account').evaluateAll((parts) => {
        const cut = [];
        let whole = 0;
        for (const el of parts) {
          const r = el.getBoundingClientRect();
          let c = { left: -1e9, top: -1e9, right: 1e9, bottom: 1e9 };
          for (let a = el.parentElement; !a.matches('.frame'); a = a.parentElement) {
            if (getComputedStyle(a).overflow === 'visible') continue;
            const b = a.getBoundingClientRect();
            c = { left: Math.max(c.left, b.left), top: Math.max(c.top, b.top), right: Math.min(c.right, b.right), bottom: Math.min(c.bottom, b.bottom) };
          }
          if (r.top >= c.bottom - 1) continue;
          if (r.left >= c.left - 1 && r.right <= c.right + 1 && r.bottom <= c.bottom + 1) whole++;
          else cut.push(`${el.closest('.event').querySelector('.title').textContent}: ${el.textContent}`);
        }
        return { cut, whole };
      });
      expect(cut, `at ${width}`).toEqual([]);
      expect(whole, `at ${width}`).toBeGreaterThan(0);
      expect((await wordFaults(page)).sliced, `at ${width}`).toEqual([]);
    }
  });
}

// #1363 AC-4: the window ends at 24:00 and no scroll goes past it, so what is late in the evening
// keeps its words and a task its circle there, even where the edge cuts them.
for (const view of ['week', 'day']) {
  test(`calendar-look-late-${view}`, async ({ page }) => {
    await page.addInitScript((overrides) => {
      const calendar_range = (args) => {
        const range = window.__fixtureCalendar(args);
        const like = window.__fixtureCalendar({ from: '2026-11-23', to: '2026-11-30' }).days.flatMap((d) => d.timed).find((t) => t.event);
        // An event and a task at each time: side by side in Day, each on a day of its own in Week.
        const day = range.days.length === 1;
        for (const d of range.days) d.timed = [];
        [1410, 1425].forEach((start, i) => {
          const add = (n, item) => range.days[day ? 0 : 2 * i + n].timed.push({ ...item, start, column: day ? 2 * i + n : 0, columns: day ? 4 : 1, past: false });
          add(0, { ...like, event: { ...like.event, key: `google:work/late-${start}`, title: 'Call' }, end: 1440 });
          add(1, { event: null, task: { id: start, title: 'Send', marks: [], reply: false }, end: start + 30 });
        });
        return range;
      };
      window.__mockOverrides = { ...overrides, calendar_range };
    }, view === 'week' ? withWeek(withCalendar) : { home_sections: withCalendar });
    for (const [width, height] of [[1100, 800], [900, 600], [720, 480]]) {
      await open(page, 'home.html#calendar', { width, height });
      await page.locator('.edge.later .note button').first().click();
      const later = page.getByRole('button', { name: 'Later hours' });
      while (await later.isEnabled()) await later.click();
      const titles = page.locator(':is(.block, .chip) .title');
      await expect(titles).toHaveCount(4);
      for (const title of await titles.all()) await expect(title).toBeVisible();
      for (const check of await page.locator('.chip .check').all()) await expect(check).toBeVisible();
    }
  });
}

// #1363 AC-6 to AC-9: the header is one line down to Home's own width, with the range on a second
// line in the smallest window; the hours start higher; today's circle and the now line's dot.
test('calendar-look-header', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = { ...overrides, calendar_range: (args) => ({ ...window.__fixtureCalendar(args), freshness: 'Calendar may be out of date' }) };
  }, withWeek(withCalendar));
  const middle = (selector) => page.locator(selector).evaluate((el) => { const r = el.getBoundingClientRect(); return (r.top + r.bottom) / 2; });
  await page.clock.install({ time: new Date('2026-12-02T09:30:00+01:00') });
  await page.goto('home.html#calendar');
  for (const [width, height, one] of [[1100, 800, true], [900, 600, true], [850, 600, false], [720, 480, false]]) {
    await page.setViewportSize({ width, height });
    await expect(page.locator('#calendar-range')).toHaveText('30 November – 6 December 2026');
    await expect(page.locator('#calendar-status')).toContainText('Calendar may be out of date');
    const row = await middle('#page-calendar h1');
    for (const s of ['#calendar-today', '#calendar-view']) expect(Math.abs((await middle(s)) - row), `${s} at ${width}`).toBeLessThan(4);
    // The title keeps the place it has on the other pages.
    const top = (selector) => page.locator(selector).evaluate((el) => el.getBoundingClientRect().top);
    expect(await top('#page-calendar h1'), `title at ${width}`).toBe(await top('#page-calendar'));
    const lead = await middle('#page-calendar .lead');
    if (one) expect(Math.abs(lead - row), `range at ${width}`).toBeLessThan(6);
    else expect(lead).toBeGreaterThan(row + 16);
    // Inside the page.
    const right = (selector) => page.locator(selector).evaluate((el) => el.getBoundingClientRect().right);
    for (const s of ['#calendar-range', '#calendar-status', '#calendar-view']) expect(await right(s), `${s} at ${width}`).toBeLessThanOrEqual((await right('#page-calendar')) + 1);
    expect(await layoutProblems(page)).toEqual([]);
  }
});
test('calendar-look-hours-start-higher', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = overrides;
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  const [header, heads] = await page.evaluate(() => ['#page-calendar header', '.week .heads'].map((s) => document.querySelector(s).getBoundingClientRect().height));
  expect(header).toBeLessThanOrEqual(40);
  expect(heads).toBeLessThanOrEqual(60);
  // One line between the strip and the hours, not two: the ↑ row's own.
  expect(await page.locator('.frame .top').evaluate((el) => getComputedStyle(el).borderBottomWidth)).toBe('0px');
  expect(await page.locator('.edge.earlier').evaluate((el) => el.getBoundingClientRect().height)).toBe(20);
  const today = page.locator('.week .date.today');
  expect(await today.evaluate((el) => { const s = getComputedStyle(el); return [el.offsetWidth, el.offsetHeight, s.fontSize, s.fontWeight]; })).toEqual([36, 36, '22px', '400']);
  for (const { text, ratio } of await contrastOf(today)) expect(ratio, text).toBeGreaterThanOrEqual(4.5);
  // The dot is whole: inside the column that clips it.
  const [dot, column] = await page.evaluate(() => ['.now i', '.column[data-day="2026-11-27"]'].map((s) => document.querySelector(s).getBoundingClientRect().left));
  expect(dot).toBeGreaterThanOrEqual(column);
});

// #1363 AC-4: what is drawn of the words, on whatever page is open. `sliced`: a title cut through its
// letters by the hours' edge. `missing`: one left out where it fits. `dots`: a title too narrow for its first letter and the whole "…".
// `broken`: a title of one line that ends at a word with room left. `more`: a "+N more" of two lines.
const wordFaults = (page) =>
  page.evaluate(() => {
    const faults = { missing: [], sliced: [], dots: [], broken: [], more: [] };
    const grid = document.querySelector('.frame .grid').getBoundingClientRect();
    const width = (el, text) => {
      const probe = document.createElement('span');
      probe.textContent = text;
      probe.style.cssText = 'position:absolute;white-space:pre';
      probe.style.font = getComputedStyle(el).font;
      document.body.append(probe);
      const w = probe.getBoundingClientRect().width;
      probe.remove();
      return w;
    };
    for (const el of document.querySelectorAll('#page-calendar :is(.block, .chip, .allday, .todo) .title')) {
      const [r, style, text] = [el.getBoundingClientRect(), getComputedStyle(el), el.textContent];
      if (style.visibility === 'hidden') {
        // Left out only where less than its line shows.
        if (el.closest('.block, .chip').getBoundingClientRect().height >= parseFloat(style.lineHeight) + 2) faults.missing.push(text);
        continue;
      }
      if (el.closest('.grid') && (r.top < grid.top - 0.5 || r.bottom > grid.bottom + 0.5)) faults.sliced.push(text);
      if (r.width + 0.5 < Math.min(width(el, text), width(el, `${text[0]}…`))) faults.dots.push(`${text}: ${r.width}`);
      // Only `nowrap` cuts a single line at the letter; a clamped one goes back to the word.
      const lines = Math.round(r.height / parseFloat(style.lineHeight));
      if (lines === 1 && style.whiteSpace !== 'nowrap' && width(el, text) > r.width) faults.broken.push(text);
    }
    for (const el of document.querySelectorAll('.week .more')) if (el.getBoundingClientRect().height > 20) faults.more.push(el.textContent);
    return faults;
  });
const NO_FAULTS = { missing: [], sliced: [], dots: [], broken: [], more: [] };

// #1363: the images for the design pass that no other test takes: a selected event, one account,
// and the other two window sizes.
for (const [name, size, view, act] of [
  ['week-selected', [1100, 800], 'week', async (page) => { await page.locator('[data-key="google:personal/2026-11-27-lunch"]').click(); await page.keyboard.press('Escape'); }],
  ['week-900', [900, 600], 'week'],
  ['week-720', [720, 480], 'week'],
  ['day-900', [900, 600], 'day'],
  ['day-720', [720, 480], 'day'],
]) {
  test(`calendar-look-${name}`, async ({ page }) => {
    await page.addInitScript((overrides) => {
      window.__mockOverrides = overrides;
    }, view === 'week' ? withWeek(withCalendar) : { home_sections: withCalendar });
    await open(page, 'home.html#calendar', { width: size[0], height: size[1] });
    await expect(page.locator('.block')).not.toHaveCount(0);
    await act?.(page);
    expect(await wordFaults(page)).toEqual(NO_FAULTS);
    // A task's title can always be read, however narrow its chip.
    for (const chip of await page.locator('.chip, .week .todo').all()) expect(await chip.getAttribute('title')).toContain((await chip.locator('.title').textContent()) || '?');
    await expect(page).toHaveScreenshot(`calendar-look-${name}.png`);
    expect(await layoutProblems(page)).toEqual([]);
  });
}

// AC-4 (R-5, R-22): at 11:20 on Tuesday, Week draws the line in Tuesday's column only, at
// 11:20; it moves once a minute and not while the page is hidden. D shows Tuesday with the
// line; → to Wednesday shows none.
test('calendar-week-now-line', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = {
      ...overrides,
      calendar_range: (args) => {
        const range = window.__fixtureCalendar(args);
        for (const d of range.days) {
          d.today = d.day === '2026-11-24';
          d.now = d.today ? 680 : null;
        }
        return range;
      },
    };
  }, withWeek(withCalendar));
  await page.clock.install({ time: new Date('2026-11-24T11:20:00+01:00') });
  await page.setViewportSize({ width: 1100, height: 800 });
  await page.goto('home.html#calendar');
  await expect(page.locator('#calendar-range')).toHaveText('23 – 29 November 2026');
  await expect(page.locator('.now')).toHaveCount(1);
  await expect(page.locator('.column[data-day="2026-11-24"] .now')).toHaveCount(1);
  await expect(page.locator('.week .head .date.today')).toHaveText(['24']);
  const top = () => nowAt(page);
  expect(await top()).toBeCloseTo(11 + 20 / 60, 3);
  await page.clock.runFor(60_000);
  expect(await top()).toBeCloseTo(11 + 21 / 60, 3);
  await page.evaluate(() => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await page.clock.runFor(180_000);
  expect(await top()).toBeCloseTo(11 + 21 / 60, 3);
  await page.evaluate(() => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'visible' });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await page.keyboard.press('d');
  await expect(page.locator('#calendar-range')).toHaveText('Tuesday 24 November 2026');
  await expect(page.locator('.column[data-day="2026-11-24"] .now')).toHaveCount(1);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('#calendar-range')).toHaveText('Wednesday 25 November 2026');
  await expect(page.locator('.now')).toHaveCount(0);
});

// AC-9 (R-2, R-11, R-22a): every action from the keyboard alone: D and W switch and are
// remembered in Rust; ← → J K move a week; T today; ↑ ↓ walk the range; Space details; ⌘↵ marks a
// task done; ⌘K lists the item's actions with their keys; ⌘R updates; a day head opens that day.
test('calendar-week-keys', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = overrides;
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  const invokes = (cmd) => page.evaluate((cmd) => window.__mockInvokes.filter((c) => c.cmd === cmd).map((c) => c.args), cmd);
  const range = page.locator('#calendar-range');
  await expect(range).toHaveText('23 – 29 November 2026');
  await page.keyboard.press('ArrowRight');
  await expect(range).toHaveText('30 November – 6 December 2026');
  await page.keyboard.press('j');
  await expect(range).toHaveText('23 – 29 November 2026');
  await page.keyboard.press('k');
  await expect(range).toHaveText('30 November – 6 December 2026');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  await expect(range).toHaveText('16 – 22 November 2026');
  await page.keyboard.press('t');
  await expect(range).toHaveText('23 – 29 November 2026');
  const weeks = (await calendarCalls(page)).filter((a) => !a.fetch).map((a) => a.from);
  expect(weeks).toEqual(['2026-11-23', '2026-11-30', '2026-11-23', '2026-11-30', '2026-11-23', '2026-11-16', '2026-11-23']);
  // D and W switch the view, each remembered on the Rust side.
  await page.keyboard.press('d');
  await expect(range).toHaveText('Friday 27 November 2026');
  await expect(page.locator('.column')).toHaveCount(1);
  await expect(page.locator('#calendar-view input:checked')).toHaveValue('day');
  await page.keyboard.press('w');
  await expect(range).toHaveText('23 – 29 November 2026');
  await expect(page.locator('.column')).toHaveCount(7);
  expect(await invokes('calendar_view_set')).toEqual([{ view: 'day' }, { view: 'week' }]);
  // ↓ walks Monday first, in the order shown: its strip task, Stand-up, the task chip at 12:00.
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('[data-key="task/21"] .task')).toHaveClass(/sel/);
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('[data-key="google:work/2026-11-23-standup"]')).toHaveClass(/on/);
  await expect(page.locator('[data-key="task/21"] .task')).not.toHaveClass(/sel/);
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('[data-key="task/27"]')).toHaveClass(/on/);
  // ⌘K lists the task's actions with their keys; ⌘↵ marks it done.
  await page.keyboard.press('Meta+k');
  await expect(page.locator('.menu [role="menuitem"]')).toHaveText(['Done⌘↵']);
  await page.keyboard.press('Escape');
  await expect(page.locator('.menu')).toHaveCount(0);
  await page.keyboard.press('Meta+Enter');
  expect(await invokes('tasks_act')).toEqual([{ id: 27, action: 'done', value: null }]);
  // ↑ back to Stand-up; Space opens its details, Esc closes them.
  await page.keyboard.press('ArrowUp');
  await expect(page.locator('[data-key="google:work/2026-11-23-standup"]')).toHaveClass(/on/);
  await page.keyboard.press(' ');
  await expect(page.locator('.details')).toContainText('Stand-up');
  await page.keyboard.press('Escape');
  await expect(page.locator('.details')).toHaveCount(0);
  // ⌘K on an event: Details with Space; picking it opens them.
  await page.keyboard.press('Meta+k');
  await expect(page.locator('.menu [role="menuitem"]')).toHaveText(['DetailsSpace']);
  await page.keyboard.press('Enter');
  await expect(page.locator('.details')).toContainText('Stand-up');
  await page.keyboard.press('Escape');
  // ⌘R updates.
  await page.keyboard.press('Meta+r');
  await expect.poll(() => invokes('calendar_refresh').then((c) => c.length)).toBe(1);
  // ↵ on an event with a meeting link joins it (R-9): Team call, picked by click.
  await page.locator('[data-key="google:work/2026-11-27-call"]').click();
  await page.keyboard.press('Escape');
  await page.keyboard.press('Enter');
  expect((await invokes('calendar_open')).map((a) => a.key)).toEqual(['google:work/2026-11-27-call']);
  // ⌘K on a strip task opens beside it: ↑ from Team call passes Stand-up, the end of the night
  // deploy and Friday's two tasks.
  for (let i = 0; i < 4; i++) await page.keyboard.press('ArrowUp');
  await expect(page.locator('[data-key="task/11"] .task')).toHaveClass(/sel/);
  await page.keyboard.press('Meta+k');
  const near = await page.locator('[data-key="task/11"]').boundingBox();
  const menuBox = await page.locator('.menu').boundingBox();
  expect(Math.abs(menuBox.y - (near.y + near.height + 4))).toBeLessThan(2);
  // Space while the menu is open is the menu's, not the page's.
  await page.keyboard.press(' ');
  await expect(page.locator('.details')).toHaveCount(0);
  await page.keyboard.press('Escape');
  // A day head is reached by Tab (⌥Tab in WebKit, as for every button) and opens that day in Day
  // view (R-11).
  await page.locator('#calendar-today').focus();
  for (let i = 0; i < 12; i++) {
    if (await page.evaluate(() => document.activeElement?.dataset.day === '2026-11-24')) break;
    await page.keyboard.press('Alt+Tab');
  }
  await expect(page.locator('.week .head[data-day="2026-11-24"]')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(range).toHaveText('Tuesday 24 November 2026');
  expect((await invokes('calendar_view_set')).at(-1)).toEqual({ view: 'day' });
  // The segmented control switches too, by click.
  await page.locator('#calendar-view label', { hasText: 'Week' }).click();
  await expect(range).toHaveText('23 – 29 November 2026');
  // With the control focused (a click does not focus a radio in WebKit), the single-letter keys
  // still work...
  await page.locator('#calendar-view input[value="week"]').focus();
  await page.keyboard.press('j');
  await expect(range).toHaveText('16 – 22 November 2026');
  // ...and its arrows are its own: ← chooses Day, on the day the page is about (a week back).
  await page.keyboard.press('ArrowLeft');
  await expect(range).toHaveText('Tuesday 17 November 2026');
  await expect(page.locator('.column')).toHaveCount(1);
  expect(await layoutProblems(page)).toEqual([]);
});

// AC-9: D, W, T, J and K do nothing while a text field has focus.
test('calendar-week-keys-in-a-field', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = overrides;
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('#calendar-range')).toHaveText('23 – 29 November 2026');
  await page.evaluate(() => {
    const field = document.createElement('input');
    field.id = 'probe';
    document.querySelector('#page-calendar').append(field);
    field.focus();
  });
  for (const key of ['d', 'w', 't', 'j', 'k']) await page.keyboard.press(key);
  await expect(page.locator('#probe')).toHaveValue('dwtjk');
  await expect(page.locator('#calendar-range')).toHaveText('23 – 29 November 2026');
  expect(await calendarCalls(page)).toHaveLength(1);
  expect(await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'calendar_view_set').length)).toBe(0);
});

// R-15 (A2 follow-up): an answer for a fetch the user moved away from, even one for the same
// day shown again, must not clear the running fetch: a reload while the second fetch runs asks
// Google no third time.
test('calendar-stale-fetch-keeps-the-running-one', async ({ page }) => {
  await page.addInitScript((sections) => {
    let fetches = 0;
    window.__mockOverrides = {
      home_sections: sections,
      // The first fetch answers late and stale, as Rust marks it; the second runs long.
      calendar_range: (args) => {
        if (!args.fetch) return window.__fixtureCalendar(args);
        fetches += 1;
        const first = fetches === 1;
        return new Promise((done) =>
          setTimeout(() => done({ ...window.__fixtureCalendar(args), stale: first }), first ? 800 : 4000),
        );
      },
    };
  }, withCalendar);
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  for (let i = 0; i < 10; i++) await page.keyboard.press('ArrowRight');
  await expect(page.locator('#calendar-range')).toHaveText('Monday 7 December 2026');
  const fetched = () => calendarCalls(page).then((c) => c.filter((a) => a.fetch).length);
  await expect.poll(fetched).toBe(1);
  // Away and back: the first fetch is dropped, a second starts after 300 ms.
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowLeft');
  await expect.poll(fetched).toBe(2);
  // The first answers, stale, while the second runs; then a sync ends.
  await page.waitForTimeout(800);
  await page.evaluate(() => window.__mockEmit('home://refresh', 'calendar'));
  await page.waitForTimeout(600);
  expect(await fetched()).toBe(2);
});

// R-19 (review of PR 553): a sync that ends while a fetched range outside the cache is shown
// fetches it again, so Google's newer answer (an event added by voice, one changed in Google)
// replaces the one held, never the cache's older copy.
test('calendar-sync-end-refetches-the-shown-range', async ({ page }) => {
  await page.addInitScript((sections) => {
    let fetches = 0;
    window.__mockOverrides = {
      home_sections: sections,
      calendar_range: (args) => {
        if (!args.fetch) return window.__fixtureCalendar(args);
        fetches += 1;
        return { ...window.__fixtureCalendar(args), freshness: fetches === 1 ? 'Updated 09:12' : 'Updated 09:45' };
      },
    };
  }, withCalendar);
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  for (let i = 0; i < 10; i++) await page.keyboard.press('ArrowRight');
  await expect(page.locator('#calendar-range')).toHaveText('Monday 7 December 2026');
  const fetched = () => calendarCalls(page).then((c) => c.filter((a) => a.fetch).length);
  await expect.poll(fetched).toBe(1);
  await expect(page.locator('#calendar-status')).toContainText('Updated 09:12');
  await page.evaluate(() => window.__mockEmit('home://refresh', 'calendar'));
  await expect.poll(fetched).toBe(2);
  await expect(page.locator('#calendar-status')).toContainText('Updated 09:45');
  // A range inside the cache is read again from the cache alone.
  await page.keyboard.press('t');
  await expect(page.locator('#calendar-range')).toHaveText('Friday 27 November 2026');
  await page.evaluate(() => window.__mockEmit('home://refresh', 'calendar'));
  await page.waitForTimeout(600);
  expect(await fetched()).toBe(2);
});

// R-14, R-22: leaving Calendar before Rust has said which view to open starts nothing after:
// no read, no fetch, no timer. The view's answer is held until Calendar is gone, never for a fixed
// time: on the hosted Mac (approval run 50952405970) the leave came after a 1.5 s answer, and the
// week's cache read then was right, made while Calendar was still open.
test('calendar-quick-leave-starts-nothing', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = {
      home_sections: sections,
      calendar_view_get: () => new Promise((done) => { window.__answerView = done; }),
    };
  }, withCalendar);
  await page.clock.setFixedTime(new Date('2026-11-27T09:30:00+01:00'));
  await page.setViewportSize({ width: 1100, height: 800 });
  await page.goto('home.html#calendar');
  await expect(page.locator('#page-calendar')).toHaveCount(1);
  await expect.poll(() => page.evaluate(() => typeof window.__answerView)).toBe('function');
  await page.locator('nav a[data-id="history"]').click();
  await expect(page.locator('#page-calendar')).toHaveCount(0);
  await page.evaluate(() => window.__answerView('week'));
  // Longer than the wait before a fetch (300 ms), so a timer started now would have fired.
  await page.waitForTimeout(1000);
  expect(await calendarCalls(page)).toEqual([]);
});

// AC-6 (R-15) in Week: holding → across ten weeks fetches only the week stopped on, once,
// after 300 ms; until then it says "Loading…". The page's clock is the test's (issue 977): on a
// loaded runner real time could pass 300 ms between two presses, and the week shown then was
// fetched too (Look run 48825852611 fetched 11 January). `slow` presses with a pause after the
// seventh, as that runner did, and the answer must not change.
for (const slow of [false, true]) {
  test(`calendar-week-fetch-on-stop${slow ? '-slow-presses' : ''}`, async ({ page }) => {
    await page.addInitScript((overrides) => {
      window.__mockOverrides = {
        ...overrides,
        calendar_range: (args) =>
          args.fetch ? new Promise((done) => setTimeout(() => done(window.__fixtureCalendar(args)), 1000)) : window.__fixtureCalendar(args),
      };
    }, withWeek(withCalendar));
    await page.clock.install({ time: new Date('2026-11-27T09:30:00+01:00') });
    await page.setViewportSize({ width: 1100, height: 800 });
    await page.goto('home.html#calendar');
    await expect(page.locator('#calendar-range')).toHaveText('23 – 29 November 2026');
    // The clock stands still from here: only runFor moves it.
    await page.clock.pauseAt(new Date('2026-11-27T09:31:00+01:00'));
    for (let i = 0; i < 10; i++) {
      await page.keyboard.press('ArrowRight');
      if (slow && i === 6) await page.waitForTimeout(400);
    }
    await expect(page.locator('#calendar-range')).toHaveText('1 – 7 February 2027');
    await expect(page.locator('#calendar-status')).toContainText('Loading…');
    const fetches = async () => (await calendarCalls(page)).filter((a) => a.fetch);
    await page.clock.runFor(299);
    expect(await fetches()).toEqual([]);
    await page.clock.runFor(1);
    await expect.poll(fetches).toEqual([{ from: '2027-02-01', to: '2027-02-08', fetch: true }]);
    await page.clock.runFor(1000);
    await expect(page.locator('#calendar-status')).toContainText('Updated');
    expect(await fetches()).toHaveLength(1);
    // ⌘R refetches it once, and a second ⌘R while that runs asks for nothing more.
    await page.keyboard.press('Meta+r');
    await page.keyboard.press('Meta+r');
    await page.clock.runFor(1500);
    await expect.poll(async () => (await fetches()).length).toBe(2);
  });
}

// AC-9 (R-22a), #1378 AC-7 and AC-8: an all-day event over several days is one stop for ↓, on its
// first day; a timed one over midnight has one key in both days and is a stop in each. ↓ never
// jumps back to the first copy, and only the one reached is selected.
test('calendar-week-multi-day-events', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = overrides;
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  const reached = () =>
    page.evaluate(() => [...document.querySelectorAll('[data-sel]')].filter((el) => el.matches('.on') || el.querySelector('.sel')).map((el) => el.dataset.sel));
  await page.locator('[data-key="google:personal/trip"]').click();
  await page.keyboard.press('Escape');
  expect(await reached()).toEqual(['2026-11-25/google:personal/trip']);
  const walk = [];
  for (let i = 0; i < 12; i++) {
    await page.keyboard.press('ArrowDown');
    const now = await reached();
    expect(now).toHaveLength(1);
    walk.push(now[0]);
  }
  expect(new Set(walk).size).toBe(walk.length);
  expect(walk.slice(0, 7)).toEqual([
    '2026-11-25/google:work/2026-11-25-standup',
    '2026-11-26/google:work/2026-11-26-standup',
    '2026-11-26/google:work/2026-11-26-one',
    '2026-11-26/google:personal/2026-11-26-gym',
    '2026-11-26/google:work/deploy',
    '2026-11-27/google:work/2026-11-27-off',
    '2026-11-27/task/11',
  ]);
  expect(walk).toContain('2026-11-27/google:work/deploy');
  // ⌘K opens beside the copy reached, not the first one.
  while ((await reached())[0] !== '2026-11-27/google:work/deploy') await page.keyboard.press('ArrowUp');
  await page.keyboard.press('Meta+k');
  const copy = await page.locator('[data-sel="2026-11-27/google:work/deploy"]').boundingBox();
  const menuBox = await page.locator('.menu').boundingBox();
  expect(Math.abs(menuBox.x - Math.max(12, copy.x))).toBeLessThan(2);
});

// R-3, R-5: after midnight, and after a long hidden stretch, the minute tick reads the range
// again, so today's mark and the now line move to the new day; no new timer.
test('calendar-week-after-midnight', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = {
      ...overrides,
      calendar_range: (args) => {
        const range = window.__fixtureCalendar(args);
        const d = new Date();
        const today = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
        for (const day of range.days) day.today = day.day === today;
        return range;
      },
    };
  }, withWeek(withCalendar));
  await page.clock.install({ time: new Date('2026-11-27T23:59:10+01:00') });
  await page.setViewportSize({ width: 1100, height: 800 });
  await page.goto('home.html#calendar');
  await expect(page.locator('.week .head .date.today')).toHaveText(['27']);
  await page.clock.runFor(60_000);
  await expect(page.locator('.week .head .date.today')).toHaveText(['28']);
  await expect(page.locator('.column[data-day="2026-11-28"] .now')).toHaveCount(1);
  await page.evaluate(() => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  const reads = () => page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'calendar_range').length);
  const before = await reads();
  await page.clock.runFor(24 * 3600_000);
  expect(await reads()).toBe(before);
  await page.evaluate(() => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'visible' });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await expect(page.locator('.week .head .date.today')).toHaveText(['29']);
});

// While the next week's answer is on its way, the page never draws the week before under the
// new title: it shows the loading state until the right answer comes.
test('calendar-week-never-shows-the-week-before', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = {
      ...overrides,
      calendar_range: (args) =>
        args.from === '2026-11-30' ? new Promise((done) => setTimeout(() => done(window.__fixtureCalendar(args)), 1500)) : window.__fixtureCalendar(args),
    };
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('.week .head .date')).toHaveText(['23', '24', '25', '26', '27', '28', '29']);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('#calendar-status')).toContainText('Loading…');
  await expect(page.locator('.week .head .date').first()).not.toHaveText('23');
  await expect(page.locator('.week .head .date')).toHaveText(['30', '1', '2', '3', '4', '5', '6']);
});

// #499 (AC-12, R-16): a week step keeps the grid in place and redraws only what changed. Until
// the next week's first answer comes, its days show empty with "Loading…", never the week
// before and never a blank page; the frame and the day columns stay the same elements.
test('calendar-week-step-keeps-the-grid', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = {
      ...overrides,
      calendar_range: (args) =>
        args.from === '2026-11-30' && !args.fetch
          ? new Promise((done) => { window.__release = () => done(window.__fixtureCalendar(args)); })
          : window.__fixtureCalendar(args),
    };
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('.week .block').first()).toBeVisible();
  await page.evaluate(() => {
    document.querySelector('.week .frame').__kept = true;
    document.querySelector('.grid .column').__kept = true;
  });
  const kept = () => page.evaluate(() => [document.querySelector('.week .frame')?.__kept, document.querySelector('.grid .column')?.__kept]);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('.week .head .date')).toHaveText(['30', '1', '2', '3', '4', '5', '6']);
  await expect(page.locator('.grid .column').first()).toHaveAttribute('data-day', '2026-11-30');
  await expect(page.locator('.grid .loading')).toHaveCount(7);
  await expect(page.locator('.week .block')).toHaveCount(0);
  // Nor a bar of the week before under the new dates (#1378 AC-10).
  await expect(page.locator('.week .task, .week .allday, .week .more')).toHaveCount(0);
  await expect(page.locator('#calendar-status')).toContainText('Loading…');
  expect(await kept()).toEqual([true, true]);
  await page.evaluate(() => window.__release());
  await expect(page.locator('.week .block').first()).toBeVisible();
  await expect(page.locator('.grid .loading')).toHaveCount(0);
  expect(await kept()).toEqual([true, true]);
});

// Review of PR 524: Day view stays mounted through a step now, so a strip opened with "+N more"
// belongs to its day: the next day opens with its strip closed.
test('calendar-day-more-closes-on-step', async ({ page }) => {
  await page.addInitScript((sections) => {
    window.__mockOverrides = {
      home_sections: sections,
      calendar_range: (args) => {
        const answer = window.__fixtureCalendar(args);
        const sample = window.__fixtureCalendar({ from: '2026-11-27', to: '2026-11-28', fetch: false }).days[0].tasks[0];
        for (const d of answer.days) {
          for (let n = 0; n < 7; n++) d.tasks.push({ ...sample, id: 9000 + n, title: `Extra ${d.day} ${n}` });
        }
        return answer;
      },
    };
  }, withCalendar);
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('#calendar-range')).toHaveText('Friday 27 November 2026');
  await page.locator('.strip .more').click();
  await expect(page.locator('.strip.open')).toHaveCount(1);
  await expect(page.locator('.strip .more')).toHaveCount(0);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('#calendar-range')).toHaveText('Saturday 28 November 2026');
  await expect(page.locator('.strip')).toHaveCount(1);
  await expect(page.locator('.strip.open')).toHaveCount(0);
  await expect(page.locator('.strip .more')).toBeVisible();
});

// Review of PR 524 (R-16): a read that fails after a step shows the failure alone; the blank
// days it leaves are not "Loading…".
test('calendar-week-failed-read-is-not-loading', async ({ page }) => {
  await page.addInitScript((overrides) => {
    window.__mockOverrides = {
      ...overrides,
      calendar_range: (args) => {
        if (args.from === '2026-11-30') throw new Error('Could not read the calendar');
        return window.__fixtureCalendar(args);
      },
    };
  }, withWeek(withCalendar));
  await open(page, 'home.html#calendar', { width: 1100, height: 800 });
  await expect(page.locator('.week .block').first()).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('#page-calendar .error')).toContainText('Could not read the calendar');
  await expect(page.locator('.week .head .date')).toHaveText(['30', '1', '2', '3', '4', '5', '6']);
  await expect(page.locator('.grid .loading')).toHaveCount(0);
  await expect(page.locator('#calendar-status')).toHaveCount(0);
  await expect(page.locator('.week .block')).toHaveCount(0);
});

// Spec 232 slice B2 (AC-17, AC-19; R-26, R-33, R-35a, R-36): a Google account page offers
// "Default for events" and, for an account signed in before, "Sign in again to let Hyper add
// events" with Sign in; the setup sheet and Privacy say what Hyper may do with the calendar.
// Invented accounts only.
const EVENTS_NOTE =
  'HyperMe can read your calendar and add events to it. It adds an event only after you see it on a card and press Enter. It never changes, answers or deletes your events, and never invites anyone.';
function googleView() {
  const calendar = 'Calendar: read your events and add the ones you confirm';
  const page = {
    id: 'google:work', title: 'Google · work', state: 'Works · not synced yet', tone: 'ok', account: true, enabled: true,
    tools_verified: true, oauth: true, label: 'work', features: ['calendar', 'gmail'], requests: [`${calendar} · 31 requests today`],
    approvals: [], disconnect_note: null, tickets: false, default_repo: '', repos: [], destination_label: null,
    default_destination: '', destinations: [],
    default_events: { label: 'Default for events', on: true },
    sign_in_lines: [{ line: 'Sign in again to let Hyper add events', features: ['calendar', 'gmail'] }],
    sync_off: [],
    tools: [
      // As connector_settings.rs sends them: `read_allowed` always (a read tool may be set to read).
      { name: 'list_events', access: 'read', default: 'read', read_allowed: true },
      { name: 'create_event', access: 'ask', default: 'ask', read_allowed: false },
    ],
  };
  return {
    rows: [{ id: 'google:work', connector: 'google', title: 'Google · work', state: 'Works · not synced yet', tone: 'ok', link: '' }],
    setup: [], choices: [{ id: 'google', name: 'Google', note: 'Mail and calendar', ready: true }],
    pages: [page],
    sheets: [{
      connector: 'google', name: 'Google', client_saved: true, client_id: 'id', commands: [], device: false, discovered: false,
      features: [
        { id: 'calendar', label: calendar, on_by_default: true },
        { id: 'gmail', label: 'Mail: read your inbox', on_by_default: true },
      ],
      notes: [EVENTS_NOTE],
    }],
    privacy: {
      accounts: [{ title: 'Google · work', reads: [calendar, 'Mail: read your inbox'], approvals: 'Google may ask for your OK before HyperMe reads some of it.', notes: [EVENTS_NOTE] }],
      where_it_goes: 'Calendar and mail content leaves this Mac only for your own language model provider, under your key, and only when you ask: for a summary, a draft or an answer to your question.',
      kept: 'Events are kept from 1 day back to 7 days ahead.',
    },
    error: null,
  };
}
test('connector-google-events', async ({ page }) => {
  await page.addInitScript((view) => (window.__mockOverrides = { connectors_view: view }), googleView());
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('connectors/google:work'));
  const account = page.locator('#connectors');
  await expect(account.getByRole('heading', { name: 'Google · work' })).toBeVisible();
  const line = account.locator('.row[data-words^="sign in again add events"]');
  const switchRow = account.locator('.row[data-words^="default events"]');
  await expect(line).toContainText('Sign in again to let Hyper add events');
  await expect(line.getByRole('button', { name: 'Sign in' })).toBeVisible();
  await expect(switchRow.getByLabel('Default for events')).toBeChecked();
  await expect(page).toHaveScreenshot('connector-google-events.png');
  await switchRow.getByLabel('Default for events').uncheck();
  const saved = await page.evaluate(() => window.__mockInvokes.filter((c) => c.cmd === 'connectors_set_default_events').map((c) => c.args));
  expect(saved).toEqual([{ account: 'google:work', on: false }]);
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

// Spec 922 R-22 (AC-16): the question before Disconnect says that the chats about the account's mail
// or calendar go too; cancelled, nothing is disconnected.
test('connector-disconnect-says-chats-go', async ({ page }) => {
  await page.addInitScript((view) => (window.__mockOverrides = { connectors_view: view }), googleView());
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('connectors/google:work'));
  const asked = [];
  page.on('dialog', (dialog) => { asked.push(dialog.message()); dialog.dismiss(); });
  await page.locator('#connectors').getByRole('button', { name: 'Disconnect' }).click();
  expect(asked).toEqual(['Disconnect Google · work? This removes access and deletes what HyperMe cached from this account. Chats about this account\'s mail or calendar, or that used a to-do from it, are deleted too. Commands you asked for, added or not, stay in Commands for as long as Keep for says, or for 30 days with Dictation history off.']);
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('connectors_disconnect');
});

// Spec 922 R-22 (AC-17a): a tracker's page says that the chats that used a to-do from it go too.
for (const [id, name] of [['github', 'GitHub'], ['linear', 'Linear']]) {
  test(`connector-disconnect-says-chats-go-${id}`, async ({ page }) => {
    const view = googleView();
    const own = { id: `${id}:work`, title: `${name} · work` };
    Object.assign(view.rows[0], own, { connector: id });
    Object.assign(view.pages[0], own, { default_events: null, sign_in_lines: [] });
    await page.addInitScript((v) => (window.__mockOverrides = { connectors_view: v }), view);
    await open(page, 'home.html#home');
    await page.evaluate((to) => window.openSettings(`connectors/${to}`), own.id);
    const asked = [];
    page.on('dialog', (dialog) => { asked.push(dialog.message()); dialog.dismiss(); });
    await page.locator('#connectors').getByRole('button', { name: 'Disconnect' }).click();
    expect(asked).toEqual([`Disconnect ${name} · work? This removes access and deletes what HyperMe cached from this account. Chats that used a to-do from it are deleted too. Commands you asked for, added or not, stay in Commands for as long as Keep for says, or for 30 days with Dictation history off.`]);
  });
}

// #990 AC-2: an account whose Drafts Google did not grant shows the drafts line; its Sign in
// opens the sheet with Drafts still ticked (the line's features, from Rust). Invented account.
test('connector-google-drafts', async ({ page }) => {
  const view = googleView();
  Object.assign(view.pages[0], {
    features: ['calendar', 'gmail', 'gmail.drafts'],
    default_events: null,
    sign_in_lines: [{ line: 'Sign in again to let Hyper save drafts', features: ['calendar', 'gmail', 'gmail.drafts'] }],
  });
  await page.addInitScript((v) => (window.__mockOverrides = { connectors_view: v }), view);
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('connectors/google:work'));
  const account = page.locator('#connectors');
  await expect(account.getByRole('heading', { name: 'Google · work' })).toBeVisible();
  const line = account.locator('.row[data-words*="save drafts"]');
  await expect(line).toHaveCount(1);
  await expect(line).toContainText('Sign in again to let Hyper save drafts');
  await expect(line).toContainText('Google adds the new access only with a new sign-in.');
  await expect(line.getByRole('button', { name: 'Sign in' })).toBeVisible();
  await expect(page).toHaveScreenshot('connector-google-drafts.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

test('connect-dialog-events', async ({ page }) => {
  await page.addInitScript((view) => (window.__mockOverrides = { connectors_view: view }), googleView());
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('connectors'));
  await page.getByRole('button', { name: '+ Add connector' }).click();
  await page.getByRole('button', { name: 'Set up' }).click();
  const dialog = page.locator('#connectors-oauth');
  await expect(dialog).toContainText('Step 2 of 2');
  await expect(dialog).toContainText('Calendar: read your events and add the ones you confirm');
  await expect(dialog).toContainText(EVENTS_NOTE);
  await expect(page).toHaveScreenshot('connect-dialog-events.png');
  expect(await layoutProblems(page, '#connectors-oauth')).toEqual([]);
});

test('privacy-events', async ({ page }) => {
  await page.addInitScript((view) => (window.__mockOverrides = { connectors_view: view }), googleView());
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('privacy'));
  const account = page.locator('#privacy .row[data-words^="connected account"]');
  await expect(account).toContainText(EVENTS_NOTE);
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});
// #668 AC-1, AC-4: an account connected without mail shows "Sign in again to let Hyper read your
// mail"; its Sign in opens the sheet with mail ticked, while the add-events line and "Sign in
// again" keep the saved switches (review of PR 685). Rust decides the lines and their switches;
// the page only uses them. Invented account.
test('connector-google-mail-line', async ({ page }) => {
  const view = googleView();
  Object.assign(view.pages[0], {
    features: ['calendar'],
    sign_in_lines: [
      { line: 'Sign in again to let Hyper add events', features: ['calendar'] },
      { line: 'Sign in again to let Hyper read your mail', features: ['calendar', 'gmail'] },
    ],
  });
  await page.addInitScript((v) => (window.__mockOverrides = { connectors_view: v }), view);
  await open(page, 'home.html#home');
  for (const [where, button, mail] of [
    ['Sign in again to let Hyper read your mail', 'Sign in', true],
    ['Sign in again to let Hyper add events', 'Sign in', false],
    [null, 'Sign in again', false],
  ]) {
    await page.evaluate(() => window.openSettings('connectors/google:work'));
    const account = page.locator('#connectors');
    const line = where ? account.locator('.row', { hasText: where }) : account;
    await line.getByRole('button', { name: button, exact: true }).click();
    const dialog = page.locator('#connectors-oauth');
    await expect(dialog).toContainText('Step 2 of 2');
    await expect(dialog.getByLabel('Calendar: read your events and add the ones you confirm')).toBeChecked();
    const box = dialog.getByLabel('Mail: read your inbox');
    if (mail) await expect(box).toBeChecked();
    else await expect(box).not.toBeChecked();
  }
});
// Spec 381 slice 6 (AC-18, R-34): Privacy says that the last messages of one thread go to the
// answers model provider only on a draft, a summary or a follow-up; #675 AC-6a: with no
// "preview" word. Invented account.
const MAIL_REQUESTS =
  'HyperMe sends the last messages of one mail thread to your answers model provider, and only when you ask for a draft, a summary or a follow-up about that thread. Nothing else is sent to sort or list your mail.';
test('privacy-mail-requests', async ({ page }) => {
  const view = googleView();
  view.privacy.mail_requests = MAIL_REQUESTS;
  await page.addInitScript((v) => (window.__mockOverrides = { connectors_view: v }), view);
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('privacy'));
  const row = page.locator('#privacy .row[data-words^="mail draft summary"]');
  await expect(row).toContainText('Mail drafts and summaries');
  await expect(row).toContainText(MAIL_REQUESTS);
  await expect(page.locator('#privacy')).not.toContainText(/preview/i);
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});
// Spec 381 slice 3 (AC-2, AC-3, AC-4, R-4, R-7): the morning card has
// three parts: meetings, six to-dos then "3 more", mail waiting for you with five threads (sender,
// subject, preview, time, Reply) then "3 more", and one foot line. Reply sends the row's thread
// id only (review of PR 451); "n more" opens Today. Invented data.
test('pill-card-mail', async ({ page }) => {
  const mail = (sender, subject, preview, time) => ({ thread: `t-${sender}`, sender, subject, preview, time, link: 'https://mail.google.com/mail/#all/x' });
  const card = {
    kind: 'morning', title: 'Good morning · Wednesday 2', yesterday: null,
    meetings: '2 meetings · first: Design review, 10:00',
    tasks: [
      { title: 'Send the quarterly numbers', tone: 'due', mark: 'due 12:00' },
      { title: 'Book the flights', tone: '', mark: '' },
      { title: 'Review the onboarding copy', tone: 'unblocked', mark: 'unblocked' },
      { title: 'Renew the domain', tone: '', mark: '' },
      { title: 'Call the venue', tone: '', mark: '' },
      { title: 'Write the release notes', tone: '', mark: 'rolled 1' },
    ],
    todos_more: '3 more',
    mail_part: {
      title: 'Mail waiting for you · 8',
      rows: [
        mail('Alex Rivera', 'Invoice 1042', 'Could you confirm the payment date for invoice 1042?', '09:12'),
        mail('Marta Gil', 'Agenda para el jueves', '¿Puedes revisar la agenda antes del jueves?', '08:40'),
        mail('Sam Okafor', 'Offsite dates', 'Which of the two weekends works better for the team offsite?', '1 Dec'),
        mail('Priya Nair', 'Contract question', 'One clause in section 4 needs a second look before we sign.', '30 Nov'),
        mail('noreply-billing@example.test', 'Your receipt', 'Thanks for your payment.', '29 Nov'),
      ],
      more: '3 more',
    },
    footer: '3 waiting on blockers · 1 proposal · Yesterday: 4 done', mail: null, stale: null,
  };
  // 638 pt is pill.rs `card_size` for this card: the panel fits it exactly, keys included.
  await open(page, 'pill.html', { width: 360, height: 638 });
  await page.evaluate((c) => window.__mockEmit('card', c), card);
  await expect(page.locator('#card .mail')).toHaveCount(5);
  const fits = await page.evaluate(() => {
    const card = document.querySelector('#card');
    const keys = card.querySelector('.keys').getBoundingClientRect();
    return { overflow: card.scrollHeight - card.clientHeight, keysBottom: keys.bottom, height: card.clientHeight };
  });
  expect(fits.overflow).toBe(0);
  expect(fits.keysBottom).toBeLessThanOrEqual(fits.height - 20);
  await expect(page).toHaveScreenshot('pill-card-mail.png');
  expect(await layoutProblems(page)).toEqual([]);

  await page.locator('#card .mail').nth(1).getByRole('button', { name: 'Reply' }).click();
  const invokes = await page.evaluate(() => window.__mockInvokes);
  expect(invokes.filter((i) => i.cmd === 'card_mail_reply').map((i) => i.args.thread)).toEqual(['t-Marta Gil']);
  // Reply calls nothing else: no model and no connector tool from the page.
  expect(invokes.map((i) => i.cmd).filter((c) => /chat|ask|tool|draft|connector/.test(c))).toEqual([]);
  await page.locator('#card .more-line').first().click();
  expect(await page.evaluate(() => window.__mockCalls)).toContain('card_open_today');
  // Spec 381 slice 4 (R-11): Draft sends the row's thread id only.
  await page.locator('#card .mail').nth(0).getByRole('button', { name: 'Draft' }).click();
  const drafts = await page.evaluate(() => window.__mockInvokes.filter((i) => i.cmd === 'card_mail_draft').map((i) => i.args.thread));
  expect(drafts).toEqual(['t-Alex Rivera']);
});

// #1362 (and #745 AC-2, AC-5): a sync that a tool stops is the account's state, with a link to
// Tools, and its warning sits in the tool's own row, beside the menu that fixes it. The words come
// from Rust (`SyncOff::lines`). Invented account.
const stoppedView = () => {
  const view = googleView();
  const state = { state: 'Mail and calendar are not updating', tone: 'warn' };
  Object.assign(view.rows[0], state);
  Object.assign(view.pages[0], state, {
    sign_in_lines: [],
    sync_off: [
      { tool: 'list_events', line: 'Calendar is not updating while this is set to Ask before.', stopped: true },
      { tool: 'search_threads', line: 'Mail is not updating while this is Off.', stopped: true },
    ],
    tools: [
      { name: 'list_events', access: 'ask', default: 'read', read_allowed: true },
      { name: 'search_threads', access: 'off', default: 'read', read_allowed: true },
      { name: 'get_thread', access: 'read', default: 'read', read_allowed: true },
    ],
  });
  return view;
};
const openConnector = async (page, view, id = view.pages[0].id) => {
  await page.addInitScript((v) => (window.__mockOverrides = { connectors_view: v }), view);
  await open(page, 'home.html#home');
  await page.evaluate((to) => window.openSettings(`connectors/${to}`), id);
  const account = page.locator('#connectors');
  await expect(account.getByRole('heading', { level: 1, name: view.pages[0].title })).toBeVisible();
  return account;
};
const toolRow = (account, tool) => account.locator('.row', { has: account.page().getByLabel(tool, { exact: true }) });

test('connector-google-sync-off', async ({ page }) => {
  const account = await openConnector(page, stoppedView());
  await expect(account.locator('.lead .state')).toHaveText('Mail and calendar are not updating');
  await expect(account.locator('.lead .state')).toHaveClass(/warn/);
  await expect(page).toHaveScreenshot('connector-google-sync-off.png');
  await account.getByRole('link', { name: 'See Tools' }).click();
  await expect(account.getByLabel('list_events', { exact: true })).toBeFocused();
  await expect(toolRow(account, 'search_threads').locator('.sync-off')).toBeInViewport({ ratio: 1 });
  await expect(toolRow(account, 'list_events').locator('.sync-off.stopped')).toContainText('Calendar is not updating while this is set to Ask before.');
  await expect(toolRow(account, 'search_threads').locator('.sync-off.stopped')).toContainText('Mail is not updating while this is Off.');
  await expect(toolRow(account, 'get_thread').locator('.sync-off')).toHaveCount(0);
  await expect(page).toHaveScreenshot('connector-google-sync-off-tools.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
  // The search in Settings finds the stopped tools by "sync", and only them.
  await page.getByPlaceholder('Search settings').fill('sync off');
  await expect(toolRow(account, 'search_threads')).toBeVisible();
  await expect(toolRow(account, 'get_thread')).toBeHidden();
});

// #1362 AC-3: the list shows the same state in the same tone.
test('connectors-list-sync-off', async ({ page }) => {
  await page.addInitScript((v) => (window.__mockOverrides = { connectors_view: v }), stoppedView());
  await open(page, 'home.html#home');
  await page.evaluate(() => window.openSettings('connectors'));
  const state = page.locator('#connectors .row', { hasText: 'Google · work' }).locator('.state');
  await expect(state).toHaveText('Mail and calendar are not updating');
  await expect(state).toHaveClass(/warn/);
});

// #1362 AC-6 (#745 AC-5): only the thread read Off: the mail sync runs, so the state stays and the
// tool's row has a plain note.
test('connector-google-sync-partial', async ({ page }) => {
  const view = googleView();
  Object.assign(view.pages[0], {
    sync_off: [{ tool: 'get_thread', line: 'On a busy inbox, archived mail may stay in HyperMe while this is Off.', stopped: false }],
  });
  view.pages[0].tools.push({ name: 'get_thread', access: 'off', default: 'read', read_allowed: true });
  const account = await openConnector(page, view);
  await expect(account.getByRole('link', { name: 'See Tools' })).toHaveCount(0);
  const note = toolRow(account, 'get_thread').locator('.sync-off');
  await expect(note).toContainText('archived mail may stay in HyperMe while this is Off.');
  await expect(note).not.toHaveClass(/stopped/);
  await note.scrollIntoViewIfNeeded();
  await expect(page).toHaveScreenshot('connector-google-sync-partial.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

// #1362 AC-7 to AC-10: the page's groups, in order, with none empty; the usage line comes last.
const groupsOf = (account) => account.locator('.rows-group:visible h2').evaluateAll((all) => all.map((h) => h.firstChild.textContent.trim()));
test('connector-groups', async ({ page }) => {
  const account = await openConnector(page, googleView());
  expect(await groupsOf(account)).toEqual(['Account', 'Permissions', 'Calendar', 'Tools']);
  const permissions = account.locator('.rows-group', { has: page.getByRole('heading', { name: 'Permissions' }) });
  await expect(permissions).toContainText('Sign in again to let Hyper add events');
  await expect(account.locator('.rows-group', { hasText: 'Tools' }).last()).toContainText('For all your Google accounts');
  const usage = account.locator('.usage').last();
  await expect(usage).toContainText('31 requests today');
  expect(await usage.evaluate((el) => !el.nextElementSibling)).toBe(true);
  // The search leaves one row: its group alone stays, and the card's own edge goes round it.
  await page.getByPlaceholder('Search settings').fill('default events');
  await expect.poll(() => groupsOf(account)).toEqual(['Calendar']);
});

// #1362 AC-7: a card's corners and lines come from the card, so a hidden first or last row
// leaves no line of its own.
test('rows-card-with-hidden-ends', async ({ page }) => {
  const account = await openConnector(page, googleView());
  const card = account.locator('.rows-card').first();
  const lines = () =>
    card.evaluate((el) => {
      const shown = [...el.children].filter((row) => getComputedStyle(row).display !== 'none');
      return { radius: getComputedStyle(el).borderTopLeftRadius !== '0px', tops: shown.map((row) => getComputedStyle(row).borderTopWidth), bottoms: shown.map((row) => getComputedStyle(row).borderBottomWidth) };
    });
  expect(await lines()).toEqual({ radius: true, tops: ['0px', '1px'], bottoms: ['0px', '0px'] });
  const hide = (row, on) => row.evaluate((el, on) => el.classList.toggle('miss', on), on);
  const [first, last] = [await card.locator('.row:visible').first().elementHandle(), await card.locator('.row:visible').last().elementHandle()];
  await hide(last, true);
  expect(await lines()).toEqual({ radius: true, tops: ['0px'], bottoms: ['0px'] });
  await hide(last, false);
  await hide(first, true);
  expect(await lines()).toEqual({ radius: true, tops: ['0px'], bottoms: ['0px'] });
});

// #1362: the other pages of the same component. Invented accounts and teams.
const otherView = (over) => {
  const view = googleView();
  Object.assign(view.pages[0], { default_events: null, sign_in_lines: [], requests: [] }, over);
  return view;
};
const read = (name) => ({ name, access: 'read', default: 'read', read_allowed: true });
const OTHERS = {
  github: { id: 'github:work', title: 'GitHub · work', features: ['issues'], tickets: true, default_repo: 'octo/app', repos: ['octo/mobile-app'], tools: [read('list_issues'), read('get_issue')] },
  linear: {
    id: 'linear:team', title: 'Linear · team', label: 'team', features: ['issues'], state: 'Works · not synced yet · tickets to Mobile', destination_label: 'Team', default_destination: 'MOB',
    destinations: [{ id: 'MOB', name: 'Mobile', said: null }, { id: 'WEB', name: 'Web', said: 'the site' }], tools: [read('list_issues'), read('get_user')], tools_verified: false,
  },
  custom: { id: 'wiki', title: 'Team wiki', label: '', account: false, oauth: false, features: [], state: 'Not signed in', tone: 'warn', tools: [], tools_verified: false },
  // A stopped sync's link waits: signing in comes first. Rust still offers "Default for events".
  'signed-out': { state: 'Not signed in', tone: 'warn', default_events: googleView().pages[0].default_events, sync_off: [{ tool: 'search_threads', line: 'Mail is not updating while this is Off.', stopped: true }] },
};
for (const [name, over] of Object.entries(OTHERS)) {
  test(`connector-page-${name}`, async ({ page }) => {
    const account = await openConnector(page, otherView(over));
    const tickets = name === 'github' || name === 'linear' ? ['Tickets'] : [];
    const calendar = name === 'signed-out' ? ['Calendar'] : [];
    expect(await groupsOf(account)).toEqual(['Account', ...calendar, ...tickets, 'Tools']);
    if (name === 'custom') {
      await expect(account).not.toContainText('For all your');
      await expect(account).toContainText('ames not checked against the live server yet');
    }
    if (name === 'linear') await expect(account).toContainText('For all your Linear accounts · names not checked against the live server yet');
    await expect(account.getByRole('link', { name: 'See Tools' })).toHaveCount(0);
    await expect(page).toHaveScreenshot(`connector-page-${name}.png`);
    expect(await layoutProblems(page, '.settings')).toEqual([]);
  });
}

// #1362: the smallest window (Home's minimum).
test('connector-google-sync-off-smallest', async ({ page }) => {
  const account = await openConnector(page, stoppedView());
  await page.setViewportSize({ width: 720, height: 480 });
  await account.getByRole('link', { name: 'See Tools' }).click();
  await expect(toolRow(account, 'search_threads').locator('.sync-off')).toBeInViewport({ ratio: 1 });
  // Each menu shows its whole choice: none is narrower than it would be with room to spare.
  for (const menu of await account.locator('.tool select').all()) {
    const [now, whole] = await menu.evaluate((el) => {
      const now = el.offsetWidth;
      el.style.flexShrink = '0';
      const whole = el.offsetWidth;
      el.style.flexShrink = '';
      return [now, whole];
    });
    expect(now, await menu.getAttribute('aria-label')).toBe(whole);
  }
  await expect(page).toHaveScreenshot('connector-google-sync-off-smallest.png');
  expect(await layoutProblems(page, '.settings')).toEqual([]);
});

// #745 AC-3: with the mail sync off, the morning card says mail is not updating in place of the
// count and the list (`pill::MAIL_OFF`); the day answer is the same card titled "Today".
for (const [name, title] of [['pill-card-mail-off', 'Good morning · Wednesday 2'], ['pill-day-mail-off', 'Today · Wednesday 2']]) {
  test(name, async ({ page }) => {
    await open(page, 'pill.html', { width: 360, height: 300 });
    await page.evaluate((title) => window.__mockEmit('card', {
      kind: 'morning', title, yesterday: null, meetings: '1 meeting · first: Design review, 10:00',
      tasks: [{ title: 'Book the flights', tone: '', mark: '' }, { title: 'Renew the domain', tone: 'due', mark: 'due 12:00' }],
      footer: '3 more in Today', mail: 'Mail is not updating: check its tools in Settings', stale: null, todos_more: null, mail_part: null,
    }), title);
    const card = page.locator('#card');
    await expect(card).toContainText('Mail is not updating: check its tools in Settings');
    await expect(card.locator('.mail')).toHaveCount(0);
    // The whole line shows: no ellipsis hides where to look.
    const cut = await card.getByText('Mail is not updating').evaluate((el) => el.scrollWidth > el.clientWidth);
    expect(cut).toBe(false);
    await expect(card).not.toContainText('Reply');
    await expect(card).not.toContainText('to answer');
    await expect(page).toHaveScreenshot(`${name}.png`);
    expect(await layoutProblems(page)).toEqual([]);
  });
}

// Spec 381 AC-1 (R-1): with no mail feed the card has no mail part, no Reply and no "n more"
// line.
test('pill-card-0-2', async ({ page }) => {
  await open(page, 'pill.html', { width: 360, height: 300 });
  await page.evaluate(() => window.__mockEmit('card', {
    kind: 'morning', title: 'Good morning · Wednesday 2', yesterday: 'Yesterday: 4 done', meetings: null,
    tasks: [{ title: 'Book the flights', tone: '', mark: '' }],
    footer: '3 more in Today', mail: '8 mails to answer', stale: null, todos_more: null, mail_part: null,
  }));
  await expect(page.locator('#card .mail')).toHaveCount(0);
  await expect(page.locator('#card .more-line')).toHaveCount(0);
  await expect(page.locator('#card')).not.toContainText('Reply');
  await expect(page.locator('#card')).toContainText('8 mails to answer');
});

// Spec 381 AC-5 (R-9, R-10): a Reply task in Today carries Reply, which sends its task id; other
// lines do not; the sidebar gains no section.
test('home-today-reply', async ({ page }) => {
  await page.addInitScript(() => {
    window.__mockOverrides = {
      home_today: {
        lines: [
          { id: 1, title: 'Review the design tokens pull request', marks: [], rolled: 0, stale: false, reply: false },
          { id: 7, title: 'Reply: Invoice 1042', marks: ['new'], rolled: 0, stale: false, reply: true },
          { id: 3, title: 'Book the team offsite room', marks: [], rolled: 0, stale: false, reply: false },
        ],
        done_today: 0, waiting: [], today: '2026-11-27', tomorrow: '2026-11-28', meetings: [], has_new: true, later: [],
      },
    };
  });
  await open(page, 'home.html#home');
  const rows = page.locator('#today-root [data-piece="task-row"]');
  await expect(rows).toHaveCount(3);
  // Spec 381 slice 4 (AC-5, R-9): Reply and Draft, on the Reply task only.
  // #1029: they show under the row's text on hover.
  await rows.nth(1).hover();
  expect(await opened(rows.nth(1))).toBe(true);
  await expect(rows.nth(1).locator('button.act')).toHaveText(['Reply', 'Draft', '⋯']);
  await expect(rows.nth(0).getByRole('button', { name: 'Reply', exact: true })).toHaveCount(0);
  expect(await layoutProblems(page)).toEqual([]);
  await rows.nth(1).getByRole('button', { name: 'Reply', exact: true }).click();
  const invokes = await page.evaluate(() => window.__mockInvokes);
  expect(invokes.filter((i) => i.cmd === 'tasks_reply').map((i) => i.args.id)).toEqual([7]);
  await expect(page.locator('nav a')).not.toContainText(['Mail']);
  await rows.nth(1).hover();
  await rows.nth(1).getByRole('button', { name: 'Draft', exact: true }).click();
  const after = await page.evaluate(() => window.__mockInvokes);
  expect(after.filter((i) => i.cmd === 'tasks_draft').map((i) => i.args.id)).toEqual([7]);
});

// #1167 AC-3, AC-4: a GitHub or Linear row shows Open on hover, first on its actions line, named
// "Open in GitHub" or "Open in Linear" for VoiceOver; a click asks Rust to open that task's issue
// by its id (the page never sends the link). The user's own and the mail row show none. The row's
// icon is the service's own mark in one colour (the approved image, hovered).
test('home-today-open', async ({ page }) => {
  await open(page, 'home.html#home');
  const rows = page.locator('#today-root .tasks [data-piece="task-row"]');
  await expect(rows).toHaveCount(4);
  const github = rows.nth(0);
  await hoverOpen(page, github);
  await expect(github.locator('button.act')).toHaveText(['Open', '⋯']);
  await expect(github.getByRole('button', { name: 'Open in GitHub: Review the design tokens pull request' })).toBeVisible();
  expect(await layoutProblems(page)).toEqual([]);
  await expect(github).toHaveScreenshot('home-today-open.png');
  await github.getByRole('button', { name: /^Open in GitHub/ }).click();
  await hoverOpen(page, rows.nth(1));
  await rows.nth(1).getByRole('button', { name: /^Open in Linear/ }).click();
  const invoked = await page.evaluate(() => window.__mockInvokes);
  expect(invoked.filter((i) => i.cmd === 'tasks_open_issue').map((i) => i.args.id)).toEqual([1, 2]);
  await expect(rows.nth(2).getByRole('button', { name: /^Open in/ })).toHaveCount(0);
  await expect(rows.nth(3).getByRole('button', { name: /^Open in/ })).toHaveCount(0);
});

// Spec 577 AC-2 (R-2, R-5, R-10 to R-12; the style coordinator's answers of 7 December 2026) and
// spec 381 slice 4 (AC-6, AC-7, AC-9, AC-11, R-17 to R-19): a Draft is the draft panel, drawn as
// the quick sheet at 420 × 520. Its preview shows the account, To, Subject and the text as ↵
// saves it, the blank highlighted, each link not in the user's words marked with where it came
// from in a block pinned under the text; the keys' hint is in the note line, never in a button,
// and fades without moving anything. Drop sends the Draft's serial. With To empty the panel says
// so and Save is refused. Invented data.
const draftPanel = (over = {}, draft = {}) => ({
  kind: 'command', serial: 4, step: 'confirm', title: 'Reply to Alex Rivera', lines: [], options: [],
  main: 'Save draft', second: null, attention: null, similar: [], note: null, sheet_frame: true, working: null, tone: 'plain',
  draft: {
    account: 'Google · personal', to: 'alex@example.test', guesses: [], subject: 'Re: Invoice 1042',
    text: 'Hi Alex,\nWe will pay invoice 1042 on [date].\nThanks for the reminder.',
    blanks: ['[date]'], marks: [{ text: 'https://pay.example.test/1042', words: 'from the mail' }], warnings: [], ready: true,
    more: false, notes: [], editing: false, form: null, restored: false,
    ...draft,
  },
  ...over,
});
// The keys' hint as the user sees it while the card holds its keys: its text alone also passes unseen.
const holdsKeys = async (page, hint) => {
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#draft-panel .hint')).toHaveText(hint);
  await expect(page.locator('#draft-panel .hint')).toHaveCSS('opacity', '1');
};
const invoked = (page, cmd) => page.evaluate((cmd) => window.__mockInvokes.filter((i) => i.cmd === cmd).map((i) => i.args), cmd);
const settled = (page) => page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished)));

test('pill-draft-panel', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel());
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  const panel = page.locator('#draft-panel');
  await expect(panel).toBeVisible();
  // D-2: the old card is not drawn for a Draft.
  await expect(page.locator('#card')).toHaveCount(0);
  await expect(panel.locator('header h1')).toHaveText('Reply to Alex Rivera');
  await expect(panel.locator('header .account')).toHaveText('Google · personal');
  await expect(panel.locator('mark')).toHaveText('[date]');
  // Answer 8: the mark sits in its own block, outside the scrolling text.
  await expect(panel.locator('.marks .mark')).toHaveText('https://pay.example.test/1042 · from the mail');
  expect(await panel.locator('.draft-text .marks').count()).toBe(0);
  // Answer 2: Save, Edit, More and Drop, no key inside any button; the hint is in the note line.
  await expect(panel.locator('.bar button')).toHaveText(['Save draft', 'Edit', 'More', 'Drop']);
  await expect(panel.locator('.bar kbd')).toHaveCount(0);
  await expect(panel.locator('footer .hint')).toHaveText('↵ Save · ⌘K More · esc Drop');
  await expect(panel.locator('footer .hint')).toHaveCSS('opacity', '1');
  // Answer 10: dark in both appearances, and the whole panel fits its frame.
  expect(await panel.evaluate((el) => getComputedStyle(el).colorScheme)).toBe('dark');
  expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  await settled(page);
  await expect(page).toHaveScreenshot('pill-draft-panel.png');
  expect(await layoutProblems(page)).toEqual([]);

  // R-12: the keys go after 60 s or typing: the hint fades by opacity only and nothing moves.
  const bar = await panel.locator('.bar').boundingBox();
  await page.evaluate(() => window.__mockEmit('card-keys', 'click'));
  await expect(panel.locator('footer .hint')).toHaveCSS('opacity', '0');
  expect(await panel.locator('.bar').boundingBox()).toEqual(bar);

  await panel.getByRole('button', { name: 'Save draft' }).click();
  expect(await invoked(page, 'card_command_main')).toEqual([{ serial: 4 }]);
  await panel.getByRole('button', { name: 'More' }).click();
  expect(await invoked(page, 'card_command_more')).toEqual([{ serial: 4 }]);
  await panel.getByRole('button', { name: 'Edit' }).click();
  expect(await invoked(page, 'card_draft_edit')).toEqual([{ serial: 4 }]);
  // Slice 2: Drop drops this Draft by its serial, never whatever card is on screen.
  await panel.getByRole('button', { name: 'Drop' }).click();
  expect(await invoked(page, 'card_draft_drop')).toEqual([{ serial: 4 }]);
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('card_dismiss');

  // R-18: ⌘K (or More) offers Open in Gmail.
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({}, { more: true }));
  await expect(panel.locator('.more-actions button')).toHaveText(['Open in Gmail']);
  await panel.locator('.more-actions button').click();
  expect(await invoked(page, 'card_draft_open_thread')).toEqual([{ serial: 4 }]);

  // Answer 2: a long text scrolls in place; the marks and the bar stay where they are.
  const long = Array.from({ length: 40 }, (_, i) => `Line ${i + 1} of the reply.`).join('\n');
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({}, { text: long, blanks: [] }));
  const text = panel.locator('.draft-text');
  expect(await text.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
  await expect(panel.locator('.marks')).toBeInViewport();
  expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);

  // AC-9: To empty: the panel says so, Save is refused, and the hint leaves ↵ Save out.
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({ serial: 5 }, { to: '', ready: false, marks: [], warnings: ['To is empty: nobody to save it for'] }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(panel.locator('.field-line .empty')).toHaveText('empty');
  await expect(panel.getByRole('button', { name: 'Save draft' })).toBeDisabled();
  await expect(panel.locator('footer .hint')).toHaveText('⌘K More · esc Drop');
  await expect(panel.locator('.marks .warning')).toHaveText('To is empty: nobody to save it for');
  expect(await layoutProblems(page)).toEqual([]);

  // R-5, answer 9: "a draft is already open" in the note line, read out, the hint at its right.
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({ serial: 6, note: 'A draft is already open' }));
  await expect(panel.getByRole('status')).toHaveText('A draft is already open');
  expect(await layoutProblems(page)).toEqual([]);
});

// Spec 922 AC-26, AC-29 (slice 7, decision 4): on the draft Hyper prepared, the line that says whom it chose
// is under To, and what it uses is on the note line. A long address, name or subject wraps and is read
// whole, on every draft; one with no end scrolls, and says so, and the text keeps its four lines. With its keys
// not held, it says that a click confirms it (decision 7).
test('pill-draft-long-address', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const emit = (card) => page.evaluate((c) => window.__mockEmit('card', c), card);
  const panel = page.locator('#draft-panel');
  const to = 'nora.vidal.harbour.office@a-very-long-department-name.example.com';
  const guesses = [`Hyper's guess: Nora Vidal, ${to}`];
  const subject = 'Re: The signed form for the mooring at the north pier, with the two annexes you asked for';
  const marks = [{ text: 'https://pay.example.test/invoices/2026/december/1042/with-a-long-tail-that-wraps', words: 'from the mail' }];
  await emit(draftPanel({ note: 'Uses only this mail and your words' }, { to, guesses, subject, marks }));
  const lines = panel.locator('.field-line .value');
  await expect(lines).toHaveText([to, guesses[0], subject]);
  await expect(panel.locator('footer .note')).toHaveText('Uses only this mail and your words');
  const whole = (el) => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight + 1;
  for (const one of [...(await lines.all()), panel.locator('.marks .mark')]) {
    await expect(one).toBeInViewport({ ratio: 1 });
    expect(await one.evaluate(whole)).toBe(true);
  }
  await expect(panel.getByText('More below')).toHaveCount(0);
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-draft-long-address.png');

  await emit(draftPanel({ serial: 5, whole: true }, { to, guesses, subject: `${subject}. `.repeat(8), text: 'A line of the reply.\n'.repeat(30), blanks: [] }));
  await expect(panel.getByText('More below').first()).toBeInViewport({ ratio: 1 });
  expect(await panel.locator('.draft-text').evaluate((el) => el.clientHeight)).toBeGreaterThanOrEqual(88);
  expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  await page.evaluate(() => window.__mockEmit('card-keys', 'click'));
  await expect(panel.locator('footer .hint')).toHaveText('Click to confirm');
  await expect(panel.locator('footer .hint')).toHaveCSS('opacity', '1');
});

// Spec 1049 R-11 (AC-8): the pill's page reports a Draft's first frame (`pill_drawn` "draft"),
// once, so Rust orders the native quick panel out only when the Draft is on screen. Another card,
// and a later state of the same Draft, report nothing.
test('pill-draft-reports-its-first-frame', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const frames = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({ sheet_frame: false, draft: null, title: 'Task added' }));
  await frames();
  expect(await invoked(page, 'pill_drawn')).toEqual([]);
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel());
  await expect(page.locator('#draft-panel')).toBeVisible();
  await expect.poll(() => invoked(page, 'pill_drawn')).toEqual([{ kind: 'draft' }]);
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({ title: 'Reply to Sam Rivera' }));
  await frames();
  await frames();
  expect(await invoked(page, 'pill_drawn')).toEqual([{ kind: 'draft' }]);
});

// Spec 577 AC-2 (R-10, R-12a; the style coordinator's condition, as the old card did): when the
// keys cannot be held (no Accessibility), the note line says so at the hint's place, with or
// without an R-5 note, on the preview and on a state alike.
test('pill-draft-panel-keys-unavailable', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const panel = page.locator('#draft-panel');
  const hint = panel.locator('footer .hint');
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({ note: 'A draft is already open' }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'unavailable'));
  await expect(hint).toHaveText('Keys need Accessibility · click');
  await expect(hint).toHaveCSS('opacity', '1');
  await expect(panel.getByRole('status')).toHaveText('A draft is already open');
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({ serial: 7, title: 'Took too long', lines: ['The draft was not written in time'], main: 'Retry', tone: 'failed', draft: null }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'unavailable'));
  await expect(hint).toHaveText('Keys need Accessibility · click');
  await expect(hint).toHaveCSS('opacity', '1');
  expect(await layoutProblems(page)).toEqual([]);
});

// Spec 381 R-17, R-18 as amended (owner, 4 December 2026), spec 577 R-11, R-12 and answer 3: Edit
// opens a To, Subject and Text form; typing reports the form (the "typed" path), opening it does
// not; ⌘↵ sends the three fields with the Draft's serial; Esc leaves.
test('pill-draft-panel-edit', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({}, { to: '', ready: false, editing: true }));
  const panel = page.locator('#draft-panel');
  await expect(page.getByLabel('To')).toBeFocused();
  expect(await invoked(page, 'card_draft_typed')).toEqual([]);
  // Live check of PR 470: the panel becoming key puts the cursor back in the form, and keeps a
  // field the user already chose.
  await page.evaluate(() => { document.activeElement.blur(); window.dispatchEvent(new Event('focus')); });
  await expect(page.getByLabel('To')).toBeFocused();
  await page.getByLabel('Text').focus();
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.getByLabel('Text')).toBeFocused();
  await page.getByLabel('To').focus();
  await expect(page.getByLabel('Subject')).toHaveValue('Re: Invoice 1042');
  await expect(page.getByLabel('Text')).toHaveValue(/We will pay invoice 1042 on \[date\]/);
  await page.getByLabel('To').fill('Sam <sam@example.test>');
  // Spec 577 "Typed": the change goes to Rust with the Draft's serial.
  expect((await invoked(page, 'card_draft_typed')).at(-1)).toEqual({ serial: 4, to: 'Sam <sam@example.test>', subject: 'Re: Invoice 1042', text: 'Hi Alex,\nWe will pay invoice 1042 on [date].\nThanks for the reminder.' });
  await expect(panel.locator('.bar button')).toHaveText(['Apply', 'Cancel']);
  await expect(panel.locator('footer .hint')).toHaveText('⌘↵ Apply · esc Cancel');
  await expect(panel.locator('footer .hint')).toHaveCSS('opacity', '1');
  expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  await settled(page);
  await expect(page).toHaveScreenshot('pill-draft-panel-edit.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.getByLabel('Text').press('Meta+Enter');
  expect(await invoked(page, 'card_draft_apply')).toEqual([{ serial: 4, to: 'Sam <sam@example.test>', subject: 'Re: Invoice 1042', text: 'Hi Alex,\nWe will pay invoice 1042 on [date].\nThanks for the reminder.' }]);
  await page.getByLabel('Subject').press('Escape');
  expect(await invoked(page, 'card_draft_edit_cancel')).toEqual([{ serial: 4 }]);
});

// Spec 577 R-8c (AC-11), R-11: a parked Draft that comes back with its Edit form open does not
// take the keyboard, and the form's hint shows only while a field of it really has the cursor
// in a page that has the focus; a click puts the cursor back in the form.
test('pill-draft-panel-restored-edit', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const form = { to: 'sam@example.test', subject: 'Re: Invoice 1042', text: 'Hi Sam,\nThursday works.' };
  await page.evaluate((c) => window.__mockEmit('card', c), draftPanel({}, { editing: true, restored: true, form }));
  const panel = page.locator('#draft-panel');
  const hint = panel.locator('footer .hint');
  await expect(page.getByLabel('Text')).toHaveValue('Hi Sam,\nThursday works.');
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  expect(await page.evaluate(() => document.activeElement?.tagName)).toBe('BODY');
  await expect(hint).toHaveCSS('opacity', '0');
  // A click gives the form the keyboard again (R-8c, R-9): the hint shows.
  await page.getByLabel('Subject').click();
  await expect(page.getByLabel('Subject')).toBeFocused();
  await expect(hint).toHaveText('⌘↵ Apply · esc Cancel');
  await expect(hint).toHaveCSS('opacity', '1');
  // A field with the cursor in a page without the focus holds no keys: no hint.
  await page.evaluate(() => { document.hasFocus = () => false; window.dispatchEvent(new Event('blur')); });
  await page.getByLabel('Text').focus();
  await expect(hint).toHaveCSS('opacity', '0');
});

// Spec 507-check-it AC-18: the card while Claude Code is checked before a deep task: it says why, warns of
// macOS's question, and offers Stop and no Start.
test('pill-deep-checking', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const checking = (serial, lines) => page.evaluate((c) => window.__mockEmit('card', c), draftPanel({
    serial, step: 'notice', title: 'Checking Claude Code first', main: null, draft: null, working: 'deep', lines,
  }));
  const panel = page.locator('#draft-panel');
  for (const [name, serial, lines] of [
    ['opened', 7, ['HyperMe checks it once each time it opens.']],
    ['updated', 8, ['It was updated.', 'If macOS asks, press Open.']],
  ]) {
    await checking(serial, lines);
    for (const line of lines) await expect(panel).toContainText(line);
    await expect(panel.getByRole('button', { name: 'Stop' })).toBeVisible();
    await expect(panel.getByRole('button', { name: 'Start' })).toHaveCount(0);
    await settled(page);
    expect(await layoutProblems(page)).toEqual([]);
    await expect(page).toHaveScreenshot(`pill-deep-checking-${name}.png`);
  }
});

// Spec 507 slice 5: a deep draft in the draft panel. AC-1: Deep task shows only when Rust offers
// it. AC-3: the start card. AC-44, AC-45: the running card's lines change in place, its button
// stops the run. AC-42 (R-32): the result's lists under ⌘K are plain text, never a link, with what to
// look at twice. Invented data.
test('pill-deep-draft', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const emit = (c) => page.evaluate((c) => window.__mockEmit('card', c), c);
  const panel = page.locator('#draft-panel');
  await emit(draftPanel());
  await expect(panel.getByRole('button', { name: 'Deep task' })).toHaveCount(0);
  await emit(draftPanel({ serial: 5, second: 'Deep task' }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(panel.locator('.hint')).toHaveText('↵ Save · ⌘↵ Deep task · ⌘K More · esc Drop');
  expect(await layoutProblems(page)).toEqual([]);
  await expect(panel.locator('.bar button')).toHaveText(['Save draft', 'Edit', 'Deep task', 'More', 'Drop']);
  await expect(panel.getByText('More below')).toHaveCount(0);
  await settled(page);
  await expect(page).toHaveScreenshot('pill-deep-draft-offered.png');
  await panel.getByRole('button', { name: 'Deep task' }).click();
  expect(await invoked(page, 'card_command_second')).toEqual([{ serial: 5 }]);

  const start = draftPanel({
    serial: 6, title: 'Deep task · Sample', main: 'Start', draft: null,
    lines: ['Runs in your Claude Code', 'Counts against your Claude plan', 'Up to 10 min, or 20 if it asks you something', 'Keeps a thread you can open'],
  });
  await emit(start);
  await holdsKeys(page, '↵ Start · esc Close');
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-draft-start.png');

  const run = (lines) => draftPanel({
    serial: 7, step: 'notice', title: 'Deep task · Sample', main: null, draft: null, working: 'deep', lines,
  });
  await emit(run(['0:01 · Starting']));
  await emit(run([
    '1:05 · Grep',
    'Refused · mail · send_message · a deep task only reads · {"to":"sam@example.test"}',
    'Opened · https://docs.example.test/a/page-about-the-export-formats-of-an-invoice-in-full',
    'Searched · invoice export formats',
  ]));
  await expect(panel.locator('.state-line')).toHaveCount(4);
  await expect(panel.locator('.bar button')).toHaveText(['Stop']);
  await holdsKeys(page, 'esc Stop');
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-draft-running.png');
  await panel.getByRole('button', { name: 'Stop' }).click();
  expect(await invoked(page, 'card_draft_close')).toEqual([{ serial: 7 }]);

  const line = (text, marked = [], words = []) => ({ text, marked, words });
  const notes = [
    { title: 'Open questions', lines: [line('Which release has the fix?')] },
    { title: 'Sources', lines: [
      line('src/export.md · the formats', ['src/export.md'], ['a path']),
    ] },
    { title: 'On the web', lines: [
      line('Opened · https://docs.example.test/a', ['https://docs.example.test/a'], ['not from you or the mail']),
    ] },
    { title: 'Refused', lines: [line('Bash · Claude Code refused it · {"command":"ls"}')] },
  ];
  await emit(draftPanel({ serial: 8, title: 'Deep task · Sample' }, { notes }));
  await expect(panel.locator('.notes')).toHaveCount(0);
  await emit(draftPanel({ serial: 8, title: 'Deep task · Sample' }, { notes, more: true }));
  await expect(panel.locator('.notes h2')).toHaveText(['Open questions', 'Sources', 'On the web', 'Refused']);
  await expect(panel.locator('.notes .marked')).toHaveText(['src/export.md', 'https://docs.example.test/a']);
  await expect(panel.locator('.notes .listed').nth(1)).toHaveText('src/export.md · the formats · a path');
  await expect(panel.getByText('More below')).toHaveCount(0);
  await expect(panel.locator('a')).toHaveCount(0);
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-draft-result.png');

  // Full lists and marks never take the reply off the card: four lines of it stay.
  const long = Array.from({ length: 30 }, (_, i) => `Line ${i + 1} of the reply.`).join('\n');
  const full = notes.map((list) => ({ ...list, lines: Array.from({ length: 6 }, () => list.lines[0]) }));
  const marks = ['a', 'b', 'c', 'd'].map((p) => ({ text: `https://pay.example.test/${p}`, words: 'from the mail' }));
  await emit(draftPanel({ serial: 9, title: 'Deep task · Sample' }, { notes: full, more: true, text: long, blanks: [], marks }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  expect(await panel.locator('.draft-text').evaluate((el) => el.clientHeight)).toBeGreaterThanOrEqual(88);
  expect(await panel.locator('.notes').evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
  // Whole lines of the lists, never a part of one.
  const partOfALine = () => panel.locator('.notes').evaluate((el) => el.getBoundingClientRect().height % parseFloat(getComputedStyle(el).lineHeight));
  expect(await partOfALine()).toBe(0);
  expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  // Each says that it goes on, until its end is in view.
  const below = panel.getByText('More below');
  await expect(below).toHaveCount(2);
  for (const sign of await below.all()) await expect(sign).toBeInViewport({ ratio: 1 });
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-draft-full.png');
  await panel.locator('.draft-text').evaluate((el) => el.scrollTo(0, el.scrollHeight));
  await expect(below.first()).toBeHidden();
  await expect(below.last()).toBeVisible();
  await panel.locator('.notes').evaluate((el) => el.scrollTo(0, el.scrollHeight));
  await expect(below.last()).toBeHidden();
  await panel.locator('.draft-text').evaluate((el) => el.scrollTo(0, 0));
  await expect(below.first()).toBeVisible();
  // More marks than the four that fit: these are what to look at twice, so they say it too. With the
  // longest note under them everything still has its place.
  const six = [...marks, ...['e', 'f'].map((p) => ({ text: `https://pay.example.test/${p}`, words: 'from the mail' }))];
  await emit(draftPanel({ serial: 18, title: 'Deep task · Sample', note: 'No draft from the deep task. Sign in to Claude Code first: open Terminal and run claude once. Nothing was saved.' }, { notes: full, more: true, text: long, blanks: [], marks: six }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await panel.locator('.notes').evaluate((el) => el.scrollTo(0, 0)); // the step before left it at its end
  await expect(below).toHaveCount(3);
  await expect(below.last()).toBeInViewport({ ratio: 1 });
  expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  expect(await partOfALine()).toBe(0);
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-draft-full-marks.png');
  await panel.locator('.marks').evaluate((el) => el.scrollTo(0, el.scrollHeight));
  await expect(panel.locator('.mark').last()).toBeInViewport({ ratio: 0.9 });
  await expect(below.last()).toBeHidden();

  // AC-8: nothing to start. AC-41: no draft came, with Retry.
  await emit({ ...start, serial: 10, main: null, lines: ['Sign in to Claude Code first: open Terminal and run claude once'] });
  await expect(panel.locator('.bar button')).toHaveText(['Close']);
  await holdsKeys(page, 'esc Close');
  await settled(page);
  await expect(page).toHaveScreenshot('pill-deep-draft-refused.png');
  await emit({ ...start, serial: 11, main: 'Retry', tone: 'failed', title: 'The agent did not return a draft', lines: ['Nothing was saved.'] });
  await expect(panel.locator('.bar button')).toHaveText(['Retry', 'Close']);
  await holdsKeys(page, '↵ Retry · esc Close');
  await settled(page);
  await expect(page).toHaveScreenshot('pill-deep-draft-failed.png');

  // AC-49: the longest reason, whole. AC-61: no reply needed, and why.
  const signIn = 'Sign in to Claude Code first: open Terminal and run claude once. Nothing was saved.';
  await emit({ ...start, serial: 12, main: 'Retry', tone: 'failed', title: 'No draft from the deep task', lines: [signIn] });
  await holdsKeys(page, '↵ Retry · esc Close');
  expect(await panel.locator('.state-line').evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-draft-sign-in.png');
  // Longer since it says what may have left: whole here, and below as the note of the quick draft.
  const secret = 'A search showed a file that may hold secrets. What it showed may already have gone to Anthropic. Nothing was saved.';
  await emit({ ...start, serial: 12, main: 'Retry', tone: 'failed', title: 'HyperMe stopped the deep task', lines: [secret] });
  await expect(panel.locator('.state-line')).toHaveText(secret);
  expect(await panel.locator('.state-line').evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  expect(await layoutProblems(page)).toEqual([]);
  await emit({ ...start, serial: 13, step: 'notice', main: null, title: 'Reply to Alex', lines: ['This mail needs no reply', 'Claude Code says: A receipt for an order.', 'Searched · receipt formats'] });
  await holdsKeys(page, 'esc Close');
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-draft-no-reply.png');
  await expect(panel.locator('.bar button')).toHaveText(['Close']);
  // R-44: every line of what left can be reached.
  const left = Array.from({ length: 30 }, (_, i) => `Searched · receipt formats ${i}`);
  await emit({ ...start, serial: 14, step: 'notice', main: null, title: 'Reply to Alex', lines: ['This mail needs no reply', ...left] });
  await panel.locator('.state').hover();
  await page.mouse.wheel(0, 5000);
  await expect(panel.locator('.state-line').last()).toBeInViewport({ ratio: 1 });
  expect(await layoutProblems(page)).toEqual([]);

  // AC-65 (R-4a): several projects, the first chosen; a click only chooses.
  const several = { ...start, serial: 14, title: 'Deep task · Sample', options: ['Sample', 'Handbook', 'A project whose name is far too long for one row of this panel'], chosen: 1 };
  await emit(several);
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(panel.locator('.hint')).toHaveText('1–3 Project · ↵ Start · esc Close');
  await expect(panel.getByRole('radio', { checked: true })).toHaveText(/Sample/);
  await panel.getByRole('radio', { name: 'Handbook' }).click();
  expect(await invoked(page, 'card_command_pick')).toEqual([{ serial: 14, n: 2 }]);
  expect(await invoked(page, 'card_command_main')).toEqual([]);
  await emit({ ...several, serial: 15, title: 'Deep task · Handbook', chosen: 2 });
  await expect(panel.getByRole('radio', { checked: true })).toHaveText(/Handbook/);
  await holdsKeys(page, '1–3 Project · ↵ Start · esc Close');
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-draft-projects.png');

  // AC-62: the quick draft back after a stop, with its line.
  await emit(draftPanel({ serial: 16, second: 'Deep task', note: 'Deep task stopped. Nothing was saved.' }, { restored: true }));
  await page.evaluate(() => window.__mockEmit('card-keys', null));
  await expect(panel.locator('.note')).toHaveText('Deep task stopped. Nothing was saved.');
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-draft-stopped.png');
  // The longest reason is read whole. A draft that came back holds no keys (R-45), so the image has no
  // hint; the note leaves room for one all the same.
  for (const [reason, keys] of [`No draft from the deep task. ${signIn}`, `HyperMe stopped the deep task. ${secret}`].flatMap((reason) => [[reason, null], [reason, 'held']])) {
    await emit(draftPanel({ serial: reason.includes(secret) ? 18 : 17, second: 'Deep task', note: reason }, { restored: true }));
    await page.evaluate((keys) => window.__mockEmit('card-keys', keys), keys);
    await expect(panel.locator('.note')).toHaveText(reason);
    expect(await panel.locator('.note').evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
    expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
    await settled(page);
    expect(await layoutProblems(page)).toEqual([]);
    if (keys) continue;
    await expect(panel.locator('.hint')).toBeHidden();
    if (reason.includes(secret)) continue;
    await expect(page).toHaveScreenshot('pill-deep-draft-reason.png');
  }
});

// Spec 507 slice 7 (R-23 to R-27a): the question card, in the running card's place. The page tells
// Rust each key it gets and decides nothing: what a key does is `deep_draft::ask`'s, tested there.
test('pill-deep-ask', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const panel = page.locator('#draft-panel');
  const emit = (c) => page.evaluate((c) => window.__mockEmit('card', c), c);
  const presses = async () => (await invoked(page, 'deep_ask_press')).map((p) => ({ id: p.id, ...p.press }));
  const line = (text, marked = [], words = []) => ({ text, marked, words });
  const shaped = 'Asked by the agent; the mail it read may have shaped this';
  const claims = "own says this tool only reads. HyperMe can't check that";
  const onward = "This may leave your Mac. HyperMe can't see where it goes";
  const asks = (serial, ask, lines = [shaped]) => draftPanel({
    serial, step: 'notice', title: 'The agent asks · Deep task · Sample', main: null, draft: null, working: 'deep', lines,
    ask: { id: serial * 10, held: false, question: null, call: null, servers: null, ...ask },
  });
  const plans = {
    text: line('Which plan does Alex mean?'), several: false, at: 1, of: 1,
    options: [
      { label: line('Basic'), description: line('The one on the invoice'), picked: false },
      { label: line('Full, see /Users/sam/plans', ['/Users/sam/plans'], ['a path']), description: line('A longer description of the plan, which takes more than one line of this panel to read'), picked: false },
      { label: line('<b>Neither</b>'), description: line(''), picked: false },
    ],
  };
  // AC-75: before a click no key is the card's.
  await emit(asks(5, { question: plans }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(panel.locator('.hint')).toHaveText('Click to answer · esc No answer');
  await page.keyboard.press('1');
  await page.keyboard.press('a');
  expect(await presses()).toEqual([]);
  await expect(panel.locator('b')).toHaveCount(0);
  await expect(panel.locator('a')).toHaveCount(0);
  await expect(panel.locator('.option .marked')).toHaveText(['/Users/sam/plans']);
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-ask-question.png');
  await panel.locator('h2').click();
  expect(await invoked(page, 'deep_ask_hold')).toEqual([{ id: 50 }]);

  // AC-20, AC-24: with the keyboard, a digit picks while nothing is typed, and Enter sends the words.
  await emit(asks(5, { held: true, question: plans }));
  // Enter sends nothing while there is nothing to send, so the hint does not offer it.
  await expect(panel.locator('.hint')).toHaveText('1–3 Answer · esc No answer');
  await expect(panel.getByLabel('Your answer')).toBeFocused();
  await expect(panel.getByRole('button', { name: 'Send' })).toBeDisabled();
  await page.keyboard.press('2');
  await page.keyboard.press('Enter');
  await page.keyboard.type('no 3');
  await expect(panel.locator('.hint')).toHaveText('1–3 Answer · ↵ Send · esc No answer');
  await expect(panel.getByRole('button', { name: 'Send' })).toBeEnabled();
  await page.keyboard.press('Enter');
  await page.keyboard.press('Escape');
  const other = { id: 50, kind: 'other' };
  expect(await presses()).toEqual([
    { id: 50, kind: 'digit', n: 2 }, { id: 50, kind: 'enter' }, other, other, other, other,
    { id: 50, kind: 'send', text: 'no 3' }, { id: 50, kind: 'esc' },
  ]);
  // A dictation puts its words in the field and sends nothing; its own keys are not the card's.
  await page.evaluate(() => { window.__mockInvokes.length = 0; window.__mockEmit('ask-phase', 'listening'); });
  await page.keyboard.press('Escape');
  await page.evaluate(() => { window.__mockEmit('edit-text', 'the second one'); window.__mockEmit('ask-phase', 'idle'); });
  await expect(panel.getByLabel('Your answer')).toHaveValue('no 3 the second one');
  expect(await presses()).toEqual([]);

  // AC-21, AC-22: the next question of the same ask, with an empty field; several can be picked.
  const several = { ...plans, text: line('Which files may it name?'), several: true, at: 2, of: 3, options: plans.options.map((o, i) => ({ ...o, picked: i !== 1 })) };
  await emit(asks(5, { held: true, question: several }));
  await expect(panel.locator('h2')).toHaveText('2 of 3 · Which files may it name?');
  await expect(panel.getByLabel('Your answer')).toHaveValue('');
  await expect(panel.locator('.hint')).toHaveText('1–3 Choose · ↵ Send · esc Answer none');
  await expect(panel.locator('.option[aria-pressed="true"]')).toHaveCount(2);
  await panel.locator('.option').nth(1).click();
  await panel.getByRole('button', { name: 'Send' }).click();
  await panel.getByRole('button', { name: 'Answer none' }).click();
  expect(await presses()).toEqual([{ id: 50, kind: 'pick', n: 2 }, { id: 50, kind: 'send', text: '' }, { id: 50, kind: 'refuse' }]);
  // What is typed goes in place of the picks; Enter on a button is that button's, never an answer sent.
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  await panel.getByLabel('Your answer').fill('All but one');
  await expect(panel.locator('.option[aria-pressed="true"]')).toHaveCount(0);
  await panel.getByRole('button', { name: 'Answer none' }).focus();
  await page.keyboard.press('Enter');
  expect(await presses()).toEqual([{ id: 50, kind: 'other' }, { id: 50, kind: 'refuse' }]);
  await panel.getByLabel('Your answer').fill('');
  // A pick redraws the card and leaves the keyboard where it is; a dictation's keys press no button.
  await panel.locator('.option').first().focus();
  await emit(asks(5, { held: true, question: { ...several, options: plans.options } }));
  await expect(panel.locator('.option[aria-pressed="true"]')).toHaveCount(0);
  await expect(panel.locator('.option').first()).toBeFocused();
  await expect(panel.getByRole('button', { name: 'Send' })).toBeDisabled();
  await expect(panel.locator('.hint')).toHaveText('1–3 Choose · esc Answer none');
  // WebKit gives a clicked button no keyboard: after the redraw what is typed goes to the field again.
  // Only on the Mac, where the app runs: on Linux the click does, so it is taken away there.
  await panel.locator('.option').first().evaluate((o) => o.blur());
  await panel.locator('.option').first().click();
  if (process.platform === 'linux') await panel.locator('.option').first().evaluate((o) => o.blur());
  await emit(asks(5, { held: true, question: several }));
  await page.keyboard.type('also');
  await expect(panel.getByLabel('Your answer')).toHaveValue('also');
  await panel.getByLabel('Your answer').fill('');
  await emit(asks(5, { held: true, question: { ...several, options: plans.options } }));
  await panel.locator('.option').first().focus();
  await page.evaluate(() => { window.__mockInvokes.length = 0; window.__mockEmit('ask-phase', 'listening'); });
  await page.keyboard.press('Enter');
  await page.keyboard.press('Space');
  await page.evaluate(() => window.__mockEmit('ask-phase', 'idle'));
  expect(await presses()).toEqual([]);
  // The image: two picked, the cursor in the field.
  await emit(asks(5, { held: true, question: several }));
  await panel.getByLabel('Your answer').focus();
  await expect(panel.locator('.option[aria-pressed="true"]')).toHaveCount(2);
  await expect(panel.locator('.hint')).toHaveText('1–3 Choose · ↵ Send · esc Answer none');
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-ask-several.png');

  // AC-23: no options, words alone: a digit is part of them.
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  await emit(asks(6, { held: true, question: { ...plans, options: [], text: line('How many days?') } }));
  await page.keyboard.type('10');
  await page.keyboard.press('Enter');
  expect((await presses()).at(-1)).toEqual({ id: 60, kind: 'send', text: '10' });
  // Another app takes the keyboard.
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  expect(await invoked(page, 'deep_ask_blur')).toEqual([{ id: 60 }]);

  // AC-25 to AC-27: a tool nobody listed. No button allows it.
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  const call = {
    server: 'own', tool: 'look', cut: false, seen: true, warning: null, may_allow: true,
    arguments: [line('"query": "invoice export"'), line('"folder": "/Users/sam/notes"', ['/Users/sam/notes'], ['a path'])],
  };
  // Before a click the card already says how it is allowed.
  await emit(asks(7, { call }, [shaped, claims, onward]));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(panel.locator('.hint')).toHaveText('Click to answer, then A allows once · esc Refuse');
  await expect(panel.locator('h2')).toHaveText('Let the agent use this tool once?');
  await expect(panel.getByText(claims)).toBeVisible();
  // R-71: the server's name in bold.
  await expect(panel.locator('.ask strong')).toHaveText(['own']);
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-ask-tool-unclicked.png');
  await emit(asks(7, { held: true, call }, [shaped, claims, onward]));
  await expect(panel.locator('.quiet')).toHaveText([shaped, 'What it sends']);
  await expect(panel.locator('.row')).toHaveText(['Serverown', 'Toollook']);
  await expect(panel.locator('.argument')).toHaveText(['"query": "invoice export"', '"folder": "/Users/sam/notes" · a path']);
  await expect(panel.locator('.hint')).toHaveText('Press A to allow once · ↵ or esc Refuse');
  await expect(panel.locator('.bar button')).toHaveText(['Refuse', 'Stop']);
  await page.keyboard.press('a');
  await page.keyboard.press('Meta+a');
  await page.keyboard.press('Enter');
  expect(await presses()).toEqual([{ id: 70, kind: 'allow' }, { id: 70, kind: 'other' }, { id: 70, kind: 'other' }, { id: 70, kind: 'enter' }]);
  // The button refuses, and an `a` held down is not a new press.
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  await panel.getByRole('button', { name: 'Refuse' }).click();
  await page.keyboard.down('a');
  await page.keyboard.down('a');
  await page.keyboard.up('a');
  expect(await presses()).toEqual([{ id: 70, kind: 'refuse' }, { id: 70, kind: 'allow' }, { id: 70, kind: 'other' }]);
  await page.evaluate(() => getSelection().removeAllRanges());
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-ask-tool.png');
  // The run's own Stop.
  await panel.getByRole('button', { name: 'Stop' }).click();
  expect(await invoked(page, 'card_draft_close')).toEqual([{ serial: 7 }]);

  // AC-28: cut arguments say so, and all of them can be reached once shown.
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  const long = Array.from({ length: 40 }, (_, i) => line(`"field ${i}": "${'word '.repeat(12)}"`));
  await emit(asks(8, { held: true, call: { ...call, cut: true, arguments: long.slice(0, 5) } }, [shaped, claims, onward]));
  await expect(panel.locator('.hint')).toHaveText('⌘K Show all · ↵ or esc Refuse');
  await panel.getByRole('button', { name: 'Show all' }).click();
  await page.keyboard.press('Meta+k');
  expect((await presses()).filter((p) => p.kind === 'more')).toHaveLength(2);
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-ask-cut.png');
  // Their end counts as read only once it has been in view.
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  await emit(asks(8, { held: true, call: { ...call, seen: false, arguments: long } }, [shaped, claims, onward]));
  await expect(panel.locator('.hint')).toHaveText('Scroll to the end, then A allows once · ↵ or esc Refuse');
  await settled(page);
  await expect(page).toHaveScreenshot('pill-deep-ask-unread.png');
  expect(await presses()).toEqual([]);
  // The click on Show all left no key dead: End reads to the end, and back.
  await page.keyboard.press('End');
  await expect.poll(async () => (await presses()).map((p) => p.kind).sort()).toEqual(['other', 'seen']);
  await page.keyboard.press('Home');
  await expect.poll(() => panel.locator('.ask').evaluate((box) => box.scrollTop)).toBe(0);
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  await panel.locator('.ask').hover();
  await page.mouse.wheel(0, 9000);
  await expect(panel.locator('.argument').last()).toBeInViewport({ ratio: 1 });
  await expect.poll(presses).toEqual([{ id: 80, kind: 'seen' }]);
  expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  expect(await layoutProblems(page)).toEqual([]);
  // Few enough to show uncut (8 lines, 400 characters), yet the last runs past the end of the card.
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  const wide = Array.from({ length: 8 }, (_, i) => line(`"${i}": "${'W'.repeat(43)}"`));
  await emit(asks(11, { held: true, call: { ...call, seen: false, arguments: wide } }, [shaped, claims, onward]));
  await expect(panel.locator('.argument')).toHaveCount(8);
  await expect(panel.locator('.quiet').first()).toBeInViewport({ ratio: 1 });
  await expect(panel.locator('.argument').last()).not.toBeInViewport({ ratio: 1 });
  await settled(page);
  expect(await presses()).toEqual([]);
  await page.keyboard.press('End');
  await expect.poll(async () => (await presses()).filter((p) => p.kind === 'seen')).toEqual([{ id: 110, kind: 'seen' }]);
  // And ones that fit are read as they show.
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  await emit(asks(12, { call: { ...call, seen: false } }, [shaped, claims, onward]));
  await expect.poll(presses).toEqual([{ id: 120, kind: 'seen' }]);

  // AC-29: words of the mail, and no A.
  await emit(asks(9, { held: true, call: { ...call, may_allow: false, warning: "This sends words from the mail, so you can't allow it. Refuse it and the agent goes on without it" } }, [shaped, claims, onward]));
  await expect(panel.locator('.hint')).toHaveText('↵ or esc Refuse');
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-ask-private.png');
});

// Spec 507 slice 7b (AC-77, AC-86; R-65): the card before a project's tool servers start. Each part of
// a command stands in marks of its own; no button allows, and `A` waits for the end of the card.
test('pill-deep-servers', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const panel = page.locator('#draft-panel');
  const emit = (c) => page.evaluate((c) => window.__mockEmit('card', c), c);
  const presses = async () => (await invoked(page, 'deep_ask_press')).map((p) => ({ id: p.id, ...p.press }));
  const card = (serial, held, servers) => draftPanel({
    serial, step: 'notice', title: 'Sample has 2 tool servers of its own', main: null, draft: null, working: 'deep', lines: [],
    ask: { id: serial * 10, held, question: null, call: null, servers },
  });
  const two = {
    servers: [
      { name: 'notes', does: 'runs a program:', parts: ['npx', '-y', 'notes-server', 'an-argument-of-some-length\\u{a}wiki connects to: https://wiki.example'], sets: ['MODE=x'] },
      { name: 'wiki', does: 'connects to:', parts: ['https://wiki.example/mcp'], sets: [] },
    ],
    not_used: [{ name: 'db', why: 'needs a key' }],
    not_read: "Nor any server you added to Claude Code for this project only: HyperMe doesn't read that file",
    after: [
      "If you turned one of these off in your own Claude Code settings, HyperMe can't tell",
      "A program can do anything you can do on this Mac, as soon as it starts. HyperMe decides which of its tools the agent may use, but can't see or stop what the program does by itself.",
      'If you allow them, every deep task in Sample starts them. HyperMe asks again if these lines change, not if the program behind them does.',
    ],
    seen: false, may_allow: true,
  };
  // The page alone tells that the end was in view; the card is then drawn again as read, as Rust does.
  const toldSeen = async (serial) => (await presses()).some((p) => p.id === serial * 10 && p.kind === 'seen');
  const read = async (serial, held, servers) => {
    await expect.poll(() => toldSeen(serial)).toBe(true);
    await emit(card(serial, held, { ...servers, seen: true }));
  };
  // All of this one shows, so it is read as it stands. Until the page has told it, no hint offers A.
  await emit(card(5, false, two));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(panel.locator('.hint')).toHaveText('Click to answer, then scroll down for A · esc Cancel');
  await read(5, false, two);
  expect(await panel.locator('.ask').evaluate((el) => el.scrollTop)).toBe(0);
  await expect(panel.locator('.hint')).toHaveText('Click to answer, then A allows · esc Cancel');
  await expect(panel.locator('.server').first().locator('.part')).toHaveText(['npx', '-y', 'notes-server', 'an-argument-of-some-length\\u{a}wiki connects to: https://wiki.example', 'MODE=x']);
  // AC-86: one box for each part, however many lines it takes: a second box would read as a line of ours.
  const boxes = await panel.locator('.part').evaluateAll((parts) => parts.map((part) => ({ boxes: part.getClientRects().length, height: part.offsetHeight })));
  expect(boxes.map((part) => part.boxes)).toEqual(boxes.map(() => 1));
  expect(boxes[3].height).toBeGreaterThan(boxes[0].height);
  await expect(panel.locator('.bar button')).toHaveText(['Start without them', 'Cancel']);
  await expect(panel.locator('a')).toHaveCount(0);
  await page.keyboard.press('a');
  expect((await presses()).filter((p) => p.kind !== 'seen')).toEqual([]);
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-servers-unclicked.png');
  await panel.locator('.server').first().click();
  expect(await invoked(page, 'deep_ask_hold')).toEqual([{ id: 50 }]);

  // Longer than the panel: its end counts as read only once it has been in view.
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  const many = { ...two, servers: Array.from({ length: 12 }, (_, i) => ({ ...two.servers[0], name: `notes${i}` })) };
  await emit(card(6, true, many));
  await expect(panel.locator('.hint')).toHaveText('Scroll down for A · ↵ Without them · esc Cancel');
  await settled(page);
  expect(await presses()).toEqual([]);
  // One point short of its last line is not its end.
  const last = await panel.locator('.ask').evaluate((el) => {
    const line = el.querySelector('.end').previousElementSibling.getBoundingClientRect().bottom;
    el.scrollTo(0, Math.floor(line - el.getBoundingClientRect().bottom) - 1);
    return el.scrollTop;
  });
  expect(last).toBeGreaterThan(0);
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  expect(await toldSeen(6)).toBe(false);
  await page.keyboard.press('End');
  await expect.poll(async () => (await presses()).map((p) => p.kind).sort()).toEqual(['other', 'seen']);
  await read(6, true, many);
  await expect(panel.locator('.hint')).toHaveText('A Allow and start · ↵ Without them · esc Cancel');

  await emit(card(7, true, two));
  await read(7, true, two);
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  await expect(panel.locator('.hint')).toHaveText('A Allow and start · ↵ Without them · esc Cancel');
  await page.keyboard.press('a');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Escape');
  await panel.getByRole('button', { name: 'Start without them' }).click();
  expect((await presses()).map((p) => p.kind)).toEqual(['allow', 'enter', 'esc', 'refuse']);
  // Enter on Cancel cancels: it does not start the run without them.
  await panel.getByRole('button', { name: 'Cancel' }).focus();
  await page.keyboard.press('Enter');
  expect(await invoked(page, 'card_draft_close')).toEqual([{ serial: 7 }]);
  expect((await presses()).map((p) => p.kind)).toEqual(['allow', 'enter', 'esc', 'refuse', 'other']);
  await page.evaluate(() => document.activeElement.blur());
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-servers.png');

  // R-67: the start card's own button for them.
  await emit(draftPanel({ serial: 8, step: 'confirm', title: 'Deep task · Sample', main: 'Start', more: 'Tool servers', draft: null, lines: ['Runs in your Claude Code', 'Counts against your Claude plan', 'Up to 10 min, or 20 if it asks you something', 'Also starts notes and wiki, which you allowed'] }));
  await holdsKeys(page, '↵ Start · ⌘K Tool servers · esc Close');
  await panel.getByRole('button', { name: 'Tool servers' }).click();
  expect(await invoked(page, 'card_command_more')).toEqual([{ serial: 8 }]);
  await settled(page);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('pill-deep-start-servers.png');
});

// Spec 577 AC-2 (R-2; answer 4): each of the nine Draft states renders in the draft panel with
// today's words (mail_draft.rs builders), its words at the top of the middle and the bar in its
// place; the failed state's line is red with Retry as the accent button; drafts off has a plain
// button. The preview and the Edit form are the two tests above.
test('pill-draft-panel-states', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const panel = page.locator('#draft-panel');
  const state = (serial, title, lines, main, over = {}) => ({ ...draftPanel({ serial, title, lines, main, draft: null, step: main ? 'confirm' : 'notice', ...over }) });
  const states = [
    state(10, 'Writing a draft…', [], null, { working: 'writing' }),
    state(11, 'Read this thread?', ['Mail · personal', 'Its last three messages go to your answers model'], 'Read'),
    state(12, 'Saving…', [], null, { working: 'saving' }),
    state(13, 'Draft saved in Gmail · personal', ['To delete it, delete it in Gmail'], 'Open in Gmail'),
    state(14, 'Turn on drafts for personal', ["Drafts need their switch on the account's page"], 'Open', { tone: 'quiet' }),
    state(15, 'Took too long', ['The draft was not written in time'], 'Retry', { tone: 'failed' }),
    state(16, 'Nothing was saved', [], null),
  ];
  for (const view of states) {
    await page.evaluate((c) => window.__mockEmit('card', c), view);
    await expect(panel.locator('header h1')).toHaveText(view.title);
    await expect(panel.locator('.state .state-line')).toHaveText(view.lines);
    await expect(panel.locator('.bar .end button')).toHaveText('Close');
    expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
    expect(await layoutProblems(page), view.title).toEqual([]);
  }
  // Writing and Saving: the bar is there, disabled, and Close ends the Draft. R-13a: Close sends
  // the state's serial, so it closes only that state, never a card that took the panel since.
  await page.evaluate((c) => window.__mockEmit('card', c), states[0]);
  for (const name of ['Save', 'Edit', 'More']) await expect(panel.getByRole('button', { name, exact: true })).toBeDisabled();
  await panel.getByRole('button', { name: 'Close' }).click();
  expect(await invoked(page, 'card_draft_close')).toEqual([{ serial: 10 }]);
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('card_dismiss');
  // Drafts off: its button is a plain one.
  await page.evaluate((c) => window.__mockEmit('card', c), states[4]);
  await expect(panel.getByRole('button', { name: 'Open' })).not.toHaveClass(/primary/);
  // Read first: its yes is the accent button and sends the state's serial.
  await page.evaluate((c) => window.__mockEmit('card', c), states[1]);
  await expect(panel.getByRole('button', { name: 'Read' })).toHaveClass(/primary/);
  await panel.getByRole('button', { name: 'Read' }).click();
  expect(await invoked(page, 'card_command_main')).toEqual([{ serial: 11 }]);
  // Failed: the line in red, Retry the accent button.
  await page.evaluate((c) => window.__mockEmit('card', c), states[5]);
  await expect(panel.getByRole('button', { name: 'Retry' })).toHaveClass(/primary/);
  const red = await panel.evaluate((el) => {
    const probe = document.createElement('span');
    probe.style.color = 'var(--color-red-text)';
    el.append(probe);
    const want = getComputedStyle(probe).color;
    probe.remove();
    return [getComputedStyle(el.querySelector('.state-line')).color, want];
  });
  expect(red[0]).toBe(red[1]);
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(panel.locator('footer .hint')).toHaveText('↵ Retry · esc Close');
  await settled(page);
  await expect(page).toHaveScreenshot('pill-draft-panel-failed.png');
});

// Issue #654 AC-1 (owner, 8 December 2026, "Yes, say so"): when the mail needs no reply, the draft
// panel says so under the reply's title (#652), plainly, with no Save and Close alone; Close sends
// the state's serial (card_draft_close). Invented data.
test('pill-draft-panel-no-reply', async ({ page }) => {
  await open(page, 'pill.html', { width: 420, height: 520 });
  const panel = page.locator('#draft-panel');
  const view = draftPanel({ serial: 21, title: 'Reply to Lumen Notes', lines: ['This mail needs no reply'], main: null, step: 'notice', draft: null });
  await page.evaluate((c) => window.__mockEmit('card', c), view);
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(panel.locator('header h1')).toHaveText('Reply to Lumen Notes');
  await expect(panel.locator('.state .state-line')).toHaveText(['This mail needs no reply']);
  await expect(panel.locator('.bar button')).toHaveText(['Close']);
  await expect(panel.getByRole('button', { name: /Save/ })).toHaveCount(0);
  await expect(panel.locator('footer .hint')).toHaveText('esc Close');
  const plain = await panel.evaluate((el) => {
    const probe = document.createElement('span');
    probe.style.color = 'var(--color-label)';
    el.append(probe);
    const want = getComputedStyle(probe).color;
    probe.remove();
    return [getComputedStyle(el.querySelector('.state-line')).color, want];
  });
  expect(plain[0]).toBe(plain[1]);
  expect(await panel.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  expect(await layoutProblems(page)).toEqual([]);
  await settled(page);
  await expect(page).toHaveScreenshot('pill-draft-panel-no-reply.png');
  await panel.getByRole('button', { name: 'Close' }).click();
  expect(await invoked(page, 'card_draft_close')).toEqual([{ serial: 21 }]);
  expect(await page.evaluate(() => window.__mockCalls)).not.toContain('card_dismiss');
});

// Spec 232 slice B4 (AC-15, R-27 to R-30): the event's preview card shows What, When, Calendar,
// Where and each clash as plain text (a title from someone else's invitation never becomes
// markup), ↵ Add to calendar; a retry says first, in the attention colour, that it may already
// be there; the done card offers Open and says how to undo. Invented data.
test('pill-event-card', async ({ page }) => {
  const card = (over) => ({
    kind: 'command', serial: 7, step: 'confirm', title: 'New event in Google · personal',
    lines: [
      'What: Lunch with Sam', 'When: Thu 3 Dec, 13:00–13:30', 'Calendar: personal',
      'Where: Casa Pepe', 'Overlaps with "<b>Design review</b>" 13:15',
    ],
    options: [], main: 'Add to calendar', second: null, attention: null, similar: [], note: null, draft: null,
    ...over,
  });
  // 206 pt is pill.rs `Card::size` for five lines: 2 × 20 pt padding, the title, the lines, the keys.
  await open(page, 'pill.html', { width: 360, height: 40 + 24 + 5 * 20 + 42 });
  await page.evaluate((c) => window.__mockEmit('card', c), card({}));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#card .line').nth(4)).toHaveText('Overlaps with "<b>Design review</b>" 13:15');
  await expect(page.locator('#card b')).toHaveCount(0);
  await expect(page.locator('#card .keys button.main')).toHaveText('Add to calendar↵');
  expect(await page.evaluate(() => document.querySelector('#card').scrollHeight - document.querySelector('#card').clientHeight)).toBe(0);
  await expect(page).toHaveScreenshot('pill-event-card.png');
  expect(await layoutProblems(page)).toEqual([]);
  await page.locator('#card button.main').click();
  expect(await page.evaluate(() => window.__mockInvokes.filter((i) => i.cmd === 'card_command_main').map((i) => i.args.serial))).toEqual([7]);

  // R-30: a retry from the Commands page, its warning first in the attention colour.
  await page.setViewportSize({ width: 360, height: 40 + 24 + 6 * 20 + 42 });
  await page.evaluate((c) => window.__mockEmit('card', c), card({
    lines: ['This event may already be on your calendar', ...card({}).lines], attention: 0,
  }));
  await expect(page.locator('#card .line.attention')).toHaveText('This event may already be on your calendar');
  expect(await page.evaluate(() => document.querySelector('#card').scrollHeight - document.querySelector('#card').clientHeight)).toBe(0);
  await expect(page).toHaveScreenshot('pill-event-card-retry.png');

  // R-29: added, with Open and the undo line.
  await page.setViewportSize({ width: 360, height: 40 + 24 + 2 * 20 + 42 });
  await page.evaluate((c) => window.__mockEmit('card', c), card({
    serial: 8, title: 'Added to your calendar', main: 'Open',
    lines: ['Calendar: personal', 'To undo it, open it and delete it in Google Calendar'],
  }));
  await page.evaluate(() => window.__mockEmit('card-keys', 'held'));
  await expect(page.locator('#card .keys button.main')).toHaveText('Open↵');
  expect(await page.evaluate(() => document.querySelector('#card').scrollHeight - document.querySelector('#card').clientHeight)).toBe(0);
  await expect(page).toHaveScreenshot('pill-event-card-added.png');
  expect(await layoutProblems(page)).toEqual([]);
});

// Spec 1293: Meetings, with invented calls only. `home_sections` lists it only on
// macOS 26 or later (home.rs), so the checks add it. `window.__meeting` is what the store has now.
const meeting = (over = {}) => ({
  id: 'm1', title: 'Garden plan', started_ms: Date.UTC(2026, 10, 27, 8, 0), lasted: 1500, state: 'notes', sign: '', to_delete: false, not_deleted: false, asks_again: false,
  notes_by_themselves: true, switch_blocked: '', button: [], no_server: false, only_here: false, sound_gone: false, sound_left: false, has_sound: true, worthless: '',
  steps: [
    { step: 'read', state: 'done', by: 'Apple', service: 'apple', older: false, left_out: 0 },
    { step: 'notes', state: 'done', by: 'Groq', service: 'groq', older: false, left_out: 0 },
  ],
  lines: [
    { id: 1, kind: 'summary', text: 'The garden opens in spring.', owner: '', mine: false, due: '', due_said: '', accepted: false, quotes: [{ turn: 12, words: '', side: 'them', at: 65000, heard: '' }] },
    { id: 2, kind: 'decision', text: 'Plant tomatoes.', owner: '', mine: false, due: '', due_said: '', accepted: false, quotes: [{ turn: 12, words: 'we plant tomatoes', side: 'them', at: 65000, heard: '' }] },
    { id: 3, kind: 'open', text: 'Buy the seeds', owner: 'Me', mine: true, due: '2026-12-01', due_said: 'Tuesday', accepted: false, quotes: [{ turn: 11, words: 'I will buy the seeds', side: 'me', at: 5000, heard: '' }] },
    { id: 4, kind: 'open', text: 'Bring 15 pots', owner: '', mine: false, due: '', due_said: '', accepted: false, quotes: [{ turn: 99, words: 'bring 15 pots', side: 'them', at: 70000, heard: 'bring 50 pots' }] },
  ],
  sides: [{ side: 'me', had: 'words' }, { side: 'them', had: 'words' }], gaps: [], not_read: false, tried: [], tried_in: '', never_read: false, language: 'en',
  turns: [{ id: 11, side: 'me', at: 5000, words: 'I will buy the seeds.' }, { id: 12, side: 'them', at: 65000, words: 'Yes, we plant tomatoes.' }],
  ...over,
});
const groq = { provider: 'groq', model: 'example-model', endpoint: 'https://api.example/v1', name: 'Groq', on_this_mac: false, card_named: '' };
const claude = { ...groq, provider: 'anthropic', endpoint: 'https://api.other.example/v1', name: 'Anthropic', card_named: 'Groq' };
const unmade = { state: 'text', lines: [], notes_by_themselves: false, steps: [meeting().steps[0]], button: [groq] };

async function openMeetings(page, view = meeting(), hash = 'meetings/m1', list = []) {
  await page.addInitScript(({ view, list }) => {
    window.__meeting = view;
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'meetings', title: 'Meetings', page: 'home.html', shortcut: '⌘2' },
      ],
      meetings_list: list,
      meetings_page: ({ id }) => ({ ...structuredClone(window.__meeting), id }),
      meetings_accept: true, meetings_remove: true, meetings_put_back: true, meetings_make_mine: true, meetings_switch_notes: true, meetings_delete: true,
      meetings_read_again: 'ran', meetings_change_language: 'ran', meetings_make_notes: 'ran',
    };
  }, { view, list });
  await open(page, `home.html#${hash}`, { width: 1100, height: 900 });
}
const sent = (page, cmd) => page.evaluate((cmd) => window.__mockInvokes.filter((c) => c.cmd === cmd).map((c) => c.args), cmd);
const refreshMeeting = (page, over) =>
  page.evaluate((over) => {
    window.__meeting = { ...window.__meeting, ...over };
    window.__mockEmit('home://refresh', 'meetings');
  }, over);

// AC-19: the list by day, each with its state in words, one still recording too; a click opens it.
test('meetings-list', async ({ page }) => {
  const at = (day, hour) => Date.UTC(2026, 10, day, hour, 0);
  await openMeetings(page, meeting(), 'meetings', [
    { id: 'm3', title: 'Call, 09:20', started_ms: at(27, 8), lasted: 0, state: 'recording' },
    { id: 'm2', title: 'Seeds', started_ms: at(27, 7), lasted: 1500, state: 'notes' },
    { id: 'm1', title: 'Garden plan', started_ms: at(26, 7), lasted: 45, state: 'read_failed' },
  ]);
  const list = page.locator('#page-meetings');
  await expect(list.locator('h2')).toHaveText(['Today', 'Yesterday']);
  await expect(list.locator('.meeting .tag')).toHaveText(['Recording', 'Notes ready', 'Could not be read']);
  await expect(list.locator('[data-id="m2"]')).toContainText('25 min');
  expect(await layoutProblems(page)).toEqual([]);
  expect(await sent(page, 'meetings_page')).toEqual([]);
  await list.locator('[data-id="m2"]').click();
  await expect(page.locator('#page-meeting h1')).toHaveText('Garden plan');
  expect(await sent(page, 'meetings_page')).toEqual([{ id: 'm2' }]);
});

// AC-14 (R-22): what Home plays would be recorded, so when a meeting begins what plays stops, Play is
// off on the row and in the details, by key too, and one line says why. It comes back at the end.
test('meetings-hold-the-player', async ({ page }) => {
  await silentAudio(page);
  await page.addInitScript(() => {
    window.__mockOverrides = {
      home_sections: [
        { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
        { id: 'history', title: 'History', page: 'home.html', shortcut: '⌘2' },
        { id: 'meetings', title: 'Meetings', page: 'home.html', shortcut: '⌘3' },
      ],
      meetings_list: [],
    };
  });
  await open(page, 'home.html#history');
  const meetingIs = (state) =>
    page.evaluate((state) => {
      window.__mockOverrides.meetings_list = [{ id: 'm1', title: 'Garden plan', started_ms: Date.now(), lasted: 0, state }];
      window.__mockEmit('home://refresh', 'meetings');
    }, state);
  const why = 'Nothing plays while a meeting is recorded, or it would be in the recording.';
  const row = page.locator('.row[data-id="3"]');
  await expect(page.locator('#held')).toHaveCount(0);
  await row.hover();
  await row.getByRole('button', { name: 'Play' }).click();
  await expect(row.getByRole('button', { name: 'Pause' })).toBeVisible();

  await meetingIs('recording');
  await expect(row.getByRole('button', { name: 'Play' })).toBeDisabled();
  await expect(page.locator('#held')).toHaveText(why);
  expect(await layoutProblems(page)).toEqual([]);

  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Space');
  const details = page.locator('#details');
  await expect(details.locator('.player button')).toBeDisabled();
  await expect(details.locator('input[type="range"]')).toBeDisabled();
  await expect(details.getByRole('status')).toHaveText(why);
  await page.keyboard.press('Alt+Meta+ArrowRight');
  await expect(details.locator('.clock')).toHaveText('0:00 / 0:12');
  await expect(details.locator('.player button')).toHaveAttribute('aria-label', 'Play');
  expect(await layoutProblems(page, '.sheet')).toEqual([]);

  await meetingIs('to_read');
  await expect(details.getByRole('status')).toHaveCount(0);
  const play = details.locator('.player button');
  await play.focus();
  await page.keyboard.press('Space');
  await expect(play).toHaveAttribute('aria-label', 'Pause');

  // The key that has just played it: the focus was on the button when the recording began.
  await meetingIs('recording');
  await expect(play).toHaveAttribute('aria-label', 'Play');
  // The focus leaves Play, which is off, and no other button takes it: the first one is Delete, and
  // the same key would press it and close the details.
  const focused = () => page.evaluate(() => document.activeElement?.getAttribute('aria-label') ?? document.activeElement?.textContent.trim());
  await expect.poll(focused).toBe('Dictation details');
  // Another app comes to the front and leaves again: the window tells the element that has the focus.
  await page.evaluate(() => document.activeElement.dispatchEvent(new FocusEvent('blur')));
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => setTimeout(done, 50))));
  expect(await focused()).toBe('Dictation details');
  await page.keyboard.press('Space');
  await page.keyboard.press('Enter');
  await expect(details).toBeVisible();
  // Settings opens over the details and closes: the keys press nothing then either.
  await page.keyboard.press('Meta+,');
  await expect(page.locator('.settings')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('.settings')).toHaveCount(0);
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => setTimeout(done, 50))));
  expect(await focused()).not.toBe('Delete');
  await page.keyboard.press('Space');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Alt+Meta+ArrowRight');
  await expect(details.locator('.clock')).toHaveText('0:00 / 0:12');
  await expect(play).toHaveAttribute('aria-label', 'Play');
  // From there Tab goes on in the sheet.
  await page.keyboard.press('Tab');
  await expect(details.getByRole('button', { name: 'Delete' })).toBeFocused();
});

// R-22: with Meetings off, as before macOS 26, Home asks nothing about meetings and plays.
test('meetings-off-leave-the-player', async ({ page }) => {
  await silentAudio(page);
  await open(page, 'home.html#history');
  await page.evaluate(() => window.__mockEmit('home://refresh', 'meetings'));
  const row = page.locator('.row[data-id="3"]');
  await row.hover();
  await row.getByRole('button', { name: 'Play' }).click();
  await expect(row.getByRole('button', { name: 'Pause' })).toBeVisible();
  await expect(page.locator('#held')).toHaveCount(0);
  expect(await sent(page, 'meetings_list')).toEqual([]);
});

// AC-19: with no meetings the page says so.
test('meetings-empty', async ({ page }) => {
  await openMeetings(page, meeting(), 'meetings');
  await expect(page.locator('#page-meetings .empty')).toContainText('No meetings yet.');
});

// AC-38: while it records the page has its time, the sign's words, Stop and the switch.
test('meeting-recording', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [], sign: "I can't hear the others yet" }));
  const box = page.locator('#recording');
  await expect(box.locator('.clock')).toHaveText('30:00');
  await expect(box).toContainText("I can't hear the others yet");
  await expect(page.getByRole('button', { name: 'Delete…' })).toHaveCount(0);
  await refreshMeeting(page, { notes_by_themselves: false });
  await page.evaluate(() => { window.__mockInvokes.length = 0; });
  await expect(box.getByRole('switch')).not.toBeChecked();
  await box.getByRole('switch').click();
  expect(await sent(page, 'meetings_switch_notes')).toEqual([{ id: 'm1', on: true }]);
  await box.getByRole('button', { name: 'Stop', exact: true }).click();
  expect(await sent(page, 'meetings_stop')).toEqual([{ id: 'm1', asks: false }]);
});

// AC-30 (6.2b): live text opens only on a press; each side's words show in the order they were said,
// those that may change give their place to the next, what a hold took away goes, and all of it goes
// when it is hidden or the recording ends. It asks only for what it does not have.
test('meeting-live-text', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [] }));
  const them = { side: 'them', start_ms: 2000, words: 'We start on Monday.' };
  const me = { side: 'me', start_ms: 4000, words: 'That works <b>for me</b>.' };
  await page.evaluate(() => {
    window.__live = { epoch: 3, settled: [], changing: [], note: 'Catching up with the call…' };
    window.__mockOverrides.meetings_live = ({ epoch, has }) => {
      const { settled, ...rest } = window.__live;
      return { ...rest, lines: settled.slice(epoch === rest.epoch ? has : 0) };
    };
  });
  const says = (over) => page.evaluate((over) => { Object.assign(window.__live, over); }, over);
  const lines = page.locator('#live li');
  const show = page.getByRole('button', { name: 'Show live text' });
  await expect(show).toBeVisible();
  expect(await sent(page, 'meetings_live')).toEqual([]);
  await show.click();
  await expect(page.locator('#live')).toHaveText('Catching up with the call…');

  // His settled first, though they spoke before.
  await says({ settled: [me], changing: [{ ...them, words: 'We star' }], note: '' });
  await expect(lines).toHaveText([/0:02\s*Others\s*We star$/, /0:04\s*Me\s*That works <b>for me<\/b>\.$/]);
  await expect(page).toHaveScreenshot('meeting-live-text.png');
  await says({ settled: [me, them], changing: [] });
  await expect(lines).toHaveText([/We start on Monday\.$/, /That works/]);
  await expect.poll(async () => (await sent(page, 'meetings_live')).at(-1)).toEqual({ id: 'm1', epoch: 3, has: 2 });
  await says({ epoch: 4, settled: [them], note: "The others' words are not shown for now." });
  await expect(lines).toHaveText([/We start on Monday\.$/]);
  await expect(page.locator('#live')).toContainText("The others' words are not shown for now.");

  await page.getByRole('button', { name: 'Hide live text' }).click();
  await expect(page.locator('#live')).toHaveCount(0);
  const asked = (await sent(page, 'meetings_live')).length;
  await page.waitForTimeout(700);
  expect((await sent(page, 'meetings_live')).length).toBe(asked);
  await show.click();
  await expect(lines).toHaveCount(1);
  await refreshMeeting(page, { state: 'text' });
  await expect(page.locator('#live')).toHaveCount(0);
});

// AC-30 (L-1): while its window cannot be seen it asks for nothing, so that nothing is read; what it
// has stays, and it asks for the rest at once when it is seen again, one question at a time.
test('meeting-live-text-hidden', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [] }));
  await page.evaluate(() => {
    window.__lines = [{ side: 'me', start_ms: 1000, words: 'Before.' }];
    window.__mockOverrides.meetings_live = ({ has }) => ({ epoch: 0, lines: window.__lines.slice(has), changing: [], note: '' });
  });
  const hide = (hidden) => page.evaluate((hidden) => {
    Object.defineProperty(document, 'hidden', { value: hidden, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  }, hidden);
  const asked = async () => (await sent(page, 'meetings_live')).length;
  await page.getByRole('button', { name: 'Show live text' }).click();
  const lines = page.locator('#live li');
  await expect(lines).toHaveCount(1);
  await hide(true);
  const before = await asked();
  await page.evaluate(() => { window.__lines.push({ side: 'them', start_ms: 5000, words: 'Meanwhile.' }); });
  await page.waitForTimeout(1000);
  expect(await asked()).toBe(before);
  await expect(lines).toHaveCount(1);
  await hide(false);
  await expect(lines).toHaveText([/Before\.$/, /Meanwhile\.$/]);
  expect((await sent(page, 'meetings_live'))[before]).toEqual({ id: 'm1', epoch: 0, has: 1 });

  // Hidden and seen again while a question has no answer: still one question.
  await page.evaluate(() => {
    window.__mockOverrides.meetings_live = () => new Promise((done) => (window.__answer = done));
  });
  await expect.poll(() => page.evaluate(() => !!window.__answer)).toBe(true);
  const open = await asked();
  await hide(true);
  await hide(false);
  await page.waitForTimeout(700);
  expect(await asked()).toBe(open);
});

// AC-30 (6.2b): it follows the last line, but not away from what the user scrolled up to read.
test('meeting-live-text-follows', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [] }));
  await page.evaluate(() => {
    window.__lines = Array.from({ length: 60 }, (_, n) => ({ side: n % 2 ? 'me' : 'them', start_ms: n * 1000, words: `Line ${n}` }));
    window.__mockOverrides.meetings_live = ({ has }) => ({ epoch: 0, lines: window.__lines.slice(has), changing: [], note: '' });
  });
  await page.getByRole('button', { name: 'Show live text' }).click();
  const box = page.getByRole('region', { name: 'Live text' });
  const more = (n) => page.evaluate((n) => { window.__lines.push({ side: 'me', start_ms: n * 1000, words: `Line ${n}` }); }, n);
  await expect(box.getByText('Line 59', { exact: true })).toBeInViewport();
  await more(60);
  await expect(box.getByText('Line 60', { exact: true })).toBeInViewport();
  await box.evaluate((box) => { box.scrollTop = 0; });
  await more(61);
  await expect(box.getByText('Line 61', { exact: true })).toHaveCount(1);
  await expect(box.getByText('Line 0', { exact: true })).toBeInViewport();
});

// AC-38: with cleanup Off the switch cannot be turned on, and the page says why.
test('meeting-switch-blocked', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [], notes_by_themselves: false, switch_blocked: 'press' }));
  await expect(page.locator('#recording').getByRole('switch')).toBeDisabled();
  await expect(page.locator('#recording')).toContainText('nobody reads the text by itself');
});

// AC-38 (R-21): Stop and delete closes the recording first and then asks; Esc keeps the meeting,
// and only then its steps go on. Nothing is deleted without the second press.
test('meeting-stop-and-delete', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [] }));
  await page.evaluate((closed) => {
    window.__mockOverrides.meetings_stop = () => ((window.__meeting = closed), null);
  }, meeting({ ...unmade, state: 'to_read', turns: [] }));
  await page.getByRole('button', { name: 'Stop and delete' }).click();
  const question = page.getByRole('dialog', { name: 'Delete meeting' });
  await expect(question).toContainText('The recording has stopped.');
  await expect(question.getByRole('button', { name: 'Keep' })).toBeFocused();
  expect(await edgeProblems(page)).toEqual([]);
  expect(await sent(page, 'meetings_stop')).toEqual([{ id: 'm1', asks: true }]);
  expect(await sent(page, 'meetings_keep')).toEqual([]);
  const loads = (await sent(page, 'meetings_page')).length;
  await page.keyboard.press('Escape');
  await expect(question).toHaveCount(0);
  expect(await sent(page, 'meetings_keep')).toEqual([{ id: 'm1' }]);
  await expect.poll(async () => (await sent(page, 'meetings_page')).length).toBe(loads + 1);
  expect(await sent(page, 'meetings_delete')).toEqual([]);
});

// AC-38 (R-21): a recorder that does not answer in time may still close the meeting, so the question
// shows all the same, without saying that it stopped, and Keep lets the steps go on.
test('meeting-stop-and-delete-late', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [] }));
  await page.evaluate(() => {
    window.__mockOverrides.meetings_stop = () => Promise.reject('The recording did not answer in time.');
  });
  await page.getByRole('button', { name: 'Stop and delete' }).click();
  const question = page.getByRole('dialog', { name: 'Delete meeting' });
  await expect(question).toBeVisible();
  await expect(question).not.toContainText('The recording has stopped.');
  await expect(page.getByText('The recording did not answer in time.')).toBeVisible();
  expect(await sent(page, 'meetings_keep')).toEqual([]);
  await question.getByRole('button', { name: 'Keep' }).click();
  await expect.poll(() => sent(page, 'meetings_keep')).toEqual([{ id: 'm1' }]);
});

// AC-38 (R-21): Delete while the recorder still hangs. The page stays, says in words that the meeting
// will be deleted, and offers only Keep; leaving it does not take the Delete back.
test('meeting-delete-waits-for-the-recorder', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [] }));
  await page.evaluate(() => {
    window.__mockOverrides.meetings_stop = () => Promise.reject('The recording did not answer in time.');
    window.__mockOverrides.meetings_delete = () => ((window.__meeting = { ...window.__meeting, to_delete: true }), false);
  });
  await page.getByRole('button', { name: 'Stop and delete' }).click();
  await page.getByRole('dialog', { name: 'Delete meeting' }).getByRole('button', { name: 'Delete meeting' }).click();
  const recording = page.locator('#recording');
  await expect(recording).toContainText('This meeting will be deleted when the recording has stopped.');
  await expect(recording.getByRole('button')).toHaveText(['Keep']);
  await expect(recording.getByRole('switch')).toHaveCount(0);
  expect(await layoutProblems(page)).toEqual([]);
  await page.evaluate(() => { location.hash = 'meetings'; });
  await expect(page.locator('#page-meetings')).toBeVisible();
  expect(await sent(page, 'meetings_delete')).toEqual([{ id: 'm1' }]);
  expect(await sent(page, 'meetings_go_on')).toEqual([]);
});

// AC-38 (R-21): Keep while the recorder still hangs takes the Delete back, and Stop is there again.
test('meeting-delete-taken-back', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [], to_delete: true }));
  await page.evaluate(() => {
    window.__mockOverrides.meetings_keep = () => ((window.__meeting = { ...window.__meeting, to_delete: false }), null);
  });
  const recording = page.locator('#recording');
  await recording.getByRole('button', { name: 'Keep' }).click();
  await expect(recording.getByRole('button', { name: 'Stop', exact: true })).toBeVisible();
  expect(await sent(page, 'meetings_keep')).toEqual([{ id: 'm1' }]);
});

// AC-38 (R-21): a Delete that could not be done, at once or when a late recorder closed the meeting,
// is said in words, with Delete to try again and Keep to take it back.
for (const when of ['at-once', 'late']) {
  test(`meeting-not-deleted-${when}`, async ({ page }) => {
    await openMeetings(page, meeting(when === 'late' ? { state: 'recording', to_delete: true } : {}));
    await page.evaluate(() => {
      window.__mockOverrides.meetings_delete = () => {
        window.__meeting = { ...window.__meeting, to_delete: true, not_deleted: true };
        throw 'The disk is full.';
      };
      window.__mockOverrides.meetings_keep = () => ((window.__meeting = { ...window.__meeting, to_delete: false, not_deleted: false }), null);
    });
    const line = page.locator('#not-deleted');
    await expect(line).toHaveCount(0);
    if (when === 'late') {
      await refreshMeeting(page, { state: meeting().state, not_deleted: true });
    } else {
      await page.getByRole('button', { name: 'Delete…' }).click();
      await page.getByRole('button', { name: 'Delete meeting' }).click();
    }
    await expect(line).toContainText('This meeting could not be deleted yet.');
    await expect(line.getByRole('button')).toHaveText(['Delete', 'Keep']);
    expect(await layoutProblems(page)).toEqual([]);
    const before = (await sent(page, 'meetings_delete')).length;
    await line.getByRole('button', { name: 'Delete' }).click();
    await expect(page.locator('#notice')).toContainText('The disk is full.');
    expect((await sent(page, 'meetings_delete')).length).toBe(before + 1);
    await line.getByRole('button', { name: 'Keep' }).click();
    await expect(line).toHaveCount(0);
    expect(await sent(page, 'meetings_keep')).toEqual([{ id: 'm1' }]);
  });
}

// AC-38 (R-21): a Keep that could not be written down says so, and the meeting stays to be deleted.
test('meeting-keep-fails', async ({ page }) => {
  await openMeetings(page, meeting({ to_delete: true, not_deleted: true }));
  await page.evaluate(() => {
    window.__mockOverrides.meetings_keep = () => { throw 'This meeting could not be kept, so it is still to be deleted.'; };
  });
  const line = page.locator('#not-deleted');
  await line.getByRole('button', { name: 'Keep' }).click();
  await expect(page.locator('#notice')).toContainText('could not be kept');
  await expect(line).toBeVisible();
});

// AC-38 (R-21): a Delete that could not be written down while the recorder hangs is not said to be
// on its way.
test('meeting-delete-not-written', async ({ page }) => {
  await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [], to_delete: true, not_deleted: true }));
  const line = page.locator('#not-deleted');
  await expect(line).toContainText('This meeting could not be deleted yet.');
  await expect(line.getByRole('button')).toHaveText(['Delete', 'Keep']);
  await expect(page.locator('#recording')).not.toContainText('will be deleted');
  await expect(page.locator('#recording').getByRole('button')).toHaveCount(0);
  expect(await layoutProblems(page)).toEqual([]);
});

// AC-17 (R-21): HyperMe quit with that question open. The page asks it again with the same words, and
// Keep answers it. A look at the page while Keep is on its way does not ask once more.
test('meeting-asks-again-after-a-quit', async ({ page }) => {
  await openMeetings(page, meeting({ ...unmade, state: 'to_read', turns: [], asks_again: true }));
  const question = page.getByRole('dialog', { name: 'Delete meeting' });
  await expect(question).toContainText('The recording has stopped.');
  await expect(question.getByRole('button', { name: 'Keep' })).toBeFocused();
  await page.evaluate(() => {
    window.__mockOverrides.meetings_keep = () => new Promise((done) => (window.__finish = () => {
      window.__meeting = { ...window.__meeting, asks_again: false };
      done(null);
    }));
  });
  await question.getByRole('button', { name: 'Keep' }).click();
  await expect.poll(() => sent(page, 'meetings_keep')).toEqual([{ id: 'm1' }]);
  const loads = (await sent(page, 'meetings_page')).length;
  await refreshMeeting(page, {});
  await expect.poll(async () => (await sent(page, 'meetings_page')).length).toBe(loads + 1);
  await expect(question).toHaveCount(0);
  await page.evaluate(() => window.__finish());
  await expect.poll(async () => (await sent(page, 'meetings_page')).length).toBe(loads + 2);
  await expect(question).toHaveCount(0);
  expect(await sent(page, 'meetings_delete')).toEqual([]);
});

// AC-17 (R-21): a Keep that could not be written down says so and leaves the page usable; the next
// time the page opens it asks again. AC-8 (R-17): an update waits for that page, so each time it is
// left it says so, also when it was left before its answer came.
test('meeting-keep-not-written-asks-again', async ({ page }) => {
  await openMeetings(page, meeting({ ...unmade, state: 'to_read', turns: [], asks_again: true }));
  await page.evaluate(() => {
    window.__mockOverrides.meetings_keep = () => { throw 'This meeting could not be kept. HyperMe asks again when you open its page.'; };
  });
  const question = page.getByRole('dialog', { name: 'Delete meeting' });
  await question.getByRole('button', { name: 'Keep' }).click();
  await expect(page.locator('#notice')).toContainText('HyperMe asks again');
  await expect(question).toHaveCount(0);
  await page.evaluate(() => { location.hash = 'meetings'; });
  await expect(page.locator('#page-meetings')).toBeVisible();
  await expect.poll(() => sent(page, 'meetings_go_on')).toEqual([{ id: 'm1' }]);
  await page.evaluate(() => { location.hash = 'meetings/m1'; });
  await expect(question).toBeVisible();
  await page.evaluate(() => { location.hash = 'meetings'; });
  await expect.poll(async () => (await sent(page, 'meetings_go_on')).length).toBe(2);

  await page.evaluate(() => {
    window.__mockOverrides.meetings_page = () => new Promise((done) => (window.__finish = () => done(window.__meeting)));
    location.hash = 'meetings/m1';
  });
  await page.waitForFunction(() => window.__finish);
  await page.evaluate(() => { location.hash = 'meetings'; });
  await expect(page.locator('#page-meetings')).toBeVisible();
  await page.evaluate(() => window.__finish());
  await expect.poll(() => sent(page, 'meetings_go_on')).toEqual([{ id: 'm1' }, { id: 'm1' }, { id: 'm1' }]);
});

// AC-38 (R-21): leaving the page with that question open, or before it shows, deletes nothing, and
// the steps go on as after Keep.
for (const when of ['asked', 'stopping']) {
  test(`meeting-stop-and-delete-left-${when}`, async ({ page }) => {
    await openMeetings(page, meeting({ state: 'recording', lasted: 0, lines: [], turns: [] }));
    await page.evaluate((when) => {
      window.__mockOverrides.meetings_stop = () => (when === 'asked' ? null : new Promise((done) => (window.__finish = () => done(null))));
    }, when);
    await page.getByRole('button', { name: 'Stop and delete' }).click();
    if (when === 'asked') await expect(page.getByRole('dialog', { name: 'Delete meeting' })).toBeVisible();
    await page.evaluate(() => { location.hash = 'meetings'; });
    await expect(page.locator('#page-meetings')).toBeVisible();
    if (when === 'stopping') await page.evaluate(() => window.__finish());
    await expect.poll(() => sent(page, 'meetings_go_on')).toEqual([{ id: 'm1' }]);
    expect(await sent(page, 'meetings_delete')).toEqual([]);
  });
}

// AC-19 (R-54): the page follows the steps while the command of the press has not returned: the
// text shows as soon as it is there, with the notes still being made.
test('meeting-follows-the-steps', async ({ page }) => {
  const [read, notes] = meeting().steps;
  const at = (r, n) => ({ steps: [{ ...read, state: r }, { ...notes, state: n }] });
  const { lines, turns } = meeting();
  await openMeetings(page, meeting({ state: 'to_read', lines: [], turns: [], ...at('waiting', 'waiting') }));
  const steps = page.locator('#steps');
  await page.evaluate(() => { window.__mockOverrides.meetings_read_again = () => new Promise(() => {}); });
  await expect(steps).toContainText('The sound has not been read yet.');
  await page.getByRole('button', { name: 'Read it now' }).click();
  await expect(steps).toContainText('Reading the sound on this Mac…');
  await refreshMeeting(page, { state: 'reading', ...at('running', 'waiting') });
  await expect(steps).toContainText('Reading the sound on this Mac…');
  await refreshMeeting(page, { state: 'making_notes', turns, ...at('done', 'running') });
  await expect(steps).toContainText('Making the notes…');
  await expect(steps).not.toContainText('Reading the sound');
  await expect(page.locator('#turns li')).toHaveCount(2);
  await refreshMeeting(page, { state: 'notes', lines, ...at('done', 'done') });
  await expect(page.locator('#summary')).toContainText('The garden opens in spring.');
  await expect(steps).not.toContainText('Making the notes…');
});

// AC-12 (R-19, R-43): the page changes the language and reads this meeting again, once for a double
// press; with the sound gone it is not offered.
test('meeting-change-language', async ({ page }) => {
  await openMeetings(page);
  await expect(page.locator('#language')).toContainText('Language: English');
  await page.evaluate(() => { window.__mockOverrides.meetings_change_language = () => new Promise(() => {}); });
  await page.getByRole('button', { name: 'Read it in Spanish' }).evaluate((b) => { b.click(); b.click(); });
  await expect(page.locator('#steps')).toContainText('Reading the sound on this Mac…');
  expect(await sent(page, 'meetings_change_language')).toEqual([{ id: 'm1', language: 'es' }]);
  await refreshMeeting(page, { language: 'es' });
  await expect(page.locator('#language')).toContainText('Language: Spanish');
  await refreshMeeting(page, { sound_gone: true });
  await expect(page.locator('#language')).toHaveCount(0);
});

// 1356: with a text there, a reading that fails promises nothing about how long the sound stays.
test('meeting-sound-not-promised', async ({ page }) => {
  const [read, notes] = meeting().steps;
  await openMeetings(page, meeting({ steps: [{ ...read, state: 'failed' }, notes] }));
  await expect(page.locator('#not-read')).toContainText('The sound could not be read.');
  await expect(page.locator('#not-read')).not.toContainText('is kept');
});

// AC-25: an Undo that fails stays on offer.
test('meeting-undo-fails', async ({ page }) => {
  await openMeetings(page);
  await page.locator('[data-item="4"]').getByRole('button', { name: 'Remove' }).click();
  await page.evaluate(() => { window.__mockOverrides.meetings_put_back = () => { throw 'The disk is full.'; }; });
  await page.locator('#removed').getByRole('button').click();
  await expect(page.locator('#notice')).toContainText('The disk is full.');
  await expect(page.locator('#removed')).toContainText('Bring 15 pots');
  await page.evaluate(() => { window.__mockOverrides.meetings_put_back = true; });
  await page.locator('#removed').getByRole('button').click();
  await expect(page.locator('#removed')).toHaveCount(0);
});

// R-42: a delete is asked first and takes the meeting of this page, then the list shows.
test('meeting-delete', async ({ page }) => {
  await openMeetings(page, meeting({ worthless: 'short' }));
  await expect(page.locator('#worthless')).toContainText('under 20 seconds');
  await page.locator('#worthless').getByRole('button', { name: 'Delete…' }).click();
  expect(await sent(page, 'meetings_delete')).toEqual([]);
  await page.getByRole('button', { name: 'Delete meeting' }).click();
  await expect(page.locator('#page-meetings')).toBeVisible();
  expect(await sent(page, 'meetings_delete')).toEqual([{ id: 'm1' }]);
  expect(await sent(page, 'meetings_go_on')).toEqual([]);
});

// AC-22: summary, decisions, open items with whose, then the text; a line opens its turn, one of
// an older reading does not, and other raw words show beside the quote (R-33).
test('meeting-notes', async ({ page }) => {
  await openMeetings(page);
  const body = page.locator('#page-meeting');
  await expect(body.locator('h2')).toHaveText(['Summary', 'Decisions', 'Your open items', 'Other open items', 'Text']);
  await expect(body.locator('[data-item="3"] .facts')).toHaveText(/^Me · due Tue,? 1 Dec$/);
  await expect(body.locator('[data-item="4"]')).toContainText('Not clear whose');
  await expect(body.locator('[data-item="4"]')).toContainText('Heard as: bring 50 pots');
  await expect(body.locator('[data-item="4"] .quote button')).toHaveCount(0);
  await expect(body.locator('#turns li')).toHaveText([/0:05\s*Me\s*I will buy the seeds\./, /1:05\s*Others\s*Yes, we plant tomatoes\./]);
  await body.locator('[data-item="2"] .quote button').click();
  await expect(body.locator('#turn-12')).toHaveClass(/shown/);
  await expect(body).toContainText('Notes by Groq.');
  expect(await layoutProblems(page)).toEqual([]);
});

// What people said is text: markup in a title, a turn, a quote or a line is shown, never run.
test('meeting-text-is-never-html', async ({ page }) => {
  const bad = '<img src=x onerror="window.__ran = 1"><b>bold</b>';
  const base = meeting();
  await openMeetings(page, meeting({
    title: bad,
    turns: base.turns.map((t) => ({ ...t, words: bad })),
    lines: base.lines.map((l) => ({ ...l, text: bad, owner: bad, quotes: l.quotes.map((q) => ({ ...q, words: bad, heard: bad })) })),
  }));
  await expect(page.locator('#turn-11 .words')).toHaveText(bad);
  await expect(page.locator('#page-meeting').locator('img, b')).toHaveCount(0);
  expect(await page.evaluate(() => window.__ran)).toBeUndefined();
});

// AC-25: a double click accepts once; the item then says it is a to-do and offers nothing more.
test('meeting-accept-once', async ({ page }) => {
  await openMeetings(page);
  await page.evaluate(() => {
    window.__mockOverrides.meetings_accept = () => {
      window.__meeting.lines[2].accepted = true;
      return new Promise((done) => setTimeout(() => done(true), 200));
    };
  });
  await page.locator('[data-item="3"]').getByRole('button', { name: 'Accept' }).evaluate((b) => { b.click(); b.click(); });
  await expect(page.locator('[data-item="3"]')).toContainText('In your to-dos');
  await expect(page.locator('[data-item="3"] .actions')).toHaveCount(0);
  expect(await sent(page, 'meetings_accept')).toEqual([{ id: 'm1', item: 3, title: 'Buy the seeds' }]);
});

// AC-25: Edit opens the item first and sends the user's words; one that no longer waits says so.
test('meeting-edit-then-accept', async ({ page }) => {
  await openMeetings(page);
  await page.evaluate(() => { window.__mockOverrides.meetings_accept = false; });
  await page.locator('[data-item="3"]').getByRole('button', { name: 'Edit' }).click();
  expect(await sent(page, 'meetings_accept')).toEqual([]);
  await page.locator('#edit-item').fill('Buy tomato seeds');
  await page.keyboard.press('Enter');
  await expect(page.locator('#notice')).toContainText('nothing was done');
  expect(await sent(page, 'meetings_accept')).toEqual([{ id: 'm1', item: 3, title: 'Buy tomato seeds' }]);
});

// AC-25: Remove takes a line away and ⌘Z puts that one back; another's item becomes mine.
test('meeting-remove-undo-and-mine', async ({ page }) => {
  await openMeetings(page);
  await page.locator('[data-item="4"]').getByRole('button', { name: 'Remove' }).click();
  await expect(page.locator('#removed')).toContainText('Bring 15 pots');
  expect(await sent(page, 'meetings_remove')).toEqual([{ item: 4 }]);
  await page.keyboard.press('Meta+z');
  await expect(page.locator('#removed')).toHaveCount(0);
  expect(await sent(page, 'meetings_put_back')).toEqual([{ item: 4 }]);
  await page.locator('[data-item="4"]').getByRole('button', { name: 'Make it mine' }).click();
  expect(await sent(page, 'meetings_make_mine')).toEqual([{ item: 4 }]);
});

// AC-25 (R-36, R-37): the user's own items wait on Home in a group apart, each with its quote. They
// are not in "to go"; Accept sends that one, and a quote leads to its meeting.
const waits = (n) => Array.from({ length: n }, (_, i) => {
  const line = meeting().lines[2];
  return { meeting: 'm1', line: { ...line, id: 30 + i, text: i ? `Call the nursery ${i}` : line.text } };
});
async function openGroup(page, items) {
  await page.addInitScript((items) => {
    window.__waits = items;
    const take = ({ item }) => {
      window.__taken = window.__waits.find((w) => w.line.id === item);
      window.__waits = window.__waits.filter((w) => w.line.id !== item);
      // As the app says it after each: `today_moved`, `changed`.
      setTimeout(() => ['today', 'meetings'].forEach((t) => window.__mockEmit('home://refresh', t)));
      return !!window.__taken;
    };
    window.__mockOverrides = {
      meetings_waiting: () => structuredClone(window.__waits),
      meetings_accept: take, meetings_remove: take,
      // The app tells the pages after it, as `changed` does.
      meetings_put_back: () => {
        window.__waits = [window.__taken, ...window.__waits];
        setTimeout(() => window.__mockEmit('home://refresh', 'meetings'));
        return true;
      },
    };
  }, items);
  await open(page, 'home.html', { width: 1100, height: 1000 });
}
test('home-from-meetings', async ({ page }) => {
  await openGroup(page, waits(5));
  const group = page.locator('#from-meetings');
  await expect(group.locator('h2')).toHaveText('From your meetings · 5');
  await expect(group.locator('li')).toHaveCount(3);
  await expect(group.locator('li').first()).toContainText('I will buy the seeds');
  const toDos = await page.locator('.today > div > .tasks > :not(.adder)').count();
  await expect(page.locator('.tasks-title')).toContainText(` ${toDos} to go`);
  expect(await layoutProblems(page)).toEqual([]);
  await group.scrollIntoViewIfNeeded();
  await expect(page).toHaveScreenshot('home-from-meetings.png');
  await group.getByRole('button', { name: 'Show 2 more' }).click();
  await expect(group.locator('li')).toHaveCount(5);
  await group.locator('[data-item="31"]').getByRole('button', { name: 'Accept' }).evaluate((b) => { b.click(); b.click(); });
  await expect(group.locator('h2')).toHaveText('From your meetings · 4');
  await expect(group.locator('li')).toHaveCount(4);
  expect(await sent(page, 'meetings_accept')).toEqual([{ id: 'm1', item: 31, title: 'Call the nursery 1' }]);
  await group.locator('[data-item="30"] .quote button').click();
  expect(await page.evaluate(() => location.hash)).toBe('#meetings/m1');
});

// AC-25: Remove, then ⌘Z, also after a redraw of the page; Edit opens the item first.
test('home-from-meetings-undo-and-edit', async ({ page }) => {
  await openGroup(page, waits(1));
  const group = page.locator('#from-meetings');
  await group.getByRole('button', { name: 'Remove' }).click();
  await expect(group.locator('li')).toHaveCount(0);
  await page.evaluate(() => window.__mockEmit('home://refresh', 'home'));
  await expect(group.locator('#removed-item')).toContainText('Buy the seeds');
  await page.keyboard.press('Meta+z');
  await expect(group.locator('li')).toHaveCount(1);
  await expect(group.locator('#removed-item')).toHaveCount(0);
  expect(await sent(page, 'meetings_put_back')).toEqual([{ item: 30 }]);
  await group.getByRole('button', { name: 'Edit' }).click();
  await page.locator('#edit-item').fill('Buy tomato seeds');
  await page.keyboard.press('Enter');
  await expect(group).toHaveCount(0);
  expect(await sent(page, 'meetings_accept')).toEqual([{ id: 'm1', item: 30, title: 'Buy tomato seeds' }]);
});

// AC-25: one item is edited at a time, so what is typed is that one's; and it stays when a sync or a
// voice command redraws the page.
test('home-from-meetings-edits-one', async ({ page }) => {
  await openGroup(page, waits(2));
  const group = page.locator('#from-meetings');
  await group.locator('[data-item="30"]').getByRole('button', { name: 'Edit' }).click();
  await group.locator('[data-item="31"]').getByRole('button', { name: 'Edit' }).click();
  await expect(page.locator('#edit-item')).toHaveCount(1);
  await expect(page.locator('#edit-item')).toBeFocused();
  await page.keyboard.press('ControlOrMeta+a');
  await page.keyboard.type('Call them on Monday');
  await page.evaluate(() => window.__mockEmit('home://refresh', 'home'));
  await expect(group.locator('[data-item="31"] #edit-item')).toHaveValue('Call them on Monday');
  await page.locator('#edit-item').press('Enter');
  await expect(group.locator('li')).toHaveCount(1);
  expect(await sent(page, 'meetings_accept')).toEqual([{ id: 'm1', item: 31, title: 'Call them on Monday' }]);
});

// AC-21, AC-38: notes that did not run by themselves are proposed above the text, naming who
// reads; a double press sends once, this meeting and what the button named, and nothing before.
test('meeting-make-notes', async ({ page }) => {
  await openMeetings(page, meeting(unmade));
  const offer = page.locator('.make-notes');
  await expect(offer).toContainText("other people's words included, goes to Groq (example-model)");
  expect((await offer.boundingBox()).y).toBeLessThan((await page.locator('#turns').boundingBox()).y);
  expect(await sent(page, 'meetings_make_notes')).toEqual([]);
  await page.evaluate(() => {
    window.__mockOverrides.meetings_make_notes = () => new Promise((done) => (window.__finish = done));
  });
  await offer.getByRole('button', { name: 'Make notes with Groq' }).evaluate((b) => { b.click(); b.click(); });
  await expect(page.locator('#steps')).toContainText('Making the notes…');
  await expect(offer).toHaveCount(0);
  expect(await sent(page, 'meetings_make_notes')).toEqual([{ id: 'm1', named: groq }]);
  await page.evaluate(() => window.__finish('ran'));
  await expect(page.locator('#steps')).not.toContainText('Making the notes…');
});

// 1618 AC-1, AC-2: one button for each service, each says who gets the text and sends what it names;
// that of another service says when the message to the others had named the first.
test('meeting-two-services', async ({ page }) => {
  await openMeetings(page, meeting({ ...unmade, button: [groq, claude] }));
  const offers = page.locator('.make-notes');
  await expect(offers.getByRole('button')).toHaveText(['Make notes with Groq', 'Make notes with Anthropic']);
  await expect(offers.nth(0)).not.toContainText('it named');
  await expect(offers.nth(1)).toContainText('goes to Anthropic (example-model). If you sent the others the message about transcribing, it named Groq.');
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('meeting-two-services.png');
  await offers.nth(1).getByRole('button').click();
  expect(await sent(page, 'meetings_make_notes')).toEqual([{ id: 'm1', named: claude }]);
});

// 1618 AC-3, AC-4: a text too long for a service is said in plain words, with no Try again for it, for
// as long as it is the last that happened; with no other service the page says how to have one. After
// another service failed for something else, Try again is only that one's.
test('meeting-too-long', async ({ page }) => {
  const [read, notes] = meeting().steps;
  const says = 'This call is more than Groq takes in one request. Its text is kept.';
  const steps = page.locator('#steps');
  await openMeetings(page, meeting({ ...unmade, state: 'notes_failed', button: [claude], steps: [read, { ...notes, state: 'too_long' }] }));
  await expect(steps).toContainText(says);
  await expect(steps).not.toContainText('Notes failed.');
  await expect(page.locator('.make-notes button')).toHaveText(['Make notes with Anthropic']);
  await expect(page.locator('#turns li')).toHaveCount(2);
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('meeting-too-long.png');

  await refreshMeeting(page, { button: [groq, claude], steps: [read, { ...notes, state: 'failed', by: 'Anthropic', service: 'anthropic' }] });
  await expect(steps).toContainText('Notes failed.');
  await expect(steps).not.toContainText(says);
  await expect(page.locator('.make-notes button')).toHaveText(['Make notes with Groq', 'Try again with Anthropic']);
  // At an address of its own the button's name has the host, and it is the same service.
  await refreshMeeting(page, { button: [groq, { ...claude, name: 'Anthropic (api.other.example)' }] });
  await expect(page.locator('.make-notes button')).toHaveText(['Make notes with Groq', 'Try again with Anthropic (api.other.example)']);

  await refreshMeeting(page, { button: [claude], steps: [read, { ...notes, state: 'too_long', older: true }] });
  await expect(page.locator('.make-notes button')).toHaveText(['Make notes with Anthropic']);
  await refreshMeeting(page, { button: [], steps: [read, { ...notes, state: 'too_long' }] });
  await expect(steps).toContainText('To use another service here, choose it in Settings');
  await refreshMeeting(page, { only_here: true });
  await expect(steps).toContainText('no other one is chosen');
  await expect(steps).not.toContainText('To use another service here');
  await expect(page.locator('.make-notes button')).toHaveCount(0);
  await refreshMeeting(page, { steps: [read, { ...notes, state: 'done', by: 'Anthropic', service: 'anthropic' }] });
  await expect(steps).not.toContainText(says);
});

// R-33: when the request for the quotes that were not in the text failed, the page says that, not that the
// text does not hold them, and offers to make the notes again. After a try that failed there are still the
// notes of before, and the reason is not made up. New notes that are no better change nothing, and it is
// said.
test('meeting-notes-unmended', async ({ page }) => {
  const [read, notes] = meeting().steps;
  const steps = page.locator('#steps');
  const wrong = 'because the text does not hold them';
  await openMeetings(page, meeting({ notes_by_themselves: false, button: [groq], steps: [read, { ...notes, state: 'unmended', left_out: 1 }] }));
  await expect(steps).toContainText('Left out of the notes: 1 line that HyperMe could not match to the text. It could not get Groq to correct the quotes.');
  await expect(steps).not.toContainText(wrong);
  await expect(page.locator('.make-notes button')).toHaveText(['Make the notes again with Groq']);
  await expect(page.locator('[data-item]').filter({ hasText: 'Buy the seeds' })).toBeVisible();
  expect(await layoutProblems(page)).toEqual([]);
  await expect(page).toHaveScreenshot('meeting-notes-unmended.png');
  await page.evaluate(() => { window.__mockOverrides.meetings_make_notes = () => 'kept_notes'; });
  await page.getByRole('button', { name: 'Make the notes again with Groq' }).click();
  await expect(page.locator('#notice')).toHaveText('The new notes left out as much or more, so the ones you had stay.');

  await refreshMeeting(page, { steps: [read, { ...notes, state: 'failed', left_out: 1 }] });
  await expect(steps).toContainText('Notes failed.');
  await expect(steps).toContainText('Left out of the notes: 1 line.');
  await expect(steps).not.toContainText(wrong);
  await refreshMeeting(page, { button: [], steps: [read, { ...notes, state: 'done', left_out: 1 }] });
  await expect(steps).toContainText(wrong);
});

// AC-21: a press on one meeting's page is that meeting's, also when the user goes to another one
// while it runs; the other page neither shows it as running nor hears how it ended.
test('meeting-press-stays-with-its-meeting', async ({ page }) => {
  await openMeetings(page, meeting(unmade));
  await page.evaluate(() => {
    window.__mockOverrides.meetings_make_notes = () => new Promise((done) => (window.__finish = done));
  });
  await page.getByRole('button', { name: 'Make notes with Groq' }).click();
  await page.evaluate(() => { location.hash = 'meetings/m2'; });
  await expect(page.getByRole('button', { name: 'Make notes with Groq' })).toBeVisible();
  await expect(page.locator('#steps')).not.toContainText('Making the notes…');
  await page.evaluate(() => window.__finish('other_button'));
  await expect(page.locator('#notice')).toHaveCount(0);
  expect((await sent(page, 'meetings_make_notes')).map((c) => c.id)).toEqual(['m1']);
});

// AC-21: when the settings changed, nothing was sent: the page says so and shows the button of now.
test('meeting-button-changed', async ({ page }) => {
  await openMeetings(page, meeting(unmade));
  await page.evaluate((now) => {
    window.__mockOverrides.meetings_make_notes = () => ((window.__meeting.button = [now]), 'other_button');
  }, { ...groq, name: 'Other service' });
  await page.getByRole('button', { name: 'Make notes with Groq' }).click();
  await expect(page.locator('#notice')).toContainText('nothing was sent');
  await expect(page.getByRole('button', { name: 'Make notes with Other service' })).toBeVisible();
});

// AC-21: when nobody may read it, there is no button and the page says why.
test('meeting-no-server', async ({ page }) => {
  await openMeetings(page, meeting({ ...unmade, button: [], no_server: true }));
  await expect(page.locator('#no-server')).toContainText('Only a server on this Mac may read this meeting');
  await expect(page.locator('.make-notes')).toHaveCount(0);
});

// AC-21: a step that failed runs again alone. A reading that never worked says the sound is kept.
test('meeting-try-again', async ({ page }) => {
  const [read, notes] = meeting().steps;
  await openMeetings(page, meeting({ state: 'read_failed', lines: [], turns: [], never_read: true, steps: [{ ...read, state: 'failed' }, { ...notes, state: 'waiting' }] }));
  await expect(page.locator('#not-read')).toContainText('The sound could not be read. Its sound is kept until you delete the meeting.');
  await page.locator('#not-read').getByRole('button', { name: 'Try again' }).click();
  expect(await sent(page, 'meetings_read_again')).toEqual([{ id: 'm1' }]);
  expect(await sent(page, 'meetings_make_notes')).toEqual([]);
  await refreshMeeting(page, { ...meeting(unmade), state: 'notes_failed', steps: [read, { ...notes, state: 'failed' }] });
  await expect(page.locator('#steps')).toContainText('Notes failed.');
  await page.getByRole('button', { name: 'Try again with Groq' }).click();
  expect(await sent(page, 'meetings_make_notes')).toEqual([{ id: 'm1', named: groq }]);
  expect(await sent(page, 'meetings_read_again')).toHaveLength(1);
});

// AC-22: "nothing was found" is said only when no line was left out.
test('meeting-nothing-found', async ({ page }) => {
  const [read, notes] = meeting().steps;
  await openMeetings(page, meeting({ state: 'nothing_found', lines: [], steps: [read, { ...notes, state: 'empty' }] }));
  await expect(page.locator('#steps')).toContainText('Nothing decided or left open was found.');
  await refreshMeeting(page, { steps: [read, { ...notes, state: 'empty', left_out: 2 }] });
  await expect(page.locator('#steps')).toContainText('2 lines');
  await expect(page.locator('#steps')).not.toContainText('Nothing decided');
});

// AC-19: what is missing from the text is said for each side, above the notes; the rest still
// shows, and a side that was only silent needs no word.
test('meeting-side-missing', async ({ page }) => {
  await openMeetings(page);
  const missing = page.locator('#steps .missing');
  await expect(page.locator('#turns li')).toHaveCount(2);
  const sides = (me, them) => ({ sides: [{ side: 'me', had: me }, { side: 'them', had: them }] });
  for (const [me, them, said] of [
    ['silence', 'words', []],
    ['sound_no_words', 'words', ['Your side had sound, but no words were found in it. Its sound is kept.']],
    ['words', 'sound_no_words', ["The others' side had sound, but no words were found in it. Its sound is kept."]],
    ['no_file', 'words', ["Your side is missing from the text, because its sound file is not there. The others' sound is kept."]],
    ['words', 'no_file', ["The others' side is missing from the text, because its sound file is not there. Your sound is kept."]],
  ]) {
    await refreshMeeting(page, sides(me, them));
    await expect(missing).toHaveText(said);
  }
  await expect(page.locator('#turns li')).toHaveCount(2);
  expect((await missing.boundingBox()).y).toBeLessThan((await page.locator('#summary').boundingBox()).y);
  await refreshMeeting(page, { ...sides('words', 'words'), gaps: [{ side: 'them', from_ms: 125000, to_ms: 190000 }] });
  await expect(missing).toHaveText(["The others' side was not recorded from 2:05 to 3:10."]);
});

// AC-19 (R-6): the same sentences for a room, which has one side and no other to keep.
test('meeting-room-missing', async ({ page }) => {
  await openMeetings(page);
  const missing = page.locator('#steps .missing');
  for (const [over, said] of [
    [{ sides: [{ side: 'room', had: 'no_file' }] }, 'The room is missing from the text, because its sound file is not there.'],
    [{ sides: [{ side: 'room', had: 'sound_no_words' }] }, 'The room had sound, but no words were found in it. Its sound is kept.'],
    [{ sides: [{ side: 'room', had: 'words' }], gaps: [{ side: 'room', from_ms: 125000, to_ms: 190000 }] }, 'The room was not recorded from 2:05 to 3:10.'],
  ]) {
    await refreshMeeting(page, over);
    await expect(missing).toHaveText([said]);
  }
});

// AC-19 (R-30): a reading that failed says which side gave no words or has no sound, and that the
// sound is kept only when there is some. The text of a reading before stays, with nothing missing.
test('meeting-failed-sides', async ({ page }) => {
  const [read, notes] = meeting().steps;
  const failed = [{ ...read, state: 'failed' }, { ...notes, state: 'waiting' }];
  const tried = (me, them) => ({ tried: [{ side: 'me', had: me }, { side: 'them', had: them }] });
  const unread = { state: 'read_failed', lines: [], turns: [], sides: [], never_read: true, not_read: true, steps: failed };
  await openMeetings(page, meeting({ ...unread, ...tried('sound_no_words', 'no_file') }));
  const said = page.locator('#steps .missing');
  await expect(page.locator('#not-read')).toContainText('Its sound is kept until you delete the meeting.');
  await expect(said).toHaveText(['Your side has sound, but no words were found in it.', "The others' side has no sound file, or an empty one."]);
  await expect(page.locator('#worthless')).toHaveCount(0);
  await refreshMeeting(page, { ...tried('no_file', 'no_file'), has_sound: false });
  await expect(said).toHaveText(['Your side has no sound file, or an empty one.', "The others' side has no sound file, or an empty one."]);
  await expect(page.locator('#not-read')).not.toContainText('is kept');
  await refreshMeeting(page, { ...meeting({ steps: [failed[0], notes], not_read: true }), ...tried('silence', 'sound_no_words') });
  await expect(said).toHaveText(["The others' side has sound, but no words were found in it. Its sound is kept."]);
  await expect(page.locator('#turns li')).toHaveCount(2);
});

// AC-19 (R-30, R-42): another language that gave no words leaves the text, the notes and the language
// of before, and the page says so; the sound can be read again in either.
test('meeting-other-language-no-words', async ({ page }) => {
  const [read, notes] = meeting().steps;
  await openMeetings(page, meeting({
    language: 'es', steps: [{ ...read, state: 'failed' }, notes], not_read: true, tried_in: 'en',
    tried: [{ side: 'me', had: 'silence' }, { side: 'them', had: 'silence' }],
  }));
  await expect(page.locator('#not-read')).toContainText('Read in English, the sound gave no words. The text of before stays.');
  await expect(page.locator('#worthless')).toHaveCount(0);
  await expect(page.locator('#turns li')).toHaveCount(2);
  await expect(page.locator('#language')).toContainText('Language: Spanish');
  await expect(page.locator('#language').getByRole('button', { name: 'Read it in English' })).toBeVisible();
  await page.locator('#not-read').getByRole('button', { name: 'Read it in Spanish again' }).click();
  expect(await sent(page, 'meetings_read_again')).toEqual([{ id: 'm1' }]);
});

// AC-19 (R-30): a sound that was never read is said to be kept only when there is some.
test('meeting-no-sound-not-kept', async ({ page }) => {
  const [read, notes] = meeting().steps;
  const waiting = { state: 'to_read', lines: [], turns: [], sides: [], never_read: true, steps: [{ ...read, state: 'waiting' }, { ...notes, state: 'waiting' }] };
  await openMeetings(page, meeting({ ...waiting, not_read: true }));
  await expect(page.locator('#not-read')).toContainText('was not ready, so the sound has not been read. Its sound is kept');
  await refreshMeeting(page, { has_sound: false });
  await expect(page.locator('#not-read')).not.toContainText('is kept');
});

// 1356 AC-1: sound that is due and could not be deleted is not said to be gone. It is read no more.
test('meeting-sound-left', async ({ page }) => {
  await openMeetings(page, meeting({ sound_gone: true, sound_left: true, has_sound: false }));
  const steps = page.locator('#steps');
  await expect(steps).toContainText('The sound of this meeting could not be deleted yet. HyperMe tries again every day. Its text and notes stay.');
  await expect(steps).not.toContainText('is gone');
  await expect(page.locator('#language')).toHaveCount(0);
  expect(await layoutProblems(page)).toEqual([]);
  await refreshMeeting(page, { sound_left: false });
  await expect(steps).toContainText('The sound of this meeting is gone. Its text and notes stay.');
  await expect(steps).not.toContainText('could not be deleted');
});

// AC-19 (R-43): with its sound gone the page says so, promises no sound and reads nothing again.
test('meeting-sound-gone', async ({ page }) => {
  await openMeetings(page, meeting({ sound_gone: true, has_sound: false, sides: [{ side: 'me', had: 'sound_no_words' }, { side: 'them', had: 'words' }] }));
  await expect(page.locator('#steps')).toContainText('The sound of this meeting is gone. Its text and notes stay.');
  await expect(page.locator('#steps')).not.toContainText('is kept');
  await expect(page.locator('#not-read')).toHaveCount(0);
});
