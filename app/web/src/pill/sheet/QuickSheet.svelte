<script lang="ts">
  // The quick sheet (spec 391, R-14 to R-28, R-44; docs/ux/quick-sheet-0-2.svg): the date and
  // Open in HyperMe, four tabs with their counts, and each tab's rows, drawn with Home's own
  // pieces (D-7) and dark in both appearances (R-15). Its data comes from the reads Home's pages
  // already make, with a limit, and nothing leaves the Mac (R-28). The panel never takes focus:
  // its keys come from Rust's card-keys tap as `sheet-key` events (R-25). The ask box is slice 4.
  import { onDestroy, onMount } from 'svelte';
  import { dayFormat } from '../../lib/format';
  import {
    commands,
    on,
    type ChatThread,
    type ChatTurn,
    type CloseOfferView,
    type Item,
    type SheetTab,
    type SheetToday,
    type TaskAction,
    type WaitingView,
  } from '../../lib/ipc';
  import Turn from '../../lib/pieces/ChatTurn.svelte';
  import DictationText from '../../lib/pieces/DictationText.svelte';
  import MeetingLine from '../../lib/pieces/MeetingLine.svelte';
  import TaskRow from '../../lib/pieces/TaskRow.svelte';
  import WaitingRow from '../../lib/pieces/WaitingRow.svelte';

  let { keys, onclose }: { keys: string | null; onclose: () => void } = $props();

  /** Today's lines read at most: more than any sheet shows. */
  const TODAY_LIMIT = 20;
  /** The last ten dictations (R-21). */
  const DICTATIONS = 10;
  const TABS: { id: SheetTab; label: string }[] = [
    { id: 'today', label: 'Today' },
    { id: 'waiting', label: 'Waiting' },
    { id: 'chat', label: 'Chat' },
    { id: 'dictations', label: 'Dictations' },
  ];

  /** A tab's data: not read yet, read, or failed (design.md, failure modes). */
  type Load<T> = { state: 'none' } | { state: 'ready'; value: T } | { state: 'failed' };
  const none = { state: 'none' } as const;

  let ready = $state(false);
  let tab = $state<SheetTab>('today');
  let empty = $state<string[]>([]);
  let today = $state<Load<SheetToday>>(none);
  let waiting = $state<WaitingView[]>([]);
  let chat = $state<Load<{ thread: ChatThread | null; turns: ChatTurn[] }>>(none);
  let dictations = $state<Load<Item[]>>(none);
  let selected = $state(-1);
  // Tasks marked done while this sheet is open, newest last: ⌘Z takes back the newest (R-18).
  let undo: number[] = [];
  // A task action on its way: ↵ again meanwhile does nothing, so a fast double ↵ never acts
  // twice (review of PR 425).
  let busy = false;
  let note = $state('');
  // "Close … in GitHub too?" after Done on a mirrored issue, asked in the note line (owner,
  // 4 December 2026, R-18): ↵ or Yes closes it there; any other key, a tab switch or closing the
  // sheet leaves the offer unanswered and the issue open. Never answered No for the owner.
  let offer = $state<CloseOfferView | null>(null);
  // ↵ answers the offer only once it has been on screen this long, and never when a key came
  // while Done was running: that offer is click-only (review of PR 446). A ↵ too early is
  // swallowed, never taken as Done on the next row.
  const OFFER_ARM_MS = 400;
  let offerAt = 0;
  let offerKeys = $state(false);
  let keyedWhileActing = false;

  const date = dayFormat.format(new Date());
  const held = $derived(keys === 'held');
  const hint = $derived(keys === 'click' ? 'Click to choose' : keys === 'unavailable' ? 'Keys need Accessibility · click' : '');
  const lines = $derived(today.state === 'ready' ? today.value.page.lines : []);
  const items = $derived(dictations.state === 'ready' ? dictations.value : []);
  const counts = $derived<Record<SheetTab, number>>({
    today: today.state === 'ready' ? today.value.count : 0,
    waiting: waiting.length,
    chat: 0,
    dictations: 0,
  });
  /** How many rows ↑ and ↓ move through on the tab shown. */
  const rows = $derived(tab === 'today' ? lines.length : tab === 'waiting' ? waiting.length : tab === 'dictations' ? items.length : 0);
  const emptyLine = (t: SheetTab) => empty[TABS.findIndex((x) => x.id === t)] ?? '';

  async function readToday() {
    try {
      today = { state: 'ready', value: await commands.sheetToday(TODAY_LIMIT) };
    } catch {
      today = { state: 'failed' };
    }
  }

  async function readChat() {
    try {
      const [thread] = await commands.chatThreads(null, 1);
      chat = { state: 'ready', value: { thread: thread ?? null, turns: thread ? await commands.chatTurns(thread.id) : [] } };
    } catch {
      chat = { state: 'failed' };
    }
  }

  async function readDictations() {
    try {
      dictations = { state: 'ready', value: await commands.homePage(null, DICTATIONS) };
    } catch {
      dictations = { state: 'failed' };
    }
  }

  /** Reads the tab's data again as it is shown (R-28). */
  function read(t: SheetTab) {
    if (t === 'today') return readToday();
    if (t === 'waiting') return commands.homeWaiting().then((w) => (waiting = w)).catch(() => {});
    if (t === 'chat') return readChat();
    return readDictations();
  }

  function show(t: SheetTab) {
    offer = null;
    tab = t;
    selected = -1;
    read(t);
  }

  async function act(id: number, action: TaskAction, value: string | null = null) {
    if (busy) return;
    busy = true;
    offer = null;
    keyedWhileActing = false;
    try {
      const asked = await commands.tasksAct(id, action, value);
      if (action === 'done') {
        undo.push(id);
        offer = asked;
        offerAt = performance.now();
        offerKeys = !keyedWhileActing;
        note = asked ? '' : 'Done · ⌘Z to undo';
      }
    } catch (e) {
      note = String(e);
    }
    await readToday();
    selected = Math.min(selected, lines.length - 1);
    busy = false;
  }

  /** Yes to the offer: the issue is closed in GitHub, through the command Home's Today uses. */
  async function closeAtSource(asked: CloseOfferView) {
    offer = null;
    note = await commands.tasksCloseAtSource(asked.task, true).catch((e) => String(e));
  }

  async function undoDone() {
    const id = undo.at(-1);
    if (id === undefined || busy) return;
    busy = true;
    try {
      await commands.tasksAct(id, 'undone', null);
      // Taken off the list only once it is undone, so a failed ⌘Z can be tried again.
      undo.pop();
      note = '';
    } catch (e) {
      note = String(e);
    }
    await readToday();
    busy = false;
  }

  function review(item: WaitingView) {
    commands.sheetReview(item.review).catch((e) => (note = String(e)));
  }

  async function copy(item: Item) {
    await commands.homeCopy(item.id).then(() => (note = 'Copied')).catch((e) => (note = String(e)));
  }

  async function paste(item: Item) {
    const outcome = await commands.homePaste(item.id).catch((e) => ({ pasted: false, notice: String(e) }));
    note = outcome.notice ?? (outcome.pasted ? 'Pasted' : 'Copied');
  }

  /** Open in HyperMe ⌘↑ (R-27): Home at the same place, then the sheet closes. */
  async function popOut(t: SheetTab = tab, thread: number | null = null) {
    await commands.sheetPopOut(t, thread).catch(() => {});
    onclose();
  }

  /** ↵: the selected row's main action; ⌘↵: its second (R-25). */
  function main(second: boolean) {
    const line = lines[selected];
    const wait = waiting[selected];
    const item = items[selected];
    if (tab === 'today' && line && !second) act(line.id, 'done');
    else if (tab === 'waiting' && wait && !second) review(wait);
    else if (tab === 'dictations' && item) (second ? paste : copy)(item);
  }

  function key(k: string) {
    commands.sheetTouched();
    if (busy) keyedWhileActing = true;
    // While the offer is asked, an armed ↵ answers it and an early one is swallowed; any other
    // key leaves it unanswered and does its own job.
    if (offer) {
      if (k === 'enter') {
        if (offerKeys && performance.now() - offerAt >= OFFER_ARM_MS) closeAtSource(offer);
        return;
      }
      offer = null;
    }
    if (k === 'up') selected = rows ? Math.max(0, selected - 1) : -1;
    else if (k === 'down') selected = rows ? Math.min(rows - 1, selected + 1) : -1;
    else if (k === 'enter' || k === 'cmd-enter') main(k === 'cmd-enter');
    else if (k === 'undo') undoDone();
    else if (k === 'pop-out') popOut(tab, tab === 'chat' && chat.state === 'ready' ? (chat.value.thread?.id ?? null) : null);
    else if (k === 'escape') onclose();
    else if (k.startsWith('tab-')) {
      const t = TABS[Number(k.slice(4)) - 1];
      if (t) show(t.id);
    }
  }

  // A move or press on the sheet keeps it open for two more quiet minutes (R-26); at most one
  // touch a second reaches Rust.
  let touchedAt = 0;
  function touched() {
    const now = Date.now();
    if (now - touchedAt < 1000) return;
    touchedAt = now;
    commands.sheetTouched();
  }

  onMount(() => {
    const off = on('sheet-key', key);
    commands
      .sheetOpen(TODAY_LIMIT)
      .then((opened) => {
        empty = opened.empty;
        waiting = opened.waiting;
        today = opened.today ? { state: 'ready', value: opened.today } : { state: 'failed' };
        tab = opened.tab;
        ready = true;
        // The sheet's first frame with content, for the live check (R-32); Rust writes a mark
        // only while measuring.
        requestAnimationFrame(() => requestAnimationFrame(() => commands.pillDrawn('sheet')));
        if (tab === 'chat' || tab === 'dictations') read(tab);
      })
      // Refused (the 0.2 preview is off) or unreadable: nothing to show.
      .catch(() => onclose());
    return () => off.then((u) => u());
  });

  // However it closes, Rust keeps the tab it closed on (R-14).
  onDestroy(() => {
    if (ready) commands.sheetClosed(tab).catch(() => {});
  });
