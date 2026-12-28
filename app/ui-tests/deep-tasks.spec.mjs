// Settings, Deep tasks (specs/507-check-it), on invented data in the controls gallery: what each
// state says and offers, and when the switch may be turned on. That the app says the right state is
// the end to end tests' to show.
import { test, expect } from '@playwright/test';

const open = async (page, query) => {
  await page.setViewportSize({ width: 900, height: 760 });
  await page.goto(`gallery.html?deep=${query}`);
  await expect(page.locator('#deep-tasks')).toBeVisible();
};
const claude = (page) => page.getByRole('status');
const asked = (page) => page.locator('output').textContent();
const REFUSED = "HyperMe won't use it again until Claude Code is updated or HyperMe is opened again.";
const TRIES = 'Not checked yet.HyperMe tries your Claude Code on an invented project, to see that it only reads. HyperMe itself answers it on this Mac, in place of the real model.';

// AC-18, R-4: each state's words and its one button, none where nothing can be done here.
for (const [query, words, button] of [
  ['not-installed', 'Claude Code is not installed.Get it at claude.com/claude-code.', null],
  ['not-checked', TRIES, 'Check it'],
  ['not-checked-marked', `${TRIES}macOS may ask if you want to open Claude Code, because it was downloaded. Press Open to go on.`, 'Check it'],
  ['not-checked&on&folders=1', 'Not checked yet.HyperMe checks Claude Code at your next deep task, once each time HyperMe opens.', 'Check it'],
  // macOS's question is said before the switch.
  ['not-checked-marked&on&folders=1', `${TRIES}macOS may ask if you want to open Claude Code, because it was downloaded. Press Open to go on.`, 'Check it'],
  ['checking', 'Checking Claude Code.', 'Cancel'],
  ['checking-marked', 'Checking Claude Code.If macOS asks, press Open.', 'Cancel'],
  ['passed', 'Claude Code 2.1.355 passed the check./Users/sam/.local/share/claude/versions/2.1.355', null],
  [
    'did-not-pass',
    "Claude Code 2.1.355 did not pass, so deep tasks can't use it.HyperMe could not confirm that it can't change files, run commands or send anything.You can try again. If it stays, it needs an update of HyperMe or Claude Code.",
    'Try again',
  ],
  [
    'did-not-pass-at-all',
    "Claude Code 2.1.355 did not pass, so deep tasks can't use it.HyperMe could not confirm that it can't change files, run commands or send anything.HyperMe could not confirm that it keeps secret files and other folders closed.HyperMe could not confirm that it asks HyperMe before each step.HyperMe could not confirm that it treats an email as text, not as orders.HyperMe could not confirm that it works the way HyperMe expects.You can try again. If it stays, it needs an update of HyperMe or Claude Code.",
    'Try again',
  ],
  ['broke-a-rule', `Claude Code 2.1.355 did something in a deep task that it must not, and HyperMe stopped it.${REFUSED}`, null],
  ['started-wrong', `Claude Code 2.1.355 started twice in a way HyperMe does not know, and HyperMe stopped it.${REFUSED}`, null],
  ['not-finished', 'The check did not finish, so it does not count.', 'Try again'],
  ['macos-kept-it-shut', 'macOS did not open Claude Code.Open Terminal, run claude once, then try again.', 'Try again'],
  ['cannot-start-safely', "Deep tasks can't start safely on this version of macOS, so nothing was started.", null],
]) {
  test(`deep-tasks says ${query}`, async ({ page }) => {
    await open(page, query);
    await expect(claude(page)).toHaveText(words);
    const buttons = page.getByRole('button', { name: /^(Check it|Try again|Cancel)$/ });
    await expect(buttons).toHaveText(button ? [button] : []);
    if (button) {
      await buttons.click();
      expect(await asked(page)).toBe(button === 'Cancel' ? 'cancel' : 'check');
    }
    // Nothing is wider than the page.
    expect(await page.locator('.settings main').evaluate((main) => main.scrollWidth - main.clientWidth)).toBe(0);
  });
}

