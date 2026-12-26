<script lang="ts">
  // What is said in a meeting while it is recorded (specs/1293-meetings, section 6.2b). Asking for it
  // is what keeps it being read, and its words are only here and in the app's memory: when this goes,
  // so do they. What people said is drawn as text, never as HTML.
  import { onMount, tick } from 'svelte';
  import { clock } from '../format';
  import { commands, type LiveLine } from '../ipc';

  let { id, who }: { id: string; who: Record<string, string> } = $props();

  const EACH = 300;
  // Closer to its end than this, it follows the last line.
  const NEAR = 24;

  let epoch = 0;
  let settled = $state.raw<LiveLine[]>([]);
  let changing = $state.raw<LiveLine[]>([]);
  let note = $state('');
  let box = $state<HTMLElement>();

  // They settle in another order than they were said in.
  const lines = $derived(
    [...settled.map((line, n) => ({ ...line, key: `${n}`, sure: true })), ...changing.map((line) => ({ ...line, key: `${line.side} ${line.start_ms}`, sure: false }))]
      .sort((a, b) => a.start_ms - b.start_ms),
  );

  onMount(() => {
    let left = false;
    let timer: ReturnType<typeof setTimeout>;
    async function ask() {
      const live = await commands.meetingsLive(id, epoch, settled.length).catch(() => null);
      if (left) return;
      if (live) {
        const follows = !box || box.scrollHeight - box.scrollTop - box.clientHeight < NEAR;
        const again = live.epoch !== epoch;
        epoch = live.epoch;
        if (again || live.lines.length) settled = again ? live.lines : [...settled, ...live.lines];
        changing = live.changing;
        note = live.note;
        await tick();
        if (follows && box) box.scrollTop = box.scrollHeight;
      } else {
        // Not recorded any more: its words go now, not when the page hears of it.
        settled = [];
        changing = [];
        note = '';
      }
      if (!left) timer = setTimeout(ask, EACH);
    }
    void ask();
    return () => {
      left = true;
      clearTimeout(timer);
    };
  });
</script>

<div id="live">
  {#if note}<p class="note">{note}</p>{/if}
  {#if lines.length}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="box" bind:this={box} tabindex="0" role="region" aria-label="Live text">
      <ol>
        {#each lines as line (line.key)}
          <li class:changing={!line.sure}>
            <span class="clock">{clock(line.start_ms)}</span>
            <span class="who">{who[line.side]}</span>
            <span class="words">{line.words}</span>
          </li>
        {/each}
      </ol>
    </div>
  {/if}
</div>

<style>
  #live { display: flex; flex-direction: column; gap: var(--space-2); }
  p, ol { margin: 0; }
  ol { list-style: none; padding: 0; }
  .note, .clock, .who { color: var(--color-label-secondary); }
  .box { max-height: 360px; overflow-y: auto; border-top: var(--border-width) solid var(--color-separator); padding-top: var(--space-2); }
  li { display: grid; grid-template-columns: 60px 60px 1fr; gap: var(--space-2); padding: var(--space-1) 0; }
  .clock { font-variant-numeric: tabular-nums; }
  .words { user-select: text; -webkit-user-select: text; overflow-wrap: anywhere; }
  .changing .words { color: var(--color-label-secondary); }
</style>
