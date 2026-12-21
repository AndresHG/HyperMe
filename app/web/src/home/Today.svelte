<script lang="ts">
  // Today (#92): tasks on the left in Things' style, the schedule on the right. Rolled over too
  // often, a task asks once below the list (R-14); tasks waiting on another sit under it (R-10).
  // Later (#531) lists the open tasks dated after today, by day, folded past a few rows.
  import { commands, type CloseOfferView, type TaskAction, type TodayPage } from '../lib/ipc';
  import MeetingLine from '../lib/pieces/MeetingLine.svelte';
  import TaskRow from '../lib/pieces/TaskRow.svelte';
  import Button from '../lib/ui/Button.svelte';

  /** Later's rows shown while it is folded (#531 AC-5). */
  const LATER_ROWS = 3;

  let page = $state<TodayPage | null>(null);
  let error = $state('');
  let failed = $state('');
  let draft = $state('');
  let adder = $state<HTMLInputElement>();
  // "Close … in GitHub too?" after a mirrored issue is ticked done (D-5): ↵ closes, Esc not now.
  let offer = $state<CloseOfferView | null>(null);
  let closing = $state(false);
  let closed = $state('');
  let laterOpen = $state(false);

  /** Reads the day again. */
  export async function load() {
    try {
      page = await commands.homeToday();
      failed = '';
    } catch (e) {
      failed = String(e);
    }
  }

  async function act(id: number, action: TaskAction, value: string | null = null) {
    try {
      const asked = await commands.tasksAct(id, action, value);
      if (asked) {
        if (offer) commands.tasksCloseAtSource(offer.task, false).catch(() => {});
        offer = asked;
        closed = '';
      }
    } catch (e) {
      error = String(e);
    }
    await load();
  }

  // Spec 381 R-5, R-9: Reply opens that thread in Gmail in the browser; nothing else.
  async function reply(id: number) {
    try {
      await commands.tasksReply(id);
    } catch (e) {
      error = String(e);
    }
  }

  // #1167: Open shows a GitHub or Linear issue's page in the browser; nothing is sent.
  async function openIssue(id: number) {
    try {
      await commands.tasksOpenIssue(id);
    } catch (e) {
      error = String(e);
    }
  }

  // Spec 381 R-11: Draft writes a reply on the pill's card; nothing is saved before ↵.
  async function draftReply(id: number) {
    try {
      await commands.tasksDraft(id);
    } catch (e) {
      error = String(e);
    }
  }

  async function answer(close: boolean) {
    if (!offer || closing) return;
    const task = offer.task;
    closing = close;
    try {
      closed = await commands.tasksCloseAtSource(task, close);
    } catch (e) {
      error = String(e);
    }
    closing = false;
    offer = null;
  }

  // The offer is a small dialog that takes focus when it appears. Only keys pressed while it
  // has focus count: ↵ on it closes at GitHub, Esc leaves the issue open, and its two buttons
  // work as buttons. A held key's repeat never counts, and keys meant for Settings, another
  // dialog or the New task field never reach it (coordinator's review of PR 346).
  function offerKeys(e: KeyboardEvent) {
    if (!offer || e.repeat || e.isComposing) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      answer(false);
    } else if (e.key === 'Enter' && e.target === e.currentTarget) {
      e.preventDefault();
      answer(true);
    }
  }

  function focusOffer(node: HTMLElement) {
    node.focus();
  }

  async function add(e: KeyboardEvent) {
    if (e.key !== 'Enter' || !draft.trim()) return;
    e.preventDefault();
    try {
      await commands.tasksAdd(draft);
      draft = '';
    } catch (err) {
      error = String(err);
    }
    await load();
    adder?.focus();
  }

  const left = $derived(page?.lines.length ?? 0);
  const laterCount = $derived(page?.later.reduce((n, d) => n + d.lines.length, 0) ?? 0);
  // Folded, the first rows across the days; a day with no row left is not shown.
  const laterShown = $derived.by(() => {
    let room = laterOpen ? Infinity : LATER_ROWS;
    return (page?.later ?? [])
      .map((d) => {
        const lines = d.lines.slice(0, room);
        room -= lines.length;
        return { ...d, lines };
      })
      .filter((d) => d.lines.length);
  });
  const next = $derived(page?.meetings.find((m) => m.now) ?? page?.meetings.find((m) => !m.past));

</script>

