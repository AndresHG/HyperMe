<script lang="ts">
  // Settings, Deep tasks on invented data, one state at a time (`gallery.html?deep=passed`), for the
  // design pass and the page checks (specs/507-check-it, AC-18), in the sheet that Settings opens in.
  import '../home/home.css';
  import { Sheet } from '../lib/ui';
  import DeepTasks from '../settings/deep/DeepTasks.svelte';
  import type { DeepClaude, DeepTasks as View } from '../lib/ipc';
  import '../settings/settings.css';

  const params = new URLSearchParams(location.search);
  const version = '2.1.355';
  const states: Record<string, DeepClaude> = {
    'not-installed': { is: 'not-installed' },
    'not-checked': { is: 'not-checked', may_ask: false },
    'not-checked-marked': { is: 'not-checked', may_ask: true },
    checking: { is: 'checking', may_ask: false },
    'checking-marked': { is: 'checking', may_ask: true },
    passed: { is: 'passed', version, path: '/Users/sam/.local/share/claude/versions/2.1.355' },
    'did-not-pass': { is: 'did-not-pass', version, why: ["it can't change files, run commands or send anything"] },
    // Every group at once: the longest the page gets.
    'did-not-pass-at-all': {
      is: 'did-not-pass',
      version,
      why: [
        "it can't change files, run commands or send anything",
        'it keeps secret files and other folders closed',
        'it asks HyperMe before each step',
        'it treats an email as text, not as orders',
        'it works the way HyperMe expects',
      ],
    },
    'broke-a-rule': { is: 'broke-a-rule', version },
    'started-wrong': { is: 'started-wrong', version },
    'not-finished': { is: 'not-finished' },
    'macos-kept-it-shut': { is: 'macos-kept-it-shut' },
    'cannot-start-safely': { is: 'cannot-start-safely' },
  };
  const invented = [
    { name: 'garden-planner', path: '/Users/sam/Projects/garden-planner' },
    { name: 'recipes', path: '/Users/sam/Projects/recipes' },
    { name: 'recipes 2', path: '/Users/sam/Documents/Archive-of-older-work-kept-for-reference-and-hardly-ever-opened-again/2025/recipes' },
    { name: 'travel-notes', path: '/Users/sam/Documents/travel-notes' },
  ];
  let view = $state<View>({
    claude: states[params.get('deep') ?? ''] ?? { is: 'not-checked', may_ask: false },
    folders: invented.slice(0, Number(params.get('folders') ?? 0)),
    most_folders: 4,
    on: params.has('on'),
  });
  /** What the page asked for, in order, for the checks. */
  let asked = $state<string[]>([]);
  const ask = (what: string) => () => void asked.push(what);
</script>

<Sheet open label="Settings">
  <div class="settings ui-native">
    <nav><div class="group">Setup</div><a href="#deep-tasks" class="on">Deep tasks</a></nav>
    <main>
      <DeepTasks
        {view}
        on
        busy={params.get('busy') ?? ''}
        error={params.get('error') ?? ''}
        check={ask('check')}
        cancel={ask('cancel')}
        add={ask('add')}
        remove={(name) => {
          asked.push(`remove ${name}`);
          view.folders = view.folders.filter((folder) => folder.name !== name);
          view.on &&= view.folders.length > 0;
        }}
        turn={async (on) => {
          asked.push(`turn ${on}`);
          if (params.has('fails')) throw new Error('invented');
          if (!params.has('refuse')) view.on = on;
        }}
      />
    </main>
  </div>
</Sheet>
<output hidden>{asked.join(', ')}</output>
