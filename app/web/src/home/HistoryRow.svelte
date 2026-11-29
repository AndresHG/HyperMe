<script lang="ts">
  // One dictation in History (R-8, R-11, R-13 to R-18), a row of its day's card: the time, the
  // whole text with the search's marks, the app, and on hover Play, Copy, Correct and ⋯, as in
  // Wispr Flow. A click opens its details sheet. Under the text, the bar shows the step in
  // progress (Correct, Fix a word, Delete) or a notice. The flag icon is kept for Send feedback
  // (#295).
  import type { Item } from '../lib/ipc';
  import { marks, timeFormat } from './format';
  import Icon from './Icon.svelte';
  import { player, toggle } from './player.svelte';
  import { stateOf } from './rows.svelte';
  import { openSettings } from './settings.svelte';

  let {
    item,
    words,
    first,
    last,
    selected,
    top,
    measured,
    onselect,
    ondetails,
    onrun,
    onmenu,
    onfixtext,
    onsendfix,
    onsendcorrect,
  }: {
    item: Item;
    words: string[];
    first: boolean;
    last: boolean;
    selected: boolean;
    top: number;
    /** The open row's height, once drawn. */
    measured: (height: number) => void;
    onselect: () => void;
    /** Opens the details sheet. */
    ondetails: () => void;
    onrun: (action: string) => void;
    onmenu: () => void;
    /** A selection in the text, maybe the word to fix (R-17). */
    onfixtext: () => void;
    onsendfix: () => void;
    /** Save as ground truth (spec 267, R-4). */
    onsendcorrect: () => void;
  } = $props();

  const row = $derived(stateOf(item.id));
  const failed = $derived(item.state === 'failed');
  const open = $derived(Boolean(row.mode || row.working || row.say || failed));
  const playing = $derived(player.id === item.id && player.playing);
  const has = (id: string) => item.actions.some((a) => a.id === id);
  let node = $state<HTMLDivElement>();
  let fixInput = $state<HTMLInputElement>();
  let correctInput = $state<HTMLTextAreaElement>();

  // Every row is measured, so the rows under it sit right: the text is never cut.
  $effect(() => {
    if (!node) return;
    const el = node;
    const observer = new ResizeObserver(() => measured(el.offsetHeight));
    observer.observe(el);
    return () => observer.disconnect();
  });

  $effect(() => {
    if (row.mode?.kind === 'fix-type') fixInput?.focus();
  });

  // Spec 267, R-4: Correct opens the whole text, selected, ready to type over.
  $effect(() => {
    if (row.mode?.kind !== 'correct' || !correctInput) return;
    correctInput.focus();
    correctInput.select();
  });

  /** Focuses the row, for the arrow keys. */
  export function focus() {
    node?.focus({ preventScroll: true });
  }
  /** Where the row is on screen, for the menu. */
  export function box() {
    return node?.getBoundingClientRect();
  }
</script>

