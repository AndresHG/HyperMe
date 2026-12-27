<script lang="ts">
  // Settings, Deep tasks (specs/507-check-it, R-1 to R-10): Claude Code and its check, the folders,
  // the switch. It draws what it is given and asks for each change; the app decides.
  import { Button, Switch } from '../../lib/ui';
  import { missing, said, type DeepTasks } from './words';

  let {
    view,
    on,
    error = '',
    check,
    cancel,
    add,
    remove,
    turn,
  }: {
    view: DeepTasks;
    on: boolean;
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

  // The switch shows what is saved, also when the change was refused.
  async function flip(e: Event & { currentTarget: HTMLInputElement }) {
    const input = e.currentTarget;
    await turn(input.checked);
    input.checked = view.on;
  }
</script>

<section id="deep-tasks" class:on>
  <h1>Deep tasks</h1>
  <p class="lead">
    A deep task gives one email, and what it needs to answer it, to your own Claude Code. It can read the folders you add here, your Claude Code tools and
    the web. It can't change files or send anything.
  </p>
  <p class="lead">
    What it reads goes to Anthropic through your own account and counts towards your plan or key. Claude Code keeps the conversation on this Mac. If your
    company manages Claude Code, its own rules and hooks still run.
  </p>
  <p class="lead">
    Deep tasks use the account your Claude Code is signed in with. A key in your Terminal isn't used. Before you press Enter, the card says what Claude Code
    tells HyperMe about it.
  </p>

  <h2>Claude Code</h2>
  <div class="rows-card">
    <div class="row" data-words="deep tasks claude code check version">
      <div class="what" role="status">
        <span class={now.tone}>{now.title}</span>{#each now.lines as line (line)}<small>{line}</small>{/each}
      </div>
      {#if now.button}<Button onclick={now.button === 'Cancel' ? cancel : check}>{now.button}</Button>{/if}
    </div>
  </div>

  <h2>Folders it can read</h2>
  <div class="rows-card">
    {#each view.folders as folder (folder.name)}
      <div class="row" data-words="deep tasks folder project">
        <div class="what">{folder.name}<small class="path">{folder.path}</small></div>
        <Button size="small" aria-label={`Remove ${folder.name}`} onclick={() => remove(folder.name)}>Remove</Button>
      </div>
    {/each}
    <div class="row" data-words="deep tasks add folder project">
      <div class="what">
        {view.folders.length ? 'Another folder' : 'No folder yet'}<small
          >{view.folders.length >= view.most_folders ? `At most ${view.most_folders} folders.` : 'Files that usually hold passwords or keys stay closed.'}</small
        >{#if error}<small class="bad" role="alert">{error}</small>{/if}
      </div>
      <Button disabled={view.folders.length >= view.most_folders} onclick={add}>Add folder…</Button>
    </div>
  </div>

  <h2>Use it</h2>
  <div class="rows-card">
    <div class="row" data-words="deep tasks turn on off switch">
      <div class="what">
        Deep tasks<small>{lacks ?? 'Adds Deep task to the card of an email draft. Nothing starts until you press it.'}</small>
      </div>
      <Switch aria-label="Deep tasks" checked={view.on} disabled={!!lacks} onchange={flip} />
    </div>
  </div>
</section>

<style>
  h2 { font: 600 var(--text-body) var(--font-system); margin: var(--space-4) 0 0; }
  .what { min-width: 0; }
  .path { overflow-wrap: anywhere; user-select: text; }
</style>
