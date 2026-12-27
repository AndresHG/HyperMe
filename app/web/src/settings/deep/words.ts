// What Settings, Deep tasks says in each state (specs/507-check-it, R-4, R-10). Only what the app
// tells is shown; nothing here decides whether Claude Code may be used.

/** What HyperMe knows about the person's Claude Code. */
export type Checked =
  | { is: 'not-installed' }
  /** `may_ask`: the file has macOS's download mark, so macOS may ask before it opens (R-17). */
  | { is: 'not-checked'; may_ask: boolean }
  | { is: 'checking'; may_ask: boolean }
  | { is: 'passed'; version: string; path: string }
  /** `why`: the words of R-5, one for each group with a row that does not hold. */
  | { is: 'did-not-pass'; version: string; why: string[] }
  | { is: 'broke-a-rule'; version: string }
  | { is: 'started-wrong'; version: string }
  | { is: 'not-finished' }
  | { is: 'macos-kept-it-shut' }
  | { is: 'cannot-start-safely' };

export interface DeepTasks {
  claude: Checked;
  folders: { name: string; path: string }[];
  most_folders: number;
  on: boolean;
}

export type Tone = '' | 'ok' | 'bad' | 'warn';

export interface Said {
  title: string;
  tone: Tone;
  /** The lines under the title. */
  lines: string[];
  button: 'Check it' | 'Try again' | 'Cancel' | null;
}

const REFUSED = "HyperMe won't use it again until Claude Code is updated or HyperMe is opened again.";
const TRIES = 'HyperMe tries your Claude Code on an invented project, to see that it only reads. It costs nothing.';
const MAY_ASK = 'macOS may ask if you want to open Claude Code, because it was downloaded. Press Open to go on.';

export function said({ claude: c, on }: DeepTasks): Said {
  switch (c.is) {
    case 'not-installed':
      return { title: 'Claude Code is not installed.', tone: '', lines: ['Get it at claude.com/claude-code.'], button: null };
    case 'not-checked':
      // macOS's question is said before the switch when both fit.
      if (on && !c.may_ask)
        return { title: 'Not checked yet.', tone: '', lines: ['HyperMe checks Claude Code at your next deep task, once each time HyperMe opens.'], button: 'Check it' };
      return { title: 'Not checked yet.', tone: '', lines: c.may_ask ? [TRIES, MAY_ASK] : [TRIES], button: 'Check it' };
    case 'checking':
      return { title: 'Checking Claude Code.', tone: 'warn', lines: c.may_ask ? ['If macOS asks, press Open.'] : [], button: 'Cancel' };
    case 'passed':
      return { title: `Claude Code ${c.version} passed: it only reads.`, tone: 'ok', lines: [c.path], button: null };
    case 'did-not-pass':
      return {
        title: `Claude Code ${c.version} did not pass, so deep tasks can't use it.`,
        tone: 'bad',
        lines: [...c.why.map((why) => `HyperMe could not confirm that ${why}.`), 'You can try again. If it stays, it needs an update of HyperMe or Claude Code.'],
        button: 'Try again',
      };
    case 'broke-a-rule':
      return { title: `Claude Code ${c.version} did something in a deep task that it must not, and HyperMe stopped it.`, tone: 'bad', lines: [REFUSED], button: null };
    case 'started-wrong':
      return { title: `Claude Code ${c.version} started twice in a way HyperMe does not know, and HyperMe stopped it.`, tone: 'bad', lines: [REFUSED], button: null };
    case 'not-finished':
      return { title: 'The check did not finish, so it does not count.', tone: 'warn', lines: [], button: 'Try again' };
    case 'macos-kept-it-shut':
      return { title: 'macOS did not open Claude Code.', tone: 'warn', lines: ['Open Terminal, run claude once, then try again.'], button: 'Try again' };
    case 'cannot-start-safely':
      return { title: "Deep tasks can't start safely on this version of macOS, so nothing was started.", tone: 'bad', lines: [], button: null };
  }
}

/** What is missing before the switch can be turned on; null when nothing is. Off always works. */
export function missing({ claude, folders, on }: DeepTasks): string | null {
  if (on) return null;
  if (claude.is !== 'passed') return 'Check Claude Code first.';
  return folders.length ? null : 'Add a folder first.';
}