<!-- The arrow keys move the selection (History's keys); a click selects. -->
<!-- The keys open the details too (Space, in History's keys). -->
<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  bind:this={node}
  class="row"
  class:failed
  class:first
  class:last
  class:sel={selected}
  class:working={row.working}
  data-id={item.id}
  tabindex="-1"
  style:top="{top}px"
  onmousedown={(e) => {
    if (!(e.target as Element).closest('.bar, .tools')) onselect();
  }}
  onclick={(e) => {
    // A click opens the details, unless it selected words (Fix a word) or a step is open.
    if ((e.target as Element).closest('.bar, .tools') || row.mode || String(window.getSelection() || '')) return;
    ondetails();
  }}
>
  <time>{timeFormat.format(new Date(item.started_ms))}</time>
  <div class="body">
    <span class="text" onmouseup={onfixtext} ondblclick={() => setTimeout(onfixtext, 0)}>
      {#if failed}{item.message || 'Failed'}{:else}{#each marks(item.text || '', words) as piece, i (i)}{#if piece.marked}<mark
            >{piece.text}</mark
          >{:else}{piece.text}{/if}{/each}{/if}
    </span>
    <span class="app"
      >{item.app || ''}{#if item.instruction}<span class="edit" title="A voice edit of selected text: what you asked for">Edit · {item.instruction}</span
        >{/if}{#if item.sample}<span class="truth" title="Kept with its audio as ground truth for benchmarks">Ground truth</span>{/if}</span>
  </div>
  <!-- The tools on hover, as in Wispr Flow: Play, Copy, Correct and the rest under ⋯ (⌘K); a
       failed dictation shows Retry instead (R-13, R-16). -->
  <div class="tools">
    {#if failed}
      {#if has('retry')}<button class="retry" onclick={() => onrun('retry')}>Retry</button>{/if}
    {:else}
      {#if item.has_audio}<button
          class="icon"
          class:on={playing}
          title={playing ? 'Pause' : 'Play'}
          aria-label={playing ? 'Pause' : 'Play'}
          onclick={() => toggle(item.id, item.audio_ms / 1000)}><Icon name={playing ? 'pause' : 'play'} size={14} /></button
        >{/if}
      {#if has('copy')}<button class="icon" title="Copy" aria-label="Copy" onclick={() => onrun('copy')}><Icon name="copy" size={14} /></button>{/if}
      {#if has('correct')}<button class="icon" title="Correct for ground truth" aria-label="Correct for ground truth" onclick={() => onrun('correct')}
          ><Icon name="pencil" size={14} /></button
        >{/if}
    {/if}
    <button
      class="icon"
      title="More"
      aria-label="More actions"
      onclick={() => {
        onselect();
        onmenu();
      }}><Icon name="more" size={14} /></button
    >
  </div>
  {#if open}
    <div class="bar">
      {#if row.mode?.kind === 'confirm-delete'}
        <span class="ask"
          >Delete this dictation and its audio?{#if item.sample} Its ground truth stays.{/if} <kbd>↵</kbd> Delete · <kbd>Esc</kbd> Keep</span
        >
      {:else if row.mode?.kind === 'correct'}
        {@const mode = row.mode}
        <textarea
          bind:this={correctInput}
          bind:value={mode.text}
          rows="3"
          aria-label="The text as it should have been"
          onkeydown={(e) => {
            if (e.key === 'Enter' && e.metaKey) {
              e.preventDefault();
              e.stopPropagation();
              onsendcorrect();
            }
            if (e.key === 'Escape') {
              e.preventDefault();
              e.stopPropagation();
              row.mode = null;
            }
          }}
        ></textarea>
        <span class="say">Type it as it should have been. <kbd>⌘↵</kbd> Save as ground truth · <kbd>Esc</kbd> Cancel</span>
      {:else if row.mode?.kind === 'fix-select'}
        <span class="say">Select the wrong word in the text, or double-click it. <kbd>Esc</kbd> Cancel</span>
      {:else if row.mode?.kind === 'fix-type'}
        {@const mode = row.mode}
        <span class="say">“{mode.heard}” should be: </span>
        <input
          bind:this={fixInput}
          bind:value={mode.wanted}
          placeholder="Should be"
          aria-label="What “{mode.heard}” should be"
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              e.stopPropagation();
              onsendfix();
            }
            if (e.key === 'Escape') {
              e.preventDefault();
              e.stopPropagation();
              row.mode = null;
            }
          }}
        />
        <span class="say"> <kbd>↵</kbd></span>
      {:else if row.mode?.kind === 'fix-confirm'}
        <span class="ask warn">“{row.mode.heard}” is a common word and will be replaced everywhere. <kbd>↵</kbd> Replace anyway · <kbd>Esc</kbd> Cancel</span>
      {:else if row.working}
        <span class="say">Working…</span>
      {:else}
        <!-- Spec 200, R-12: a failed item can be reported, its trace leading the issue. -->
        {#if failed}<button onclick={() => openSettings('diagnostics/report/' + item.id)}>Report a problem</button>{/if}
        {#if row.say}<span class="say" class:bad={row.say.bad}>{row.say.text}</span>{/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  /* A row of its day's card (docs/DESIGN.md: card radius, separators, the 4-point grid). */
  .row { position: absolute; left: 0; right: 0; display: grid; grid-template-columns: 56px minmax(0, 1fr) 112px; column-gap: var(--space-3); align-items: start; padding: var(--space-3) var(--space-4); background: var(--color-card-bg); border: var(--border-width) solid var(--color-separator); border-top-width: 0; cursor: default; outline: none; }
  .row.first { border-top-width: var(--border-width); border-top-left-radius: var(--radius-card); border-top-right-radius: var(--radius-card); }
  .row.last { border-bottom-left-radius: var(--radius-card); border-bottom-right-radius: var(--radius-card); }
  .row:hover { background: var(--color-hover); }
  .row.sel { background: var(--color-accent-soft); }
  time { color: var(--color-label-secondary); font-variant-numeric: tabular-nums; font-size: var(--text-callout); line-height: 1.45; }
  .body { display: flex; flex-direction: column; gap: var(--space-1); min-width: 0; }
  .text { white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.45; -webkit-user-select: text; user-select: text; }
  .app { font-size: var(--text-subheadline); color: var(--color-label-secondary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row.failed .text { color: var(--color-orange-text); }
  .tools { grid-column: 3; grid-row: 1; justify-self: end; display: flex; gap: var(--space-1); visibility: hidden; }
  .row:hover .tools, .row.sel .tools, .row.failed .tools, .tools:has(.on) { visibility: visible; }
  .icon { width: var(--control-height); height: var(--control-height); border-radius: var(--radius-control); border: 0; background: transparent; color: var(--color-label-secondary); display: flex; align-items: center; justify-content: center; padding: 0; }
  .icon:hover { background: var(--color-hover); color: var(--color-label); }
  .icon:active, .icon.on { background: var(--color-pressed); color: var(--color-label); }
  .retry { padding: var(--space-1) var(--space-3); border-radius: var(--radius-control); border: var(--border-width) solid var(--color-raw); background: transparent; color: var(--color-orange-text); font-size: var(--text-callout); font-weight: 600; }
  .bar { grid-column: 2 / -1; display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; padding-top: var(--space-2); font-size: var(--text-callout); }
  .bar button { font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: var(--border-width) solid var(--color-separator); background: var(--color-content-bg); }
  .bar button:hover { border-color: var(--color-accent); }
  .say { color: var(--color-label-secondary); }
  .say.bad { color: var(--color-red); }
  .ask { color: var(--color-label); }
  .ask.warn { color: var(--color-orange-text); }
  kbd { font: var(--text-subheadline) var(--font-system); color: var(--color-label-secondary); padding: 0 var(--space-1); }
  textarea { flex: 1 1 100%; font: inherit; font-size: var(--text-body); line-height: 1.45; padding: var(--space-2); border-radius: var(--radius-control); border: var(--border-width) solid var(--color-accent); background: var(--color-content-bg); color: inherit; resize: vertical; }
  /* Spec 151, R-28: a voice edit names its instruction, in the same quiet tag as Ground truth. */
  .edit { margin-left: var(--space-2); padding: 0 var(--space-1); border-radius: var(--radius-small); background: var(--color-accent-soft); color: var(--color-accent-text); font-size: var(--text-caption); }
  .truth { margin-left: var(--space-2); padding: 0 var(--space-1); border-radius: var(--radius-small); background: var(--color-accent-soft); color: var(--color-accent-text); font-size: var(--text-caption); }
  input { font: inherit; font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: var(--border-width) solid var(--color-accent); background: var(--color-content-bg); color: inherit; width: 200px; }
  .row.working .text { color: var(--color-label-secondary); }
  mark { background: color-mix(in srgb, var(--color-accent) 28%, transparent); color: inherit; border-radius: var(--radius-small); padding: 0 0; }
</style>
