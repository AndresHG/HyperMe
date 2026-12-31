<script lang="ts" module>
  interface Removed {
    text: string;
    putBack: () => void;
  }
  // Those removed here, the last one last. It outlives a redraw of the page, as their ⌘Z does.
  let removed = $state<Removed[]>([]);
</script>

<script lang="ts">
  // "From your meetings" (specs/1293-meetings, R-36, R-37): the user's own open items, apart from the
  // to-dos until accepted. They are not counted, and alert nobody.
  import { onDestroy, onMount } from 'svelte';
  import { commands, on, type MeetingWaiting } from '../lib/ipc';
  import MeetingItem from '../lib/pieces/MeetingItem.svelte';
  import { undoesWith, undoneBy } from '../lib/remind';
  import Button from '../lib/ui/Button.svelte';

  /** The items shown while it is folded, as the to-dos that are not for now. */
  const ROWS = 3;

  let items = $state.raw<MeetingWaiting[]>([]);
  let acting = $state(false);
  let notice = $state('');
  let all = $state(false);
  const last = $derived(removed.at(-1));

  async function load() {
    try {
      items = await commands.meetingsWaiting();
    } catch (e) {
      notice = String(e);
    }
  }

  /** `false` when the item no longer waits: its meeting was deleted, or its notes made again. */
  async function act(action: () => Promise<boolean>): Promise<boolean | null> {
    if (acting) return null;
    acting = true;
    notice = '';
    let done: boolean | null = null;
    try {
      done = await action();
      if (!done) notice = 'The notes changed since this page showed them, so nothing was done.';
    } catch (e) {
      notice = String(e);
    }
    await load();
    acting = false;
    return done;
  }

  async function remove({ line }: MeetingWaiting) {
    if (!(await act(() => commands.meetingsRemove(line.id)))) return;
    const entry: Removed = {
      text: line.text,
      putBack: async () => {
        // After a failure it stays on offer. `false` says that there is nothing to put back.
        undoneBy(entry.putBack);
        if ((await act(() => commands.meetingsPutBack(line.id))) === null) undoesWith(entry.putBack);
        else removed = removed.filter((r) => r.putBack !== entry.putBack);
      },
    };
    undoesWith(entry.putBack);
    removed = [...removed, entry];
  }

  const stop = on('home://refresh', (target) => {
    if (target === 'meetings') load();
  });
  onMount(load);
  onDestroy(() => {
    stop.then((off) => off());
  });
</script>

{#if items.length || last || notice}
  <div class="group" id="from-meetings" role="group" aria-label="From your meetings">
    <h2>From your meetings{items.length ? ` · ${items.length}` : ''}</h2>
    {#if notice}<p class="notice" role="status">{notice}</p>{/if}
    <ul>
      {#each all ? items : items.slice(0, ROWS) as item (item.line.id)}
        <li data-item={item.line.id}>
          <MeetingItem
            line={item.line}
            {acting}
            leads={() => () => (location.hash = `meetings/${item.meeting}`)}
            accept={(title) => act(() => commands.meetingsAccept(item.meeting, item.line.id, title))}
            remove={() => remove(item)}
          />
        </li>
      {/each}
    </ul>
    {#if items.length > ROWS}
      <Button variant="borderless" size="small" aria-expanded={all} onclick={() => (all = !all)}>
        {all ? 'Show less' : `Show ${items.length - ROWS} more`}
      </Button>
    {/if}
    {#if last}
      <p class="notice" id="removed-item" role="status">
        Removed: <q>{last.text}</q>
        <button type="button" class="link" onclick={last.putBack}>Undo ⌘Z</button>
      </p>
    {/if}
  </div>
{/if}

<style>
  .group { margin: var(--space-6) var(--space-2) 0; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-1); padding: var(--space-2) 0; }
  li + li { border-top: var(--border-width) solid var(--color-separator); }
  .notice { margin: 0; padding: var(--space-2) 0; color: var(--color-label-secondary); }
  .link { border: 0; background: none; color: var(--color-accent-text); font: inherit; padding: 0; cursor: pointer; }
</style>