</script>

{#if ready}
  <!-- Pointer moves only keep the sheet open; nothing is chosen by them. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div id="sheet" class="scheme-dark" aria-label="Quick sheet" onpointermove={touched} onpointerdown={touched}>
    <header>
      <span class="date">{date}</span>
      <button class="pop" onclick={() => key('pop-out')}>Open in HyperMe{#if held}<kbd>⌘↑</kbd>{/if}</button>
    </header>
    <div class="tabs" role="tablist">
      {#each TABS as t (t.id)}
        <button role="tab" class="tab" aria-selected={tab === t.id} onclick={() => show(t.id)}
          >{t.label}{#if counts[t.id]}<span class="count">{counts[t.id]}</span>{/if}</button
        >
      {/each}
    </div>
    <div class="content" role="tabpanel">
      {#if tab === 'today'}
        {#if today.state === 'failed'}
          <p class="unread">Could not load <button onclick={readToday}>Retry</button></p>
        {:else if today.state === 'ready'}
          {@const page = today.value.page}
          {#if page.meetings[0]}
            <MeetingLine meeting={page.meetings[0]} next onjoin={(link) => commands.tasksOpenMeeting(link).catch((e) => (note = String(e)))} />
          {/if}
          <div class="list">
            {#each page.lines as line, i (line.id)}
              <TaskRow {line} actions={['done']} selected={i === selected} act={(action, value) => act(line.id, action, value)} />
            {/each}
          </div>
          {#if !page.lines.length && !page.done_today}<p class="empty">{emptyLine('today')}</p>{/if}
          {#if page.done_today}<p class="done-line">{page.done_today} done</p>{/if}
        {/if}
      {:else if tab === 'waiting'}
        <div class="list">
          {#each waiting as item, i (i)}
            <WaitingRow {item} selected={i === selected} onreview={() => review(item)} />
          {:else}
            <p class="empty">{emptyLine('waiting')}</p>
          {/each}
        </div>
      {:else if tab === 'chat'}
        {#if chat.state === 'failed'}
          <p class="unread">Could not load <button onclick={readChat}>Retry</button></p>
        {:else if chat.state === 'ready'}
          {#if chat.value.thread}
            {#each chat.value.turns as t (t.id)}
              <Turn
                question={t.question}
                answer={t.answer ?? null}
                failed={t.state === 'failed' ? (t.message ?? 'The answer failed') : null}
                pending={t.state === 'asking'}
                onlink={(href) => commands.chatOpenLink(href).catch((e) => (note = String(e)))}
              />
            {/each}
            <button class="older" onclick={() => popOut('chat', null)}>Older chats in HyperMe</button>
          {:else}
            <p class="empty">{emptyLine('chat')}</p>
          {/if}
        {/if}
      {:else if dictations.state === 'failed'}
        <p class="unread">Could not load <button onclick={readDictations}>Retry</button></p>
      {:else if dictations.state === 'ready'}
        <div class="list">
          {#each dictations.value as item, i (item.id)}
            <!-- A click copies (R-21); ↵ does the same from the keys. -->
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <div class="dictation" class:sel={i === selected} onclick={(e) => !(e.target as Element).closest('button') && copy(item)}>
              <DictationText {item} line />
              {#if item.state === 'failed'}<button class="retry" onclick={() => commands.homeRetry(item.id).catch((e) => (note = String(e)))}>Retry</button>{/if}
            </div>
          {:else}
            <p class="empty">{emptyLine('dictations')}</p>
          {/each}
        </div>
      {/if}
    </div>
    <footer>
      {#if offer}
        <!-- The offer's question is the app's own words around the issue's name: plain text. -->
        <span class="note ask" aria-live="polite">{offer.question}</span>
        <button class="yes" onclick={() => offer && closeAtSource(offer)}>Yes{#if held && offerKeys}<kbd>↵</kbd>{/if}</button>
      {:else}
        <span class="note" aria-live="polite">{note}</span>
      {/if}
      {#if hint}<span class="hint">{hint}</span>{/if}
    </footer>
  </div>
{/if}

<style>
  /* Dark in both appearances (R-15), with the pill's card radius; Home's pieces inside take the
     dark values from the `scheme-dark` scope (tokens.css). macOS draws the panel's shadow. */
  #sheet {
    color-scheme: dark;
    width: 100%; height: 100%; display: flex; flex-direction: column; overflow: hidden;
    border-radius: var(--radius-sheet); background: var(--color-content-bg);
    box-shadow: inset 0 0 0 1px var(--color-separator); color: var(--color-label);
    font: var(--text-body) var(--font-system);
    /* It rises from the bubble with the one spring (R-15); the panel took its size first. */
    transform-origin: bottom center;
    animation: rise var(--duration) var(--easing);
  }
  @keyframes rise { from { transform: translateY(8px) scale(0.96); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) {
    /* Reduce motion: a short cross-fade instead of the spring. */
    #sheet { animation: fade 120ms linear; }
    @keyframes fade { from { opacity: 0; } }
  }
  header { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-4) 0; }
  .date { flex: 1; min-width: 0; font: var(--weight-semibold) var(--text-title3) var(--font-system); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  button { font: inherit; color: inherit; }
  .pop, .older { flex: none; border: 0; background: none; padding: 0; color: var(--color-accent-text); font-size: var(--text-callout); }
  .older { margin: var(--space-3) var(--space-2) 0; }
  kbd { font: inherit; opacity: 0.7; margin-left: var(--space-1); }
  .tabs { display: flex; gap: var(--space-1); padding: var(--space-3) var(--space-4) var(--space-2); border-bottom: 1px solid var(--color-separator); }
  .tab { display: flex; align-items: center; gap: var(--space-1); height: var(--control-height); padding: 0 var(--space-2); border: 0; border-radius: var(--radius-control); background: none; color: var(--color-label-secondary); font-size: var(--text-callout); font-weight: var(--weight-medium); white-space: nowrap; }
  .tab:hover { background: var(--color-hover); }
  .tab[aria-selected='true'] { background: var(--color-fill); color: var(--color-label); }
  .count { padding: 0 var(--space-1); border-radius: var(--radius-capsule); background: var(--color-accent-soft); color: var(--color-accent-text); font-size: var(--text-caption); }
  .content { flex: 1; min-height: 0; overflow-y: auto; padding: var(--space-2) var(--space-4); }
  .list { display: flex; flex-direction: column; gap: var(--space-1); }
  .empty, .done-line { margin: var(--space-3) var(--space-2) 0; color: var(--color-label-secondary); }
  .unread { display: flex; align-items: center; gap: var(--space-2); margin: var(--space-3) var(--space-2) 0; color: var(--color-label-secondary); }
  .unread button, .retry { flex: none; font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); }
  .retry { align-self: center; color: var(--color-orange-text); }
  .dictation { display: grid; grid-template-columns: 44px minmax(0, 1fr) auto; column-gap: var(--space-3); align-items: start; padding: var(--space-2); border-radius: var(--radius-control); }
  .dictation:hover { background: var(--color-hover); }
  .dictation.sel { background: var(--color-accent-soft); }
  footer { display: flex; align-items: center; gap: var(--space-2); height: var(--row-height); padding: 0 var(--space-4); border-top: 1px solid var(--color-separator); font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .note { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .hint { flex: none; color: var(--color-label-tertiary); }
  .ask { color: var(--color-label); }
  .yes { flex: none; font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-accent-soft); color: var(--color-accent-text); }
</style>
