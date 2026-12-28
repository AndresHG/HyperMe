<script lang="ts">
  // Settings, Deep tasks (specs/507-check-it, R-1 to R-10): Claude Code and its check, the folders,
  // the switch. It draws what it is given and asks for each change; the app decides.
  import { tick } from 'svelte';
  import type { DeepTasks } from '../../lib/ipc';
  import { Button, Switch } from '../../lib/ui';
  import { missing, said } from './words';

  let {
    view,
    on,
    busy = '',
    error = '',
    check,
    cancel,
    add,
    remove,
    turn,
  }: {
    view: DeepTasks;
    on: boolean;
    /** Why the check did not begin. */
    busy?: string;
    /** Why the last folder was not added. */
    error?: string;
    check: () => void;
    cancel: () => void;
    add: () => void;
    remove: (name: string) => void;
    /** Resolves when the app has answered, with `view` as it is then. */
    turn: (on: boolean) => Promise<void>;
  } = $props();

  const now = $derived(said(view));
  const lacks = $derived(missing(view));

  // The switch follows the pointer at once, then shows what is saved, also when the change was
  // refused or the app gave no answer.
  let shown = $derived(view.on);
  async function flip(value: boolean) {
    shown = value;
    await tick();
    try {
      await turn(value);
    } finally {
      shown = view.on;
    }
  }
</script>

<section id="deep-tasks" class:on>
  <h1>Deep tasks</h1>
  <p class="lead">
    A deep task gives up to the last three messages of an email thread, your name, your words, and what it needs to answer, to your own Claude Code. Each
    task can read the folder chosen on its card, your Claude Code tools and the web. HyperMe refuses commands, changes to files, and tools whose name says
    they send or change something. Your tool servers start with the task, and HyperMe can't see what they do by themselves.
  </p>
  <p class="lead">
    What Claude Code gets and reads goes to Anthropic through your own account and counts towards your plan or key. Web searches, the addresses it opens and
    what it asks your tool servers can leave this Mac too. Claude Code also keeps the conversation on this Mac. If your company manages Claude Code, its own
    rules and hooks still run.
  </p>
  <div class="rows-group">
    <h2>Claude Code</h2>
    <div class="rows-card">
      <div class="row" data-words="deep tasks claude code check version">
        <div class="what" role="status">
          <span class={now.tone}>{now.title}</span>{#each now.lines as line (line)}<small class="ui-selectable">{line}</small>{/each}{#if busy}<small class="bad" role="alert">{busy}</small>{/if}
        </div>
        {#if now.button}
          <Button variant={now.button === 'Check it' && !view.on ? 'primary' : 'default'} onclick={now.button === 'Cancel' ? cancel : check}>{now.button}</Button>
        {/if}
      </div>
    </div>
    <p class="lead">
      Deep tasks use the account your Claude Code is signed in with. A key in your Terminal isn't used. Before the task starts, its card says whether
      Claude Code reports a plan or a key. HyperMe can't tell one plan, or one key, from another.
    </p>
  </div>

  <div class="rows-group">
    <h2>Folders it can read</h2>
    <div class="rows-card">
      {#each view.folders as folder (folder.name)}
        <div class="row" data-words="deep tasks folder project">
          <div class="what">{folder.name}<small class="ui-selectable">{folder.path}</small></div>
          <Button aria-label={`Remove ${folder.name}`} onclick={() => remove(folder.name)}>Remove</Button>
        </div>
      {/each}
      <div class="row" data-words="deep tasks add folder project">
        <div class="what">
          {view.folders.length ? 'Another folder' : 'No folder yet'}<small
            >{view.folders.length >= view.most_folders ? `At most ${view.most_folders} folders.` : 'HyperMe refuses files named like those that hold passwords or keys.'}</small
          >{#if error}<small class="bad" role="alert">{error}</small>{/if}
        </div>
        <Button disabled={view.folders.length >= view.most_folders} onclick={add}>Add folder…</Button>
      </div>
    </div>
  </div>

  <div class="rows-group">
    <h2>Use it</h2>
    <div class="rows-card">
      <div class="row" data-words="deep tasks turn on off switch">
        <div class="what">
          <span class:off={!!lacks}>Deep tasks</span><small>{lacks ?? 'Adds Deep task to the card of an email draft. Nothing starts until you press it.'}</small>
        </div>
        <Switch aria-label="Deep tasks" bind:checked={() => shown, (value) => flip(value ?? false)} disabled={!!lacks} />
      </div>
    </div>
  </div>
</section>

<style>
  .what { min-width: 0; }
  .what small { overflow-wrap: anywhere; }
  .off { color: var(--color-label-tertiary); }
  .rows-group > .lead { margin: calc(-1 * var(--space-2)) 0 var(--space-4); }
</style>