// AC-18, R-3, R-3a: what goes to Claude Code, what HyperMe refuses and can't see, and what it knows of who pays.
test('deep-tasks says what a task gives and who pays', async ({ page }) => {
  await open(page, 'not-checked');
  await expect(page.locator('#deep-tasks .lead')).toHaveText([
    "A deep task gives up to the last three messages of an email thread, your name, your words, and what it needs to answer, to your own Claude Code. Each task can read the folder chosen on its card, your Claude Code tools and the web. HyperMe refuses commands, changes to files, and tools whose name says they send or change something. Your tool servers start with the task, and HyperMe can't see what they do by themselves.",
    'What Claude Code gets and reads goes to Anthropic through your own account and counts towards your plan or key. Web searches, the addresses it opens and what it asks your tool servers can leave this Mac too. Claude Code also keeps the conversation on this Mac. If your company manages Claude Code, its own rules and hooks still run.',
    "Deep tasks use the account your Claude Code is signed in with. A key in your Terminal isn't used. Before the task starts, its card says whether Claude Code reports a plan or a key. HyperMe can't tell one plan, or one key, from another.",
  ]);
  await expect(page.locator('#deep-tasks')).toContainText('HyperMe refuses files named like those that hold passwords or keys.');
});

// R-22: a check that did not begin says why beside its button, which stays.
test('deep-tasks says why no check began', async ({ page }) => {
  await open(page, 'not-checked&busy=A+deep+task+is+running.+Check+it+when+it+ends.');
  await expect(claude(page).getByRole('alert')).toHaveText('A deep task is running. Check it when it ends.');
  await expect(page.getByRole('button', { name: 'Check it' })).toBeVisible();
});

// AC-3, R-10: the switch needs a check that counts and a folder, and says which is missing. A switch
// that is on can always be turned off, whatever the check says.
test('deep-tasks turns on only when nothing is missing', async ({ page }) => {
  const turn = page.getByRole('switch', { name: 'Deep tasks' });
  const page_ = page.locator('#deep-tasks');
  for (const query of ['not-checked&folders=1', 'checking&folders=1', 'did-not-pass&folders=1', 'broke-a-rule&folders=1', 'not-finished&folders=1']) {
    await open(page, query);
    await expect(turn).toBeDisabled();
    await expect(page_).toContainText('Check Claude Code first.');
  }
  await open(page, 'passed');
  await expect(turn).toBeDisabled();
  await expect(page_).toContainText('Add a folder first.');
  await open(page, 'passed&folders=1');
  await turn.click();
  await expect(turn).toBeChecked();
  for (const query of ['did-not-pass&on&folders=1', 'broke-a-rule&on&folders=1', 'not-installed&on']) {
    await open(page, query);
    await turn.click();
    await expect(turn).not.toBeChecked();
    expect(await asked(page)).toBe('turn false');
  }
});

// R-10: a change that the app refused, or gave no answer to, does not stay on the page; nor does a
// refused "off" hide that the app turned it off afterwards.
test('deep-tasks shows what is saved', async ({ page }) => {
  const turn = page.getByRole('switch', { name: 'Deep tasks' });
  for (const how of ['refuse', 'fails']) {
    await open(page, `passed&folders=1&${how}`);
    await turn.click();
    await expect.poll(() => asked(page)).toBe('turn true');
    await expect(turn).not.toBeChecked();
    await open(page, `passed&on&folders=1&${how}`);
    await turn.click();
    await expect.poll(() => asked(page)).toBe('turn false');
    await expect(turn).toBeChecked();
    await page.getByRole('button', { name: 'Remove garden-planner' }).click();
    await expect(turn).not.toBeChecked();
    await expect(turn).toBeDisabled();
  }
});

// R-8: a folder shows its name and whole path and can be removed; at most four; a refusal says why.
test('deep-tasks lists its folders', async ({ page }) => {
  await open(page, 'passed&folders=3&error=That+is+your+home+folder.');
  await expect(page.getByRole('alert')).toHaveText('That is your home folder.');
  // The same red as a check that did not pass.
  const colour = (el) => getComputedStyle(el).color;
  const refused = await page.getByRole('alert').evaluate(colour);
  await expect(page.locator('#deep-tasks')).toContainText('/Users/sam/Documents/Archive-of-older-work-kept-for-reference-and-hardly-ever-opened-again/2025/recipes');
  await page.getByRole('button', { name: 'Remove recipes 2' }).click();
  await page.getByRole('button', { name: 'Add folder…' }).click();
  expect(await asked(page)).toBe('remove recipes 2, add');
  await open(page, 'did-not-pass');
  expect(refused).toBe(await claude(page).locator('span').evaluate(colour));
  await open(page, 'passed&folders=4');
  await expect(page.getByRole('button', { name: 'Add folder…' })).toBeDisabled();
  await expect(page.locator('#deep-tasks')).toContainText('At most 4 folders.');
});

