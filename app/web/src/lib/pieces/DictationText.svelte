<script lang="ts">
  // A dictation's time, its whole text with the search's marks (or why it failed), and the app
  // with its tags. Shared by Home's History rows and the quick sheet's Dictations tab (spec 391,
  // R-21, R-44, D-7). It draws two cells of its row's grid (`display: contents`), so each list
  // keeps its own columns and tools; `line` cuts the text to one line, as the sheet shows it.
  import { marks, timeFormat } from '../format';
  import type { Item } from '../ipc';

  let {
    item,
    words = [],
    working = false,
    line = false,
    onfixtext,
  }: {
    item: Item;
    words?: string[];
    working?: boolean;
    line?: boolean;
    /** A selection in the text, maybe the word to fix (History, R-17). */
    onfixtext?: () => void;
  } = $props();

  const failed = $derived(item.state === 'failed');
</script>

<div class="cells" data-piece="dictation-text">
  <time>{timeFormat.format(new Date(item.started_ms))}</time>
  <div class="body">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <span class="text" class:failed class:working class:line onmouseup={onfixtext} ondblclick={() => onfixtext && setTimeout(onfixtext, 0)}>
      {#if failed}{item.message || 'Failed'}{:else}{#each marks(item.text || '', words) as piece, i (i)}{#if piece.marked}<mark
            >{piece.text}</mark
          >{:else}{piece.text}{/if}{/each}{/if}
    </span>
    <span class="app"
      >{item.app || ''}{#if item.instruction}<span class="tag edit" title="A voice edit of selected text: what you asked for">Edit · {item.instruction}</span
        >{/if}{#if item.sample}<span class="tag truth" title="Kept with its audio as ground truth for benchmarks">Ground truth</span>{/if}</span>
  </div>
</div>

<style>
  .cells { display: contents; }
  time { color: var(--color-label-secondary); font-variant-numeric: tabular-nums; font-size: var(--text-callout); line-height: 1.45; }
  .body { display: flex; flex-direction: column; gap: var(--space-1); min-width: 0; }
  .text { white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.45; -webkit-user-select: text; user-select: text; }
  .text.line { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .app { font-size: var(--text-subheadline); color: var(--color-label-secondary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .text.failed { color: var(--color-orange-text); }
  .text.working { color: var(--color-label-secondary); }
  /* A quiet tag after the app: Ground truth, and a voice edit's instruction (spec 151, R-28). */
  .tag { margin-left: var(--space-2); padding: 0 var(--space-1); border-radius: var(--radius-small); background: var(--color-accent-soft); color: var(--color-accent-text); font-size: var(--text-caption); }
  mark { background: color-mix(in srgb, var(--color-accent) 28%, transparent); color: inherit; border-radius: var(--radius-small); padding: 0 0; }
</style>
