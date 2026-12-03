<script lang="ts">
  // Home → Calendar (specs/232-calendar, slice A2): the Day view with its header, the states of
  // R-16 to R-21, the details popover and the keys of this slice. Week comes in slice A3 on the
  // same grid. Behind the 0.3 preview switch: listed only with it on (R-1, R-36).
  //
  // Opening reads only the cache and the task store (R-12). A day outside the cache is asked for
  // after it has been shown for 300 ms, so a held arrow fetches only the day it stops on (R-15);
  // an answer for a day no longer shown is dropped here and in Rust. The page keeps nothing in
  // web storage (spec 98, R-24) and its one timer ticks the now line once a minute, only while
  // the page is visible (R-5, R-22).
  import { onDestroy, onMount } from 'svelte';
  import { commands, on, type EventRow, type GridItem, type RangeView, type TaskAction } from '../lib/ipc';
  import { addDays, iso, keyOf, minuteNow } from './calendar';
  import CalendarDay from './CalendarDay.svelte';
  import EventDetails from './EventDetails.svelte';
  import { openSettings } from './settings.svelte';

  /** How long a day must stay on screen before its fetch starts (R-15). */
  const WAIT_MS = 300;

  let day = $state(iso(new Date()));
  let range = $state<RangeView | null>(null);
  let fetching = $state(false);
  let error = $state('');
  let selected = $state<string | null>(null);
  let details = $state<EventRow | null>(null);
  let nowMinute = $state(minuteNow());

  let wait: ReturnType<typeof setTimeout> | undefined;
  // The day whose fetch has answered: a cache-only read that started before it and answers
  // after it must not take its events away again.
  let fetchedFor: string | null = null;

  async function load(fetch = false) {
    const from = day;
    const to = addDays(day, 1);
    if (fetch) fetching = true;
    try {
      const answer = await commands.calendarRange(from, to, fetch);
      // An answer for a day no longer shown is dropped here, as in Rust (R-15).
      if (from !== day || answer.stale) return;
      if (answer.outside && !answer.fetched && fetchedFor === from) return;
      if (answer.outside && answer.fetched) fetchedFor = from;
      range = answer;
      error = '';
      nowMinute = minuteNow();
      // Not while a fetch for this day runs: that would make a second call to Google.
      if (answer.outside && !answer.fetched && !fetch && !fetching) {
        clearTimeout(wait);
        wait = setTimeout(() => {
          if (from === day) load(true);
        }, WAIT_MS);
      }
    } catch (e) {
      if (from === day) error = String(e);
    } finally {
      if (fetch && from === day) fetching = false;
    }
  }

  function go(to: string) {
    clearTimeout(wait);
    day = to;
    fetchedFor = null;
    selected = null;
    details = null;
    fetching = false;
    load();
  }

  async function refresh() {
    await commands.calendarRefresh().catch((e) => (error = String(e)));
    await load(range?.outside === true);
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
    await commands.calendarOpen(event.key, day, addDays(day, 1)).catch((e) => (error = String(e)));
  }

  function pick(item: GridItem) {
    selected = keyOf(item);
    if (item.event) details = item.event;
  }

  function open(item: GridItem) {
    selected = keyOf(item);
    if (item.event) openEvent(item.event);
  }

  // Events and task chips of the shown day, top to bottom, for ↑ and ↓.
  const items = $derived<GridItem[]>(
    range
      ? range.days.flatMap((d) => [
          ...d.all_day.map((e) => ({ event: e, task: null, start: 0, end: 0, column: 0, columns: 1, past: false })),
          ...d.timed,
        ])
      : [],
  );

  function typing(target: EventTarget | null): boolean {
    const el = target as HTMLElement | null;
    return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.metaKey && !e.altKey && !e.ctrlKey && e.key.toLowerCase() === 'r') {
      e.preventDefault();
      refresh();
      return;
    }
    if (e.metaKey || e.ctrlKey || e.altKey || typing(e.target)) return;
    const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (key === 'Escape' && details) {
      details = null;
    } else if (key === 'ArrowLeft' || key === 'j') {
      go(addDays(day, -1));
    } else if (key === 'ArrowRight' || key === 'k') {
      go(addDays(day, 1));
    } else if (key === 't') {
      go(iso(new Date()));
    } else if (key === 'd') {
      commands.calendarViewSet('day').catch(() => {});
    } else if ((key === 'ArrowDown' || key === 'ArrowUp') && items.length) {
      const at = items.findIndex((i) => keyOf(i) === selected);
      const next = key === 'ArrowDown' ? Math.min(items.length - 1, at + 1) : Math.max(0, at < 0 ? 0 : at - 1);
      const item = items[next];
      if (item) selected = keyOf(item);
    } else if (key === ' ' && selected) {
      const item = items.find((i) => keyOf(i) === selected);
      if (item?.event) details = item.event;
    } else if (key === 'Enter' && selected) {
      const item = items.find((i) => keyOf(i) === selected);
      if (item?.event) openEvent(item.event);
    } else {
      return;
    }
    e.preventDefault();
  }

  // The now line moves once a minute, only while the page is visible (R-5, R-22).
  let tick: ReturnType<typeof setInterval> | undefined;
  function startTick() {
    stopTick();
    nowMinute = minuteNow();
    tick = setInterval(() => (nowMinute = minuteNow()), 60_000);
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
    if (target === 'calendar') load();
  });
  onMount(() => {
    load();
    if (document.visibilityState === 'visible') startTick();
  });
  onDestroy(() => {
    clearTimeout(wait);
    stopTick();
    stop.then((off) => off());
    // The fetched day goes as soon as Calendar does (R-14, R-22).
    commands.calendarLeave().catch(() => {});
  });

  const shown = $derived(range?.days[0] ?? null);
  const loading = $derived(!!range && range.outside && !range.fetched);
  const status = $derived(loading ? 'Loading…' : (range?.freshness ?? ''));