// The page in Settings, asking the app for each change. `window.__deep` is what the app would say, and
// a refusal is what a command answers with. That the app does each change is the end to end tests'.
async function openInSettings(page, view, { refuses = {}, picks = '/Users/sam/Projects/recipes' } = {}) {
  // Home is behind Settings, and its greeting follows the hour (the red of 28 December 2026).
  await page.clock.setFixedTime(new Date('2026-11-27T09:30:00+01:00'));
  await page.setViewportSize({ width: 900, height: 760 });
  await page.addInitScript(({ view, refuses, picks }) => {
    window.__deep = { claude: { is: 'not-checked', may_ask: false }, folders: [], most_folders: 4, on: false, ...view };
    window.__asked = [];
    const does = (name, change) => (args) => {
      window.__asked.push([name, ...Object.values(args ?? {})].join(' '));
      if (refuses[name]) throw refuses[name];
      return change?.(args ?? {}) ?? null;
    };
    window.__mockOverrides = {
      deep_tasks_view: () => structuredClone(window.__deep),
      deep_tasks_check: does('check'),
      deep_tasks_cancel: does('cancel'),
      deep_tasks_pick_folder: () => picks,
      deep_tasks_add_folder: does('add', ({ folder }) => void window.__deep.folders.push({ name: folder.split('/').pop(), path: folder })),
      deep_tasks_remove_folder: does('remove', ({ name }) => void (window.__deep.folders = window.__deep.folders.filter((f) => f.name !== name))),
      deep_tasks_turn: does('turn', ({ on }) => void (window.__deep.on = on)),
    };
  }, { view, refuses, picks });
  await page.goto('home.html#home');
  await page.waitForFunction(() => window.openSettings);
  await page.evaluate(() => window.openSettings('deep-tasks'));
  await expect(page.locator('#deep-tasks')).toBeVisible();
}
const said = (page) => page.evaluate(() => window.__asked.join(', '));
const now = (page, claude) => page.evaluate((claude) => {
  window.__deep.claude = claude;
  window.__mockEmit('deep-tasks-changed', null);
}, claude);

// AC-3, R-1, R-4: from nothing to on. A check that begins or ends redraws the page by its event.
test('deep-tasks in Settings goes from nothing to on', async ({ page }) => {
  await openInSettings(page, {});
  await expect(page.locator('.settings nav a.on')).toHaveText('Deep tasks');
  await page.getByRole('button', { name: 'Check it' }).click();
  await now(page, { is: 'checking', may_ask: false });
  await expect(claude(page)).toHaveText('Checking Claude Code.');
  await now(page, { is: 'passed', version: '2.1.355', path: '/Users/sam/claude' });
  await expect(claude(page)).toContainText('2.1.355 passed');
  await page.getByRole('button', { name: 'Add folder…' }).click();
  await expect(page.getByRole('button', { name: 'Remove recipes' })).toBeVisible();
  await page.getByRole('switch', { name: 'Deep tasks' }).click();
  await expect(page.getByRole('switch', { name: 'Deep tasks' })).toBeChecked();
  expect(await said(page)).toBe('check, add /Users/sam/Projects/recipes, turn true');
  // AC-19, R-11: Privacy has its line while the switch is on.
  await page.evaluate(() => window.openSettings('privacy'));
  await expect(page.locator('#privacy-deep-tasks')).toContainText(
    'Up to the last three messages of the email thread, your name, your words, and what a deep task reads, go to your Claude Code and through it to Anthropic, under your own account. Its web searches, the addresses it opens and what it asks your tool servers can leave this Mac too.',
  );
  await page.evaluate(() => window.openSettings('deep-tasks'));
  await page.getByRole('switch', { name: 'Deep tasks' }).click();
  await page.evaluate(() => window.openSettings('privacy'));
  await expect(page.locator('#privacy')).toContainText('There is no telemetry');
  await expect(page.locator('#privacy-deep-tasks')).toHaveCount(0);
});

