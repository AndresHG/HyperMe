<script lang="ts">
  // Commands (#231; docs/ux/commands-page.md, docs/ux/commands-page.svg): every command Hyper
  // ran, newest first by day, 50 at a time; what was said, what Hyper did and how it ended; Undo
  // until midnight for a local action, Open for an outside one; a details sheet with what Hyper
  // understood, the steps in plain words (the raw call behind Show details) and the timing.
  import { onMount } from 'svelte';
  import { commands, on, type CommandRow, type HomeInfo, type TraceView } from '../lib/ipc';
  import { Button, Segmented, Sheet } from '../lib/ui';
  import { groupByDay, timeFormat } from '../lib/format';
  import Icon from './Icon.svelte';

  let { info }: { info: HomeInfo | null } = $props();
  const PAGE = 50;
  const STAGE_NAMES: Record<string, string> = {
    speech: 'Speech',
    dictionary: 'Dictionary',
    router: 'Keywords',
    classifier: 'Classifier',
    fields: 'Tool call',
  };
  const OUTCOME: Record<string, string> = {
    done: 'Done',
    confirmed: 'Confirmed',
    dropped: 'Dropped',
    undone: 'Undone',
    failed: 'Failed',
    took_too_long: 'Took too long',
    unknown: 'Unknown',
  };
  let rows = $state<CommandRow[]>([]);
  let filter = $state<'all' | 'done' | 'needs_look'>('all');
  let query = $state('');
  let more = $state(false);
  let error = $state('');
  let editedSince = $state<number | null>(null);
  let nothingLeft = $state<number | null>(null);
  let details = $state<CommandRow | null>(null);
  let trace = $state<TraceView | null>(null);
  let raw = $state(false);
  let loads = 0;

  // A to-do or an event Hyper prepared itself (spec 922, slice 7): its row keeps that, not what was asked.
  const prepared = $derived((details?.tool === 'add_tasks' || details?.tool === 'create_event') && !details.said && !!details.field);

  const days = $derived(groupByDay(rows, (r) => r.started_ms));

  async function load(append = false) {
    const mine = ++loads;
    const last = append ? rows.at(-1) : undefined;
    try {
      const page = await commands.commandsPage(last ? [last.started_ms, last.id] : null, PAGE, filter, query);
      if (mine !== loads) return;
      rows = append ? [...rows, ...page] : page;
      more = page.length === PAGE;
      error = '';
    } catch (e) {
      if (mine === loads) error = String(e);
    }
  }

  async function undo(row: CommandRow, anyway = false) {
    try {
      const outcome = await commands.commandUndo(row.id, anyway);
      editedSince = outcome === 'edited_since' ? row.id : null;
      nothingLeft = outcome === 'nothing_left' ? row.id : null;
      if (outcome !== 'edited_since') await load();
    } catch (e) {
      error = String(e);
    }
  }

  /** Retry (AC-6): the words worked out again; the card asks for ↵ before anything is saved. */
  async function retry(row: CommandRow) {
    try {
      await commands.commandRetry(row.id);
      error = '';
    } catch (e) {
      error = String(e);
    }
  }

  async function open(row: CommandRow) {
    details = row;
    raw = false;
    // The command's own trace, by the key its row keeps (review of PR 365).
    trace = await commands.commandTrace(row.id).catch(() => null);
  }

  async function remove(row: CommandRow) {
    await commands.commandDelete(row.id).catch((e) => (error = String(e)));
    details = null;
    await load();
  }

  /** "Title: Call the dentist · When: tomorrow at 10" from the call's fields. */
  function understood(fields: string | null): string[] {
    if (!fields) return [];
    try {
      const value = JSON.parse(fields);
      const lines: string[] = [];
      const walk = (v: unknown, key: string) => {
        if (v === null || v === undefined) return;
        if (Array.isArray(v)) v.forEach((item) => walk(item, key));
        else if (typeof v === 'object') Object.entries(v as Record<string, unknown>).forEach(([k, x]) => walk(x, k));
        else lines.push(`${key.charAt(0).toUpperCase()}${key.slice(1).replace(/_/g, ' ')}: ${v}`);
      };
      walk(value, 'value');
      return lines;
    } catch {
      return [];
    }
  }

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function searched() {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => load(), 120);
  }

  onMount(() => {
    load();
    // A command ended (#284): its row arrives without resetting the page.
    const stop = on('home://refresh', (target) => {
      if (target === 'commands') load();
    });
    return () => {
      clearTimeout(searchTimer);
      stop.then((unlisten) => unlisten());
    };
  });
