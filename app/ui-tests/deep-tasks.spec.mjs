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
const TRIES = 'Not checked yet.HyperMe tries your Claude Code on an invented project, to see that it only reads. It costs nothing.';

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
  ['passed', 'Claude Code 2.1.355 passed: it only reads./Users/sam/.local/share/claude/versions/2.1.355', null],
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