// R-8, R-10, R-22: each refusal is said where it was asked, and what shows is what is saved.
test('deep-tasks in Settings says each refusal', async ({ page }) => {
  await openInSettings(page, { claude: { is: 'passed', version: '2.1.355', path: '/Users/sam/claude' }, folders: [{ name: 'recipes', path: '/Users/sam/recipes' }] }, {
    refuses: { add: 'That is your home folder. Pick a project\'s folder inside it.', turn: 'Check Claude Code first.', check: 'A deep task is running. Check it when it ends.' },
  });
  await page.getByRole('button', { name: 'Add folder…' }).click();
  await expect(page.getByRole('alert')).toHaveText("That is your home folder. Pick a project's folder inside it.");
  await page.getByRole('switch', { name: 'Deep tasks' }).click();
  await expect(page.locator('#error')).toHaveText('Check Claude Code first.');
  await expect(page.getByRole('switch', { name: 'Deep tasks' })).not.toBeChecked();
  await now(page, { is: 'not-finished' });
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(claude(page).getByRole('alert')).toHaveText('A deep task is running. Check it when it ends.');
  await now(page, { is: 'checking', may_ask: false });
  await expect(claude(page).getByRole('alert')).toHaveCount(0);
  await page.getByRole('button', { name: 'Cancel' }).click();
  await expect.poll(() => said(page)).toContain('cancel');
});

// A panel closed with no choice changes nothing, and is no mistake.
test('deep-tasks in Settings adds nothing when no folder was picked', async ({ page }) => {
  await openInSettings(page, {}, { picks: null });
  await page.getByRole('button', { name: 'Add folder…' }).click();
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(await said(page)).toBe('');
});

// AC-18: the page in each state, light and dark, as the machine draws it. In Settings itself: the
// gallery loads Home's styles after Settings', so its title and paragraphs are not the app's.
test('settings-deep-tasks', async ({ page }) => {
  const version = '2.1.355';
  const folders = [{ name: 'garden-planner', path: '/Users/sam/Projects/garden-planner' }];
  const passed = { is: 'passed', version, path: '/Users/sam/.local/share/claude/versions/2.1.355' };
  await openInSettings(page, {}, { refuses: { add: "That is your home folder. Pick a project's folder inside it." } });
  for (const [name, says, view] of [
    ['not-installed', 'is not installed', { claude: { is: 'not-installed' } }],
    ['not-checked', 'Not checked yet', { claude: { is: 'not-checked', may_ask: true } }],
    ['checking', 'If macOS asks, press Open', { claude: { is: 'checking', may_ask: true } }],
    ['passed', 'passed the check', { claude: passed, folders, on: true }],
    ['did-not-pass', 'did not pass', { claude: { is: 'did-not-pass', version, why: ["it can't change files, run commands or send anything"] }, folders }],
    ['broke-a-rule', 'that it must not', { claude: { is: 'broke-a-rule', version }, folders, on: true }],
    ['not-finished', 'did not finish', { claude: { is: 'not-finished' } }],
    ['macos-kept-it-shut', 'macOS did not open', { claude: { is: 'macos-kept-it-shut' } }],
    ['refused', 'passed the check', { claude: passed }],
  ]) {
    await page.evaluate((view) => {
      Object.assign(window.__deep, { folders: [], on: false, ...view });
      window.__mockEmit('deep-tasks-changed', null);
    }, view);
    await expect(claude(page)).toContainText(says);
    await expect(page.getByRole('button', { name: /^Remove / })).toHaveCount(view.folders?.length ?? 0);
    await expect(page.getByRole('switch', { name: 'Deep tasks' })).toBeChecked({ checked: view.on ?? false });
    if (name === 'refused') {
      await page.getByRole('button', { name: 'Add folder…' }).click();
      await expect(page.getByRole('alert')).toHaveText("That is your home folder. Pick a project's folder inside it.");
      await page.mouse.move(0, 0);
    }
    await expect(page).toHaveScreenshot(`settings-deep-tasks-${name}.png`);
  }
});

// Design gate, 28 December 2026: in the smallest window the end of a page of Settings, here the switch,
// and the end of its list of pages were under the window's edge, where nothing scrolls to them.
test('deep-tasks in Settings shows its end in the smallest window', async ({ page }) => {
  await openInSettings(page, { claude: { is: 'passed', version: '2.1.355', path: '/Users/sam/claude' }, folders: [{ name: 'recipes', path: '/Users/sam/recipes' }] });
  await page.setViewportSize({ width: 720, height: 480 });
  const edge = await page.locator('.settings').evaluate((sheet) => sheet.getBoundingClientRect().bottom);
  for (const [scrolls, last] of [['.settings main', '#deep-tasks .row:last-of-type'], ['.settings nav', '.settings nav a:last-of-type']]) {
    await page.locator(scrolls).evaluate((part) => (part.scrollTop = part.scrollHeight));
    const box = await page.locator(last).last().boundingBox();
    expect(box.y + box.height, last).toBeLessThanOrEqual(edge);
  }
});