</script>

<section id="page-commands" aria-labelledby="commands-title">
  <header>
    <div>
      <h1 id="commands-title">Commands</h1>
      <p class="lead">What Hyper did for you, newest first. Undo a task change until midnight.</p>
    </div>
    <label class="search" id="commands-search">
      <Icon name="search" size={14} stroke={1.5} />
      <input bind:value={query} oninput={searched} type="search" placeholder="Search commands" aria-label="Search commands" autocomplete="off" />
    </label>
  </header>
  <div class="filters">
    <Segmented
      name="commands-filter"
      label="Show"
      bind:value={filter}
      options={[
        { value: 'all', label: 'All' },
        { value: 'done', label: 'Done' },
        { value: 'needs_look', label: 'Needs a look' },
      ]}
      onchange={() => load()}
    />
  </div>
  {#if info && !info.history}
    <p class="note" id="commands-history-off">History is off, so nothing you said is kept. Undo works until midnight or until HyperMe quits, whichever comes first.</p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#each days as day (day.label)}
    <h2>{day.label}</h2>
    <div class="day">
      {#each day.items as r (r.id)}
        <div class="row" role="button" tabindex="0" onclick={() => open(r)} onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && open(r)}>
          <span class="time">{timeFormat.format(r.started_ms)}</span>
          <span class="what">
            {#if r.said}<span class="said">{r.said}</span>{/if}
            <span class="did">{r.label}{r.field ? ` · ${r.field}` : ''}{r.retry_of != null ? ' · retry' : ''}</span>
          </span>
          <span class="tag" class:warn={['failed', 'took_too_long', 'dropped', 'unknown'].includes(r.outcome)}>{OUTCOME[r.outcome] ?? r.outcome}</span>
          <span class="act">
            {#if nothingLeft === r.id}
              <span class="ask">Nothing left to undo</span>
            {:else if editedSince === r.id}
              <span class="ask">Edited since. Undo anyway?</span>
              <Button size="small" onclick={(e: MouseEvent) => { e.stopPropagation(); undo(r, true); }}>Undo anyway</Button>
              <Button size="small" variant="borderless" onclick={(e: MouseEvent) => { e.stopPropagation(); editedSince = null; }}>Cancel</Button>
            {:else if r.can_undo && r.class === 'local'}
              <Button size="small" onclick={(e: MouseEvent) => { e.stopPropagation(); undo(r); }}>Undo</Button>
            {:else if ['failed', 'took_too_long', 'dropped'].includes(r.outcome) && r.said}
              <Button size="small" onclick={(e: MouseEvent) => { e.stopPropagation(); retry(r); }}>Retry</Button>
            {:else if r.link && /^https?:\/\/[^\s/]/.test(r.link)}
              <Button size="small" onclick={(e: MouseEvent) => { e.stopPropagation(); commands.chatOpenLink(r.link ?? '', null).catch((why: unknown) => (error = String(why))); }}>Open</Button>
            {/if}
          </span>
        </div>
      {/each}
    </div>
  {:else}
    <p class="empty">{query.trim() ? 'No command holds those words.' : 'Say "Hyper, remind me to…" and it shows here.'}</p>
  {/each}
  {#if more}<Button onclick={() => load(true)}>Show more</Button>{/if}
</section>

<Sheet open={details !== null} label="Command" size="medium" onclose={() => (details = null)}>
  {#if details}
    <div class="details" id="command-details">
      {#if !prepared}
        <h2>You said</h2>
        <p>{details.said ?? 'Not kept: history is off.'}</p>
      {/if}
      <h2>Hyper understood</h2>
      <p>{details.label}{prepared ? ` · ${details.field}` : ''}</p>
      {#each understood(details.fields ?? null) as line, i (i)}<p class="field">{line}</p>{/each}
      {#if details.retry_of != null}<p class="field" id="command-retry-of">A retry of an earlier command</p>{/if}
      <h2>Steps</h2>
      <ol>
        {#each details.steps as step, i (i)}<li>{step}</li>{:else}<li>{OUTCOME[details.outcome]}</li>{/each}
      </ol>
      <button class="link" onclick={() => (raw = !raw)}>{raw ? 'Hide details' : 'Show details'}</button>
      {#if raw}<pre class="raw">{details.tool}{details.fields ? `\n${details.fields}` : ''}</pre>{/if}
      {#if trace}
        <h2>Timing</h2>
        {#each trace.bars as b (b.stage)}
          <div class="bar"><span>{STAGE_NAMES[b.stage] ?? b.stage}</span><i style="width: {Math.min(100, (b.duration_ms ?? 0) / 20)}%"></i><em>{Math.round(b.duration_ms ?? 0)} ms</em></div>
        {/each}
      {/if}
      <div class="buttons">
        {#if details.said}<Button size="small" onclick={() => navigator.clipboard.writeText(details?.said ?? '')}>Copy what you said</Button>{/if}
        <Button size="small" variant="borderless" onclick={() => details && remove(details)}>Delete</Button>
      </div>
    </div>
  {/if}
</Sheet>

<style>
  header { display: flex; align-items: flex-start; gap: var(--space-3); margin-bottom: var(--space-3); }
  header > div { flex: 1; }
  .search { display: flex; align-items: center; gap: var(--space-2); width: 220px; flex: none; padding: var(--space-2) var(--space-3); border: 1px solid var(--color-separator); border-radius: var(--radius-control); background: var(--color-content-bg); color: var(--color-label-secondary); }
  .search:focus-within { border-color: var(--color-accent); box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 22%, transparent); }
  .search input { border: 0; outline: none; background: transparent; color: var(--color-label); font: inherit; flex: 1; min-width: 0; }
  .filters { margin-bottom: var(--space-3); }
  .note { color: var(--color-label-secondary); margin: 0 0 var(--space-3); }
  h2 { font-size: var(--text-subheadline); color: var(--color-label-secondary); margin: var(--space-4) 0 var(--space-2); font-weight: 600; }
  .day { border: 1px solid var(--color-separator); border-radius: var(--radius-card); background: var(--color-content-bg); }
  .row { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3); border-bottom: 1px solid var(--color-separator); cursor: default; }
  .row:last-child { border-bottom: 0; }
  .row:hover { background: var(--color-fill); }
  .time { color: var(--color-label-tertiary); font-size: var(--text-subheadline); flex: none; width: 44px; }
  .what { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .said { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .did { color: var(--color-label-secondary); font-size: var(--text-subheadline); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .act { display: flex; align-items: center; gap: var(--space-1); flex: none; }
  .ask { color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .details h2:first-child { margin-top: 0; }
  .details p { margin: 0 0 var(--space-1); }
  .field { color: var(--color-label-secondary); }
  ol { margin: 0; padding-left: var(--space-5); }
  .link { border: 0; background: none; color: var(--color-accent-text); font: inherit; padding: 0; margin-top: var(--space-2); cursor: pointer; }
  .raw { font-family: var(--font-mono); font-size: var(--text-subheadline); background: var(--color-fill); padding: var(--space-2); border-radius: var(--radius-control); white-space: pre-wrap; overflow-wrap: anywhere; }
  .bar { display: flex; align-items: center; gap: var(--space-2); font-size: var(--text-subheadline); }
  .bar span { width: 88px; color: var(--color-label-secondary); }
  .bar i { height: 8px; border-radius: var(--radius-capsule); background: var(--color-accent); min-width: 2px; }
  .bar em { font-style: normal; color: var(--color-label-tertiary); }
  .buttons { display: flex; gap: var(--space-2); margin-top: var(--space-4); }
</style>
