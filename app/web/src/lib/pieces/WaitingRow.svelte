<script lang="ts">
  // One thing that waits for the owner's yes or answer (spec 391, R-17, R-19): where it comes
  // from, its one line as plain text, and Review, which opens the place its question lives. It
  // never approves, sends or creates. The quick sheet's Waiting tab draws it; Home's Home page
  // reads the same items (`home_waiting`) and draws them with it too once it lists them.
  import type { WaitingFrom, WaitingView } from '../ipc';

  let {
    item,
    selected = false,
    onreview,
  }: { item: WaitingView; selected?: boolean; onreview: () => void } = $props();

  const source: Record<WaitingFrom, string> = {
    connector: 'Needs your OK',
    stale_task: 'Rolled over',
    dictionary: 'Dictionary',
    proposals: 'Proposals',
  };
</script>

<div class="wait" class:sel={selected} data-piece="waiting-row">
  <span class="what">
    <span class="from">{source[item.from]}</span>
    <span class="summary">{item.summary}</span>
  </span>
  <button onclick={onreview}>Review</button>
</div>

<style>
  .wait { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2); border-radius: var(--radius-control); min-height: 38px; }
  .wait:hover { background: var(--color-hover); }
  .wait.sel { background: var(--color-accent-soft); }
  .what { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .from { font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .summary { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button { flex: none; font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); color: var(--color-label); }
  button:hover { border-color: var(--color-accent); }
</style>
