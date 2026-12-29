<script lang="ts">
  // Settings, a sheet inside Home (V0.1 redesign; spec 257, R-10): the sidebar of sections and
  // one section at a time. Its code is its own chunk, loaded the first time the sheet opens; it is
  // made fresh each time the sheet opens and dropped when it closes.
  import { onMount, tick } from 'svelte';
  import { sheet } from '../home/settings.svelte';
  import { commands } from '../lib/ipc';
  import About from './About.svelte';
  import Advanced from './Advanced.svelte';
  import Connectors from './connectors/Connectors.svelte';
  import Deep from './deep/Deep.svelte';
  import Diagnostics from './Diagnostics.svelte';
  import General from './General.svelte';
  import Knowledge from './Knowledge.svelte';
  import Meetings from './Meetings.svelte';
  import Privacy from './Privacy.svelte';
  import Providers from './providers/Providers.svelte';
  import Setup from './Setup.svelte';
  import Shortcuts from './Shortcuts.svelte';
  import { provideSettings, Settings } from './state.svelte';
  import './settings.css';

  const s = provideSettings(new Settings());

  let root = $state<HTMLElement>();
  let main = $state<HTMLElement>();
  let query = $state('');
  /** While searching: the sections with a matching row. */
  let found = $state<string[]>([]);

  const links = $derived<({ id: string; title: string } | string)[]>([
    { id: 'setup', title: 'Setup check' },
    'Everyday',
    { id: 'general', title: 'General' },
    { id: 'shortcuts', title: 'Shortcuts' },
    // #1502: once the app has said its choices.
    ...(s.meetings ? [{ id: 'meetings', title: 'Meetings' }] : []),
    'AI models',
    { id: 'speech', title: 'Speech to text' },
    { id: 'language', title: 'Language model' },
    // Spec 27, R-25: the Commands model, when Rust lists its role.
    ...(s.view?.roles.some((r) => r.role === 'commands') ? [{ id: 'commands', title: 'Voice commands' }] : []),
    'Setup',
    { id: 'connectors', title: 'Connectors' },
    ...(s.deep ? [{ id: 'deep-tasks', title: 'Deep tasks' }] : []),
    { id: 'knowledge', title: 'Knowledge' },
    { id: 'privacy', title: 'Privacy' },
    { id: 'diagnostics', title: 'Diagnostics' },
    { id: 'advanced', title: 'Advanced' },
    { id: 'about', title: 'About' },
  ]);

  /** Whether a section shows: the one chosen, or while searching, each with a matching row. */
  const shown = (id: string) => (query.trim() ? found.includes(id) : s.section === id);

  // Each visit opens its section at the top.
  $effect(() => {
    void sheet.visit;
    requestAnimationFrame(() => main && (main.scrollTop = 0));
  });

  // docs/UX.md rule 6: search finds every setting by its name and common words.
  $effect(() => {
    const q = query.trim().toLowerCase();
    tick().then(() => {
      if (!root) return;
      const sections: string[] = [];
      for (const row of root.querySelectorAll<HTMLElement>('main :is(.row, [data-search])')) {
        const miss = !!q && !(row.textContent + ' ' + (row.dataset.words ?? '')).toLowerCase().includes(q);
        row.classList.toggle('miss', miss);
        if (!miss && !row.classList.contains('hidden')) sections.push(row.closest('section')?.id ?? '');
      }
      found = sections;
    });
  });

  // The sheet closes with its × or Esc (Home's Sheet), unless Esc belongs to a field with text.
  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && e.target instanceof HTMLInputElement && e.target.value) e.preventDefault();
  }

  onMount(() => {
    root?.focus();
    s.refresh();
  });
</script>

<div class="settings ui-native" bind:this={root} tabindex="-1" role="presentation" {onkeydown}>
  <nav>
    <input type="search" placeholder="Search settings" aria-label="Search settings" bind:value={query} />
    {#each links as link (typeof link === 'string' ? link : link.id)}
      {#if typeof link === 'string'}
        <div class="group">{link}</div>
      {:else if link.id !== 'advanced' || s.advanced}
        <a href={'#' + link.id} class:on={s.section === link.id} onclick={(e) => (e.preventDefault(), s.go(link.id))}>{link.title}</a>
      {/if}
    {/each}
  </nav>
  <main bind:this={main}>
    <button id="sheet-x" aria-label="Close settings" title="Close (Esc)" onclick={() => s.close()}>×</button>
    {#if s.banner}
      <div id="banner">
        <span>Saved. Restart HyperMe to use the new settings.</span>
        <button class="main" onclick={() => commands.appRestart()}>Restart HyperMe</button>
      </div>
    {/if}
    <Setup on={shown('setup')} />
    <General on={shown('general')} />
    <Shortcuts on={shown('shortcuts')} />
    {#if s.meetings}<Meetings m={s.meetings} on={shown('meetings')} />{/if}
    <Providers {shown} />
    <Connectors on={shown('connectors')} />
    <Deep on={shown('deep-tasks')} />
    <Knowledge on={shown('knowledge')} />
    <Privacy on={shown('privacy')} />
    <Diagnostics on={shown('diagnostics')} />
    <Advanced on={shown('advanced')} />
    <About on={shown('about')} />
    <p id="error" class="bad">{s.error}</p>
  </main>
</div>

<style>
  #sheet-x {
    position: fixed; top: 12px; right: 14px; width: 28px; height: 28px; padding: 0; border-radius: var(--radius-capsule);
    border: 0; background: var(--color-separator); font-size: var(--text-title3); line-height: 1; z-index: 5;
  }
  #sheet-x:hover { background: var(--color-control-border); }
  #banner {
    display: flex; position: sticky; top: 0; margin: calc(-1 * var(--space-6)) calc(-1 * var(--space-8)) var(--space-4);
    padding: var(--space-3) var(--space-8); background: var(--color-accent-soft); border-bottom: 1px solid var(--color-separator);
    align-items: center; justify-content: space-between;
  }
</style>
