<script lang="ts">
  // Where a line of a meeting's notes comes from (specs/1293-meetings, R-32, R-33). What people said is
  // only ever drawn as text.
  import type { MeetingLine } from '../ipc';
  import { clock } from '../format';

  interface Props {
    line: MeetingLine;
    /** What a press on a quote does, if it leads anywhere: the turn it came from. */
    leads: (turn: number) => (() => void) | undefined;
  }
  let { line, leads }: Props = $props();

  const WHO: Record<string, string> = { me: 'Me', them: 'Others', room: 'Room' };
</script>

{#each line.quotes as q, i (i)}
  {@const go = leads(q.turn)}
  <div class="quote">
    {#if go}
      <button type="button" class="link" onclick={go}>{WHO[q.side]}, {clock(q.at)}</button>
    {:else}
      <!-- Its turn is of a reading before this one. -->
      <span>{WHO[q.side]}, {clock(q.at)}</span>
    {/if}
    {#if q.words}<q>{q.words}</q>{/if}
    {#if q.heard}<span>Heard as: <q>{q.heard}</q></span>{/if}
  </div>
{/each}

<style>
  .link { border: 0; background: none; color: var(--color-accent-text); font: inherit; padding: 0; cursor: pointer; }
  q { user-select: text; -webkit-user-select: text; overflow-wrap: anywhere; }
  .quote { display: flex; flex-wrap: wrap; gap: var(--space-2); color: var(--color-label-secondary); font-size: var(--text-subheadline); }
</style>
