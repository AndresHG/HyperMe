<script lang="ts">
  // Home → Calendar (specs/232-calendar, slices A2 and A3): the Day and Week views with their
  // header, the states of R-16 to R-21, the details popover and the keys of R-22a. It opens on
  // today, in the view Rust remembers (R-2).
  //
  // Opening reads only the cache and the task store (R-12). A range outside the cache is asked
  // for after it has been shown for 300 ms, so a held arrow fetches only the range it stops on
  // (R-15); an answer for a range no longer shown is dropped here and in Rust. The page keeps nothing in
  // web storage (spec 98, R-24) and its one timer ticks the now line once a minute, only while
  // the page is visible (R-5, R-22).
  import { onDestroy, onMount } from 'svelte';
  import { commands, on, type EventRow, type GridItem, type RangeView, type TaskAction } from '../lib/ipc';
  import { Menu, Segmented, type MenuItem } from '../lib/ui';
  import { addDays, baseStart, blankDays, iso, minuteNow, mondayOf, selOf, shiftedStart, startShowing, stripOf, WINDOW_HOURS } from './calendar';
  import CalendarDay from './CalendarDay.svelte';
  import CalendarWeek from './CalendarWeek.svelte';
  import EventDetails from './EventDetails.svelte';
  import { openSettings } from './settings.svelte';

  /** How long a day must stay on screen before its fetch starts (R-15). */
  const WAIT_MS = 300;

  type View = 'day' | 'week';
  const VIEWS: { value: View; label: string }[] = [
    { value: 'day', label: 'Day' },
    { value: 'week', label: 'Week' },
  ];

  /** The day the views are about: Day shows it, Week shows its week. */
  let day = $state(iso(new Date()));
  /** Unknown until Rust answers, so the first read is already the right range (R-2, R-12). */
  let view = $state<View | null>(null);
  // Each answer replaces the range whole and nothing changes it in place, so it is held raw:
  // Svelte does not wrap every day, event and task of every answer (#499). The details likewise.
  let range = $state.raw<RangeView | null>(null);
  let fetching = $state(false);
  let error = $state('');
  let selected = $state<string | null>(null);
  let details = $state.raw<EventRow | null>(null);
  let nowMinute = $state(minuteNow());
  let menu = $state({ open: false, x: 0, y: 0 });
  // The hour window (R-3a to R-3c): how many hours the grid has room for, and the user's shift
  // in hours, kept while the range is shown.
  let hours = $state(WINDOW_HOURS);
  let shift = $state(0);

  const from = $derived(view === 'week' ? mondayOf(day) : day);
  const to = $derived(addDays(from, view === 'week' ? 7 : 1));
  const shownKey = () => `${from}/${to}`;

  let wait: ReturnType<typeof setTimeout> | undefined;
  // The range whose fetch has answered: a cache-only read that started before it and answers
  // after it must not take its events away again.
  let fetchedFor: string | null = null;
  // The latest fetch: only its own answer ends "fetching", never a stale one for an earlier
  // fetch of the same range (R-15).
  let fetchToken = 0;
  // The day it was when the shown answer was read: after midnight, or a long hidden stretch,
  // today's mark and the now line belong to another day, and the tick reads again (R-3, R-5).
  let readOn = '';
  // False once Calendar is gone: an answer that arrives after it starts nothing (R-14, R-22).
  let alive = true;
  // The view writes, one after another, so the last one chosen is the one kept (R-2).
  let viewSaved: Promise<unknown> = Promise.resolve();

  async function load(fetch = false) {
    if (!view || !alive) return;
    const key = shownKey();
    const mine = fetch ? ++fetchToken : 0;
    if (fetch) fetching = true;
    try {
      const answer = await commands.calendarRange(from, to, fetch);
      if (!alive) return;
      // An answer for a range no longer shown is dropped here, as in Rust (R-15).
      if (key !== shownKey() || answer.stale) return;
      if (answer.outside && !answer.fetched && fetchedFor === key) return;
      if (answer.outside && answer.fetched) fetchedFor = key;
      range = answer;
      readOn = iso(new Date());
      error = '';
      nowMinute = minuteNow();
      // Not while a fetch for this day runs: that would make a second call to Google.
      if (answer.outside && !answer.fetched && !fetch && !fetching) {
        clearTimeout(wait);
        wait = setTimeout(() => {
          if (alive && key === shownKey()) load(true);
        }, WAIT_MS);
      }
    } catch (e) {
      if (key === shownKey()) error = String(e);
    } finally {
      if (fetch && mine === fetchToken) fetching = false;
    }
  }

  function reset() {
    clearTimeout(wait);
    fetchedFor = null;
    selected = null;
    details = null;
    menu.open = false;
    fetching = false;
    fetchToken += 1;
    shift = 0;
    // A new range starts without the last one's error, so its own read shows "Loading…".
    error = '';
    load();
  }

  function go(to: string) {
    day = to;
    reset();
  }

  /** One day back or forward in Day view, one week in Week view (R-11). */
  function step(n: number) {
    go(addDays(day, view === 'week' ? 7 * n : n));
  }

  function setView(to: View, on: string = day) {
    if (to === view && on === day) return;
    viewSaved = viewSaved.then(() => commands.calendarViewSet(to)).catch((e) => (error = String(e)));
    view = to;
    go(on);
  }

  async function refresh() {
    const key = shownKey();
    await commands.calendarRefresh().catch((e) => (error = String(e)));
    await reload(key);
  }

  // Reads the shown range again, refetching it when it reaches outside the cache (R-17, R-19),
  // once: never beside a running fetch or the 300 ms wait, and never on an answer for the range
  // before (R-15). A held answer would otherwise hide what the cache picked up since: an event
  // added by voice, or one changed in Google (review of PR 553).
  async function reload(key: string) {
    const outside = range?.outside === true && `${range.from}/${range.to}` === key;
    if (outside && !fetching) clearTimeout(wait);
    await load(outside && !fetching);
  }

  async function act(id: number, action: TaskAction, value: string | null = null) {
    await commands.tasksAct(id, action, value).catch((e) => (error = String(e)));
    await load();
  }

  async function openEvent(event: EventRow) {
    if (!event.join && !event.google) {
      details = event;
      return;
    }
    await commands.calendarOpen(event.key, from, to).catch((e) => (error = String(e)));
  }

  function pick(item: GridItem, on: string) {
    selected = selOf(on, item);
    if (item.event) details = item.event;
  }

  function open(item: GridItem, on: string) {
    selected = selOf(on, item);
    if (item.event) openEvent(item.event);
  }

  // The answer for the range shown. Until it comes, an answer for the range before is not drawn
  // under the new title: the page shows the loading state.
  const current = $derived(range && range.from === from && range.to === to ? range : null);

  // Week's strip, from the same answer as the days: nothing of it is left under a new week's dates
  // while its answer is awaited (#1378).
  const strip = $derived(current && view === 'week' ? stripOf(current.days, current.bars) : []);

  // The range's events and tasks in the order shown, day by day: the strip (all-day events, then
  // tasks without a due time), then the grid top to bottom, for ↑ and ↓ (R-22a). Each is selected
  // by its day and key: an all-day event of several days is one stop, on its first day in the week
  // (#1378); a timed one over midnight is a stop in each day.
  const items = $derived<{ sel: string; item: GridItem; timed: boolean }[]>(
    current
      ? current.days.flatMap((d, i) => [
          ...(view === 'week'
            ? strip.filter((s) => s.first === i).map(({ sel, item }) => ({ sel, item, timed: false }))
            : [
                ...d.all_day.map((e) => ({ event: e, task: null, start: 0, end: 0, column: 0, columns: 1, past: false })),
                ...d.tasks.map((t) => ({ event: null, task: t, start: 0, end: 0, column: 0, columns: 1, past: false })),
              ].map((item) => ({ sel: selOf(d.day, item), item, timed: false }))),
          ...d.timed.map((item) => ({ sel: selOf(d.day, item), item, timed: true })),
        ])
      : [],
  );

  const selectedItem = $derived(items.find((i) => i.sel === selected)?.item);

  // ⌘K: the selected item's actions with their keys, as History lists them (R-22a).
  const menuItems = $derived<MenuItem[]>(
    selectedItem?.event
      ? [
          { id: 'details', label: 'Details', key: 'Space' },
          ...(selectedItem.event.join
            ? [{ id: 'open', label: 'Join', key: '↵' }]
            : selectedItem.event.google
              ? [{ id: 'open', label: 'Open in Google Calendar', key: '↵' }]
              : []),
        ]
      : selectedItem?.task
        ? [{ id: 'done', label: 'Done', key: '⌘↵' }]
        : [],
  );

  function run(action: string) {
    const item = selectedItem;
    if (!item) return;
    if (action === 'details' && item.event) details = item.event;
    else if (action === 'open' && item.event) openEvent(item.event);
    else if (action === 'done' && item.task) act(item.task.id, 'done');
  }

  function openMenu() {
    if (!menuItems.length || !selected) return;
    const el = document.querySelector(`[data-sel="${CSS.escape(selected)}"]`);
    const box = el?.getBoundingClientRect() ?? { left: 40, bottom: 100 };
    menu = { open: true, x: Math.min(window.innerWidth - 232, Math.max(12, box.left)), y: Math.min(window.innerHeight - 40 * menuItems.length - 12, box.bottom + 4) };
  }

  /** A field that takes typing. A radio of the view control does not: the letters still work. */
  function typing(target: EventTarget | null): boolean {
    const el = target as HTMLElement | null;
    if (!el) return false;
    if (el instanceof HTMLInputElement) return !['radio', 'checkbox', 'button'].includes(el.type);
    return el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable;
  }

  const onRadio = (target: EventTarget | null) => target instanceof HTMLInputElement && target.type === 'radio';

  function onkeydown(e: KeyboardEvent) {
    // The ⌘K menu takes its own keys first; the page waits until it closes.
    if (!view || menu.open) return;
    // ⌘R updates even from a field (a task being renamed); the other keys leave fields alone.
    if (e.metaKey && !e.altKey && !e.ctrlKey && e.key.toLowerCase() === 'r') {
      e.preventDefault();
      refresh();
      return;
    }
    if (typing(e.target)) return;
    if (e.metaKey && !e.altKey && !e.ctrlKey) {
      const key = e.key.toLowerCase();
      if (key === 'k') openMenu();
      else if (key === 'enter' && selectedItem?.task) act(selectedItem.task.id, 'done');
      else return;
      e.preventDefault();
      return;
    }
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    // ⇧↑ ⇧↓ move the hour window (R-3c).
    if (e.shiftKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      e.preventDefault();
      shiftBy(e.key === 'ArrowUp' ? -1 : 1);
      return;
    }
    const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    // The view control's own arrows move between its choices, and a focused button (a day head,
    // Today) takes its own ↵ and Space.
    if (onRadio(e.target) && key.startsWith('Arrow')) return;
    if ((key === 'Enter' || key === ' ') && e.target instanceof HTMLButtonElement) return;
    if (key === 'Escape' && details) {
      details = null;
    } else if (key === 'ArrowLeft' || key === 'j') {
      step(-1);
    } else if (key === 'ArrowRight' || key === 'k') {
      step(1);
    } else if (key === 't') {
      go(iso(new Date()));
    } else if (key === 'd') {
      setView('day');
    } else if (key === 'w') {
      setView('week');
    } else if ((key === 'ArrowDown' || key === 'ArrowUp') && items.length) {
      const at = items.findIndex((i) => i.sel === selected);
      const next = key === 'ArrowDown' ? Math.min(items.length - 1, at + 1) : Math.max(0, at < 0 ? 0 : at - 1);
      const item = items[next];
      if (item) {
        selected = item.sel;
        // A timed item outside the window: the window moves to show it (R-3d).
        if (item.timed) reveal(item.item);
      }
    } else if (key === ' ' && selected) {
      if (selectedItem?.event) details = selectedItem.event;
    } else if (key === 'Enter' && selected) {
      if (selectedItem?.event) openEvent(selectedItem.event);
    } else {
      return;
    }
    e.preventDefault();
  }

  // The now line moves once a minute, only while the page is visible (R-5, R-22).
  let tick: ReturnType<typeof setInterval> | undefined;
  function onTick() {
    nowMinute = minuteNow();
    if (readOn && iso(new Date()) !== readOn) load();
  }
  function startTick() {
    stopTick();
    onTick();
    tick = setInterval(onTick, 60_000);
  }
  function stopTick() {
    clearInterval(tick);
    tick = undefined;
  }
  function onvisibility() {
    if (document.visibilityState === 'visible') startTick();
    else stopTick();
  }

  // A sync ended while Calendar is open: reload what changed (R-19).
  const stop = on('home://refresh', (target) => {
    if (target === 'calendar') reload(shownKey());
  });
  onMount(async () => {
    const saved = await commands.calendarViewGet().catch(() => 'week');
    if (!alive) return;
    view = saved === 'day' ? 'day' : 'week';
    load();
    if (document.visibilityState === 'visible') startTick();
  });
  onDestroy(() => {
    alive = false;
    clearTimeout(wait);
    stopTick();
    stop.then((off) => off());
    // The fetched day goes as soon as Calendar does (R-14, R-22).
    commands.calendarLeave().catch(() => {});
  });

  // The answer for the view shown: Week draws only a whole week's answer, Day one day's. After a
  // step, until the new range's first answer, its days show empty and loading: the grid stays and
  // only what changed is drawn again, never the range before (#499, R-16).
  const days = $derived(current?.days ?? (range ? blankDays(from, to) : null));

  // The hour window (R-3a to R-3d): today's from 3 hours before the current hour, moving with
  // the minute tick; 08:00 on a range without today; then the user's shift, inside the day.
  const base = $derived(baseStart(!!days?.some((d) => d.today), nowMinute, hours));
  const start = $derived(shiftedStart(base, shift, hours));
  function shiftBy(n: number) {
    shift = shiftedStart(base, shift + n, hours) - base;
  }
  function reveal(item: GridItem) {
    shift = startShowing(item, start, hours) - base;
  }
  // A failed read shows its error alone, never "Loading…" beside it (R-16).
  const loading = $derived(!!view && !error && (!current || (current.outside && !current.fetched)));
  const status = $derived(loading ? 'Loading…' : (current?.freshness ?? ''));
