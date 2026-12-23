<script lang="ts">
  // A list that keeps only the rows near the viewport in the page (AC-2), drawn as one card per
  // day. Day headings have a fixed height; every row shows its whole text, so each is measured
  // once drawn, and estimated from its length until then. Item data stays in memory (a few
  // hundred bytes each); only elements come and go.
  //
  // A scroll costs little (#1191): the viewport is read at most once a frame; the day cards are
  // laid out when the items change, not when a row is measured, and each day's label is formatted
  // once; the rows near the viewport are found by a binary search; a row above the viewport that
  // measures taller or shorter than its estimate moves the scroll by as much, so what is in view
  // stays put; rows are placed with a transform.
  import { tick, untrack } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import type { Item } from '../lib/ipc';
  import { dayLabel, startOfDay } from '../lib/format';
  import HistoryRow from './HistoryRow.svelte';

  const DAY_H = 40;
  /** A row's height before it is drawn: padding, the app line, and its text at about 80
   *  characters a line. */
  const estimate = (item: Item) => 62 + 19 * Math.max(0, Math.ceil((item.text || item.message || '').length / 80) - 1);
  const OVERSCAN = 600;

  let {
    items,
    words,
    selected,
    scroller,
    onselect,
    ondetails,
    onrun,
    onmenu,
    onfixtext,
    onsendfix,
  }: {
    items: Item[];
    words: string[];
    selected: number | null;
    /** The element that scrolls the list (Home's main). */
    scroller: HTMLElement;
    onselect: (id: number) => void;
    ondetails: (id: number) => void;
    onrun: (id: number, action: string) => void;
    onmenu: () => void;
    onfixtext: (id: number) => void;
    onsendfix: (id: number) => void;
  } = $props();

  type Entry = { key: string; day: string } | { key: string; item: Item; first: boolean; last: boolean };

  const tall = new SvelteMap<number, number>();
  const rows = new SvelteMap<number, HistoryRow>();
  let el = $state<HTMLDivElement>();
  // Where the viewport is, read at most once a frame on scroll and resize.
  let view = $state({ top: 0, height: 0, offset: 0 });

  // Each day's label, by the day's start, formatted once (Intl is the costly part); cleared when
  // the date changes, since Today and Yesterday move with it. `today` is state, so the cards are
  // rebuilt when `measure` sees the date change while History stays open.
  let today = $state(startOfDay(Date.now()));
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a cache, read inside `cards` only
  const labels = new Map<number, string>();
  let labelsOf = 0;
  function labelOf(ms: number, today: number): string {
    if (today !== labelsOf) {
      labels.clear();
      labelsOf = today;
    }
    const day = startOfDay(ms);
    let label = labels.get(day);
    if (label === undefined) {
      label = dayLabel(ms);
      labels.set(day, label);
    }
    return label;
  }

  const height = (e: Entry) => ('day' in e ? DAY_H : (tall.get(e.item.id) ?? estimate(e.item)));

  // The day cards: rebuilt when the items change, never when a row is measured.
  const cards = $derived.by(() => {
    const entries: Entry[] = [];
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- built here and only read after
    const index = new Map<number, number>();
    let label: string | null = null;
    const now = today;
    for (const item of items) {
      const day = labelOf(item.started_ms, now);
      const first = day !== label;
      if (first) {
        const prev = entries[entries.length - 1];
        if (prev && 'item' in prev) prev.last = true;
        entries.push({ key: 'day:' + day, day });
        label = day;
      }
      index.set(item.id, entries.length);
      entries.push({ key: 'row:' + item.id, item, first, last: false });
    }
    const end = entries[entries.length - 1];
    if (end && 'item' in end) end.last = true;
    return { entries, index };
  });

  // Where each entry starts, and the end of the last one (`tops[n]`): sums only.
  const tops = $derived.by(() => {
    const { entries } = cards;
    const tops = new Float64Array(entries.length + 1);
    entries.forEach((e, i) => (tops[i + 1] = tops[i]! + height(e)));
    return tops;
  });
  const total = $derived(tops[tops.length - 1]!);

  const visible = $derived.by(() => {
    const from = view.top - view.offset - OVERSCAN;
    const to = view.top - view.offset + view.height + OVERSCAN;
    const { entries } = cards;
    // The first entry that ends at or below `from`.
    let lo = 0;
    let hi = entries.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (tops[mid + 1]! >= from) hi = mid;
      else lo = mid + 1;
    }
    const shown: { entry: Entry; top: number }[] = [];
    for (let i = lo; i < entries.length && tops[i]! <= to; i++) shown.push({ entry: entries[i]!, top: tops[i]! });
    return shown;
  });

  /** Reads where the viewport is. */
  export function measure() {
    const day = startOfDay(Date.now());
    if (day !== today) today = day;
    const next = { top: scroller.scrollTop, height: scroller.clientHeight, offset: el?.offsetTop ?? 0 };
    if (next.top !== view.top || next.height !== view.height || next.offset !== view.offset) view = next;
  }

  let frame = 0;
  /** Measures in the next frame, once however many times it is asked. */
  function measureSoon() {
    if (!frame) frame = requestAnimationFrame(() => {
      frame = 0;
      measure();
    });
  }

  // The height rows above the viewport gained when measured, scrolled by once the list has its
  // new height.
  let anchor = 0;
  function measured(item: Item, h: number) {
    const was = tall.get(item.id) ?? estimate(item);
    if (!h || (h === was && tall.has(item.id))) return;
    const i = cards.index.get(item.id);
    if (h !== was && i !== undefined && tops[i]! < scroller.scrollTop - view.offset) {
      if (!anchor) tick().then(() => {
        scroller.scrollTop += anchor;
        anchor = 0;
      });
      anchor += h - was;
    }
    tall.set(item.id, h);
  }

  /** Scrolls so the row shows whole, and focuses it. */
  export function reveal(id: number) {
    const i = cards.index.get(id);
    const entry = i === undefined ? undefined : cards.entries[i];
    const top = (el?.offsetTop ?? 0) + (i === undefined ? 0 : tops[i]!);
    const h = tall.get(id) ?? (entry && 'item' in entry ? estimate(entry.item) : DAY_H);
    if (top < scroller.scrollTop) scroller.scrollTop = top - 8;
    else if (top + h > scroller.scrollTop + scroller.clientHeight) scroller.scrollTop = top + h - scroller.clientHeight + 8;
    measure();
  }

  export function row(id: number): HistoryRow | undefined {
    return rows.get(id);
  }

  $effect(() => {
    // Untracked: measure() reads the view it may write, and a dependency on it would run this
    // again (a second read in the frame, and the listeners added anew) each time the view moves.
    untrack(measure);
    scroller.addEventListener('scroll', measureSoon, { passive: true });
    window.addEventListener('resize', measureSoon);
    return () => {
      cancelAnimationFrame(frame);
      frame = 0;
      scroller.removeEventListener('scroll', measureSoon);
      window.removeEventListener('resize', measureSoon);
    };
  });
</script>

<div id="list" bind:this={el} style:height={items.length ? total + 'px' : ''}>
  {#each visible as { entry, top } (entry.key)}
    {#if 'day' in entry}
      <div class="day" style:transform="translateY({top}px)">{entry.day}</div>
    {:else}
      {@const id = entry.item.id}
      <HistoryRow
        bind:this={() => rows.get(id), (r) => (r ? rows.set(id, r) : rows.delete(id))}
        item={entry.item}
        {words}
        first={entry.first}
        last={entry.last}
        selected={id === selected}
        {top}
        measured={(h) => measured(entry.item, h)}
        onselect={() => onselect(id)}
        ondetails={() => ondetails(id)}
        onrun={(action) => onrun(id, action)}
        {onmenu}
        onfixtext={() => onfixtext(id)}
        onsendfix={() => onsendfix(id)}
      />
    {/if}
  {/each}
</div>

<style>
  #list { position: relative; }
  .day { position: absolute; top: 0; left: 0; right: 0; height: 40px; padding: var(--space-5) 0 0; box-sizing: border-box; font-size: var(--text-subheadline); font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--color-label-secondary); }
</style>
