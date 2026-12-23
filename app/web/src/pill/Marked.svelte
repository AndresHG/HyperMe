<script lang="ts">
  // A line of the agent's (spec 507 R-26, R-32) as plain text, never a link, with what to look at
  // twice in it marked, and why after it.
  import type { DraftNote } from '../lib/bindings';
  import { pieces } from './pieces';

  let { line }: { line: DraftNote } = $props();
  const parts = $derived(pieces(line.text, [...line.marked].sort((a, b) => line.text.indexOf(a) - line.text.indexOf(b))));
</script>

{#each parts as part, i (i)}{#if part.found}<span class="marked">{part.text}</span>{:else}{part.text}{/if}{/each}{#if line.words.length}{` · ${line.words.join(', ')}`}{/if}

<style>
  .marked { color: var(--color-orange-text); }
</style>