</script>

<svelte:window {onkeydown} />
<svelte:document onvisibilitychange={onvisibility} />

<section id="page-calendar" aria-label="Calendar">
  <header>
    <h1>Calendar</h1>
    <div class="nav">
      <button id="calendar-today" onclick={() => go(iso(new Date()))} title="Today (T)">Today</button>
      <button class="step" aria-label="Previous {view ?? 'day'}" title="Previous {view ?? 'day'} (←)" onclick={() => step(-1)}>‹</button>
      <button class="step" aria-label="Next {view ?? 'day'}" title="Next {view ?? 'day'} (→)" onclick={() => step(1)}>›</button>
    </div>
    <p class="lead"><span id="calendar-range">{current?.title ?? ''}</span>{#if status}<span class="status" id="calendar-status">{status}</span>{/if}</p>
    {#if view}
      <div id="calendar-view">
        <Segmented name="calendar-view" label="View" options={VIEWS} value={view} onchange={(v) => setView(v)} />
      </div>
    {/if}
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if current}
    {#if current.no_account}
      <p class="note" id="calendar-connect">Connect Google to see your calendar here <button class="link" onclick={() => openSettings('connectors')}>Open Connectors</button></p>
    {/if}
    {#each current.sign_in as label (label)}
      <p class="note warn" id="calendar-sign-in">
        Google asked you to sign in again ({label}){#if current.outside}: events not shown for this {view ?? 'day'}{/if}
        <button class="link" onclick={() => openSettings(`connectors/google:${label}`)}>Sign in</button>
      </p>
    {/each}
    {#each current.scope_missing as label (label)}
      <p class="note warn" id="calendar-scope">
        Google doesn't allow Hyper to read this account's calendar ({label})
        <button class="link" onclick={() => openSettings(`connectors/google:${label}`)}>Sign in again</button>
      </p>
    {/each}
    {#if current.withheld.length}
      <p class="note" id="calendar-withheld">Google withheld an event on {current.withheld.join(', ')} (data protection)</p>
    {/if}
    {#each current.failed as label (label)}
      <p class="note warn" id="calendar-failed">Could not reach Google Calendar ({label}) <button class="link" onclick={() => load(true)}>Try again</button></p>
    {/each}
    {#if current.offline}
      <p class="note" id="calendar-offline">Offline: events not shown</p>
    {/if}
  {/if}

  <div class="page">
    {#if days && view === 'week'}
      <CalendarWeek
        {days}
        {strip}
        {start}
        bind:hours
        {nowMinute}
        {selected}
        loading={loading || fetching}
        {pick}
        {open}
        act={(id, action, value) => act(id, action, value ?? null)}
        shift={shiftBy}
        {reveal}
        openDay={(d) => setView('day', d)}
      />
    {:else if days?.[0]}
      <CalendarDay
        day={days[0]}
        {start}
        bind:hours
        {nowMinute}
        {selected}
        loading={loading || fetching}
        {pick}
        {open}
        act={(id, action, value) => act(id, action, value ?? null)}
        shift={shiftBy}
        {reveal}
      />
    {/if}
    {#if details}
      <EventDetails event={details} open={() => details && openEvent(details)} close={() => (details = null)} />
    {/if}
  </div>
</section>

<Menu bind:open={menu.open} x={menu.x} y={menu.y} items={menuItems} onpick={run} />

<style>
  #page-calendar { max-width: none; height: 100%; display: flex; flex-direction: column; }
  /* One line (#1363): the title, Today and the arrows, the range over how fresh it is, the view. */
  header { flex-wrap: wrap; justify-content: flex-start; align-items: center; gap: var(--space-1) var(--space-2); margin-bottom: var(--space-2); }
  h1 { margin: 0; line-height: var(--leading-large-title); }
  /* Its two lines are taller than the title: the rest goes outside, so the title keeps its place. */
  .lead { display: flex; flex-direction: column; margin: calc(-1 * var(--space-1)) 0; white-space: nowrap; }
  #calendar-range { font-size: var(--text-title2); line-height: var(--leading-title2); color: var(--color-label); }
  .status { font-size: var(--text-subheadline); line-height: var(--leading-subheadline); color: var(--color-label-secondary); }
  /* Under Home's own width there is no room for the range beside the controls: a line of its own. */
  @media (max-width: 899px) {
    .lead { order: 1; flex: 1 0 100%; margin: 0; flex-direction: row; align-items: baseline; gap: var(--space-2); }
  }
  .nav { display: flex; align-items: center; gap: var(--space-1); }
  #calendar-view { margin-left: auto; }
  .nav button { font-size: var(--text-callout); height: var(--control-height); padding: 0 var(--space-3); border-radius: var(--radius-control); border: 1px solid var(--color-control-border); background: var(--color-control-bg); }
  .nav .step { padding: 0 var(--space-2); }
  .note { margin: 0 0 var(--space-2); font-size: var(--text-callout); color: var(--color-label-secondary); }
  .note.warn { color: var(--color-orange-text); }
  .link { border: 0; background: none; padding: 0 0 0 var(--space-1); font: inherit; color: var(--color-accent-text); }
  /* The hours' column, shared by the grid and the heads and strips above it. */
  .page { --hour-gutter: 52px; position: relative; flex: 1; min-height: 0; display: flex; flex-direction: column; }
  /* An event, in the grid and the strips (#1363): solid in its account's colour with white words;
     pale with coloured words once it is past, today. Each is one opaque colour (#1130). Selected,
     it has a ring inside its own edge, where no neighbour hides it. */
  .page :global(.event) { --event-bg: var(--color-accent-strong); --event-ink: var(--color-on-accent); background: var(--event-bg); color: var(--event-ink); }
  .page :global(.event.second) { --event-bg: var(--color-blue-strong); }
  .page :global(.event.past) { --event-bg: var(--color-accent-selected-solid); --event-ink: var(--color-accent-text); }
  .page :global(.event.second.past) { --event-bg: var(--color-blue-selected-solid); --event-ink: var(--color-blue-text); }
  .page :global(.event.on) { box-shadow: inset 0 0 0 1px var(--event-bg), inset 0 0 0 2.5px var(--event-ink); }
</style>