</script>

<svelte:window {onkeydown} />
<svelte:document onvisibilitychange={onvisibility} />

<section id="calendar" aria-label="Calendar">
  <header>
    <div>
      <h1>Calendar</h1>
      <p class="lead"><span id="calendar-range">{range?.title ?? ''}</span>{#if status}<span class="status" id="calendar-status">{` · ${status}`}</span>{/if}</p>
    </div>
    <div class="nav">
      <button id="calendar-today" onclick={() => go(iso(new Date()))} title="Today (T)">Today</button>
      <button class="step" aria-label="Previous day" title="Previous day (←)" onclick={() => go(addDays(day, -1))}>‹</button>
      <button class="step" aria-label="Next day" title="Next day (→)" onclick={() => go(addDays(day, 1))}>›</button>
    </div>
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if range}
    {#if range.no_account}
      <p class="note" id="calendar-connect">Connect Google to see your calendar here <button class="link" onclick={() => openSettings('connectors')}>Open Connectors</button></p>
    {/if}
    {#each range.sign_in as label (label)}
      <p class="note warn" id="calendar-sign-in">
        Google asked you to sign in again ({label}){#if range.outside}: events not shown for this day{/if}
        <button class="link" onclick={() => openSettings(`connectors/google:${label}`)}>Sign in</button>
      </p>
    {/each}
    {#each range.failed as label (label)}
      <p class="note warn" id="calendar-failed">Could not reach Google Calendar ({label}) <button class="link" onclick={() => load(true)}>Try again</button></p>
    {/each}
    {#if range.offline}
      <p class="note" id="calendar-offline">Offline: events not shown</p>
    {/if}
  {/if}

  <div class="page">
    {#if shown}
      <CalendarDay
        day={shown}
        opening={range?.opening ?? 420}
        {nowMinute}
        {selected}
        loading={loading || fetching}
        {pick}
        {open}
        act={(id, action, value) => act(id, action, value ?? null)}
      />
    {/if}
    {#if details}
      <EventDetails event={details} open={() => details && openEvent(details)} close={() => (details = null)} />
    {/if}
  </div>
</section>

<style>
  #calendar { max-width: none; height: 100%; display: flex; flex-direction: column; }
  header { margin-bottom: var(--space-3); }
  .status { color: var(--color-label-secondary); }
  .nav { display: flex; gap: var(--space-1); }
  .nav button { font-size: var(--text-callout); height: var(--control-height); padding: 0 var(--space-3); border-radius: var(--radius-control); border: 1px solid var(--color-control-border); background: var(--color-control-bg); }
  .nav .step { padding: 0 var(--space-2); }
  .note { margin: 0 0 var(--space-2); font-size: var(--text-callout); color: var(--color-label-secondary); }
  .note.warn { color: var(--color-orange-text); }
  .link { border: 0; background: none; padding: 0 0 0 var(--space-1); font: inherit; color: var(--color-accent-text); }
  .page { position: relative; flex: 1; min-height: 0; display: flex; flex-direction: column; }
</style>