<div id="today-root">
  {#if failed}
    <p class="error">{failed}</p>
  {:else if page}
    {#if error}<p class="error">{error}</p>{/if}
    <div class="today">
      <div>
        <h2 class="tasks-title">Today · {page.done_today ? page.done_today + ' done, ' : ''}{left === 1 ? '1 to go' : left + ' to go'}</h2>
        <div class="tasks">
          {#each page.lines as line (line.id)}<TaskRow {line} act={(action, value) => act(line.id, action, value)} reply={() => reply(line.id)} draft={() => draftReply(line.id)} open={() => openIssue(line.id)} />{/each}
          <div class="adder">
            <span>+</span>
            <input class="add" bind:this={adder} bind:value={draft} placeholder="New task" aria-label="New task for today" onkeydown={add} />
          </div>
        </div>
        {#if offer}
          <div
            class="stale offer"
            role="alertdialog"
            aria-label={offer.question}
            tabindex="-1"
            use:focusOffer
            onkeydown={offerKeys}
          >
            <span class="what">{offer.question}</span>
            <button onclick={() => answer(false)}>Not now <kbd>esc</kbd></button>
            <button class="main" disabled={closing} onclick={() => answer(true)}>Close <kbd>↵</kbd></button>
          </div>
        {:else if closed}
          <p class="closed">{closed}</p>
        {/if}
        {#each page.lines.filter((l) => l.stale) as line (line.id)}
          <div class="stale">
            <span class="what"><b>{line.title}</b> has rolled over {line.rolled} times.</span>
            <button onclick={() => act(line.id, 'keep')}>Keep</button>
            <input
              type="date"
              min={page.tomorrow}
              aria-label="Pick a day for {line.title}"
              onchange={(e) => e.currentTarget.value && act(line.id, 'move', e.currentTarget.value)}
            />
            <button onclick={() => act(line.id, 'drop')}>Drop</button>
          </div>
        {/each}
        {#if page.waiting.length}
          <div class="waiting">
            <h2>Waiting on · {page.waiting.length}</h2>
            {#each page.waiting as w (w.id)}
              <div class="wait">
                <span class="title">{w.title}</span>
                {#if w.new}<span class="tag new">new</span>{/if}
                <span class="tag">after {w.on}</span>
              </div>
            {/each}
          </div>
        {/if}
        {#if laterCount}
          <div class="later" id="later">
            <h2>Later · {laterCount}</h2>
            {#each laterShown as d (d.day)}
              <h3>{d.label}</h3>
              <div class="tasks">
                {#each d.lines as line (line.id)}<TaskRow {line} actions={['done', 'rename', 'drop']} act={(action, value) => act(line.id, action, value)} open={() => openIssue(line.id)} />{/each}
              </div>
            {/each}
            {#if laterCount > LATER_ROWS}
              <Button variant="borderless" size="small" aria-expanded={laterOpen} onclick={() => (laterOpen = !laterOpen)}>
                {laterOpen ? 'Show less' : `Show ${laterCount - LATER_ROWS} more`}
              </Button>
            {/if}
          </div>
        {/if}
      </div>
      <aside>
        <h2>Schedule</h2>
        <div class="meets">
          {#each page.meetings as m, i (i)}
            <MeetingLine meeting={m} next={m === next} onjoin={(link) => commands.tasksOpenMeeting(link).catch((e) => (error = String(e)))} />
          {:else}
            <p class="quiet">No meetings today.</p>
          {/each}
        </div>
      </aside>
    </div>
  {/if}
</div>

<style>
  .today { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: var(--space-8); align-items: start; }
  .tasks-title { margin-left: var(--space-2); }
  .tasks { display: flex; flex-direction: column; gap: var(--space-1); }
  .adder { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2); border-radius: var(--radius-control); min-height: 38px; color: var(--color-label-secondary); }
  .adder:hover { background: var(--color-hover); }
  .adder span { width: 18px; text-align: center; font-size: var(--text-title3); line-height: 1; }
  .adder input { font: inherit; padding: var(--space-1) 0; border-radius: var(--radius-control); border: 0; background: transparent; color: inherit; flex: 1; outline: none; }
  .stale { display: flex; align-items: center; gap: var(--space-2); margin: var(--space-4) var(--space-2) 0; padding: var(--space-3) var(--space-3); border-radius: var(--radius-card); border: 1px dashed var(--color-separator); color: var(--color-label-secondary); }
  .stale .what { flex: 1; min-width: 0; }
  .stale > button, .stale > input { flex: none; }
  .stale b { color: var(--color-label); }
  .offer:focus-visible { outline: 2px solid var(--color-accent); outline-offset: 2px; }
  .closed { margin: var(--space-3) var(--space-2) 0; font-size: var(--text-callout); color: var(--color-label-secondary); }
  .stale button { font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); }
  .stale button:hover { border-color: var(--color-accent); }
  .stale input { font: inherit; font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); color: inherit; }
  .waiting { margin-top: var(--space-6); }
  .waiting h2 { margin-left: var(--space-2); }
  .wait { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2); color: var(--color-label-secondary); }
  .wait .title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .later { margin-top: var(--space-6); }
  .later h2 { margin-left: var(--space-2); }
  .later h3 { margin: var(--space-3) var(--space-2) var(--space-1); font-size: var(--text-callout); font-weight: var(--weight-semibold); color: var(--color-label-secondary); }
  .later :global(.button) { margin: var(--space-1) 0 0 var(--space-1); }
  .meets { display: flex; flex-direction: column; gap: var(--space-2); }
  .quiet { color: var(--color-label-secondary); padding: var(--space-2) var(--space-3); }
</style>
