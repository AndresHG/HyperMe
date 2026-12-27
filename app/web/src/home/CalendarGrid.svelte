<script lang="ts">
  // The hour grid (specs/232-calendar, design.md "Week view" and "Day view"): the hour window of
  // R-3a, `hours` whole hours from `start`, filling the grid's height; one column per day given.
  // Day view passes one day; Week passes seven. Events are blocks from start to end, cut at the
  // window's edges; tasks with a due time are chips at their time; overlapping items share the
  // column side by side; today's column has the red current-time line (R-5). Items wholly outside
  // the window are counted in the rows above and below the hours (R-3d).
  //
  // Nothing scrolls, and nothing here may become a layer of its own: WebKit kept the whole 24-hour
  // grid drawn while it scrolled, most of the page's memory (#478, D-10). A trackpad scroll still
  // moves the hours by the point while the gesture and its momentum last, and settles on a whole
  // hour when it ends (#1191): only the window's position moves, never a scroller. Week's day heads and
  // strip (`head`) sit above the hours. The day columns and edge notes are keyed by position, so
  // a step to the next range reuses them and redraws only what changed (#499).
  import type { Snippet } from 'svelte';
  import type { DayView, GridItem } from '../lib/ipc';
  import { hoursThatFit, keyOf, selOf, sideOf } from './calendar';

  let {
    days,
    start,
    hours = $bindable(10),
    nowMinute,
    selected,
    wide = false,
    loading = false,
    head,
    pick,
    open,
    done,
    shift,
    reveal,
  }: {
    days: DayView[];
    /** The window's first hour (R-3a, R-3c). */
    start: number;
    /** How many hours the window shows: the grid sets it from its height (R-3b). */
    hours?: number;
    /** The current time in minutes, ticked by the page once a minute while visible. */
    nowMinute: number;
    /** The selected item's day and key (`selOf`). */
    selected: string | null;
    /** Day view: room for the account word and Join on the block. */
    wide?: boolean;
    /** A fetch outside the cache runs: a faint "Loading…" over the columns, never "free" (R-16). */
    loading?: boolean;
    /** Rows above the hours (Week's heads and strip). */
    head?: Snippet;
    pick: (item: GridItem, day: string) => void;
    open: (item: GridItem, day: string) => void;
    done: (id: number) => void;
    /** Moves the window `n` hours later (earlier when negative) (R-3c). */
    shift: (n: number) => void;
    /** Moves the window so that `item` shows (R-3d). */
    reveal: (item: GridItem) => void;
  } = $props();

  let room = $state(0);
  $effect(() => {
    if (room > 0) hours = hoursThatFit(room);
  });

  const hour = $derived(room > 0 ? room / hours : 48);
  // Points a scroll under way has moved the window past `start`, under an hour either way; 0 at
  // rest (#1191). `top` is the window's first hour as drawn, a fraction during a gesture.
  let drag = $state(0);
  const top = $derived(start + drag / hour);
  const startMinute = $derived(top * 60);
  const endMinute = $derived((top + hours) * 60);
  // Text heights in the blocks: `--leading-callout` for a title's line, `--leading-caption` for the
  // time's, and the block's padding. A block under two of them is short: one line.
  const TITLE = 15;
  const META = 13;
  const PADDING = 8;
  const SHORT = PADDING + TITLE + META;
  /** A timed task's chip. */
  const CHIP = 24;
  /** Whether a block has room for its account on a line of its own, under the time. */
  const twoUnder = (height: number, account?: string | null): boolean => !!account && height >= SHORT + META;
  /** How many lines a title has in a block `height` points high, over its time and account (#1363). */
  function titleLines(height: number, account?: string | null): number {
    const under = twoUnder(height, account) ? 2 * META : META;
    return Math.max(1, Math.floor((height - PADDING - under) / TITLE));
  }
  /** How much of an item `height` points high shows from `at` down: it ends at the window's edge.
      Whole with the window at 24:00, where no scroll would show the rest. */
  const within = (at: number, height: number): number => (top + hours >= 24 ? height : Math.min(height, Math.max(hour * hours - at, 0)));
  const px = (minute: number) => ((minute - startMinute) * hour) / 60;
  const label = (h: number) => `${String(h).padStart(2, '0')}:00`;
  // The hour lines and labels between the window's edges; the edge rows draw its top and bottom.
  const inner = $derived(Array.from({ length: hours }, (_, i) => Math.floor(top) + i + 1).filter((h) => h > top && h < top + hours));

  const shownOf = (day: DayView) => day.timed.filter((item) => sideOf(item, top, hours) === 'in');
  const edges = $derived(
    days.map((day) => {
      const earlier = day.timed.filter((item) => sideOf(item, top, hours) === 'earlier');
      const later = day.timed.filter((item) => sideOf(item, top, hours) === 'later');
      // The nearest hidden item on each side: the last before the window, the first after it.
      return { day: day.day, earlier, later, before: earlier.at(-1), after: later[0] };
    }),
  );

  // A scroll of one hour's height moves the window an hour (R-3c). The window follows the scroll
  // by the point, its momentum too (WebKit sends it as more wheel events), and a pause of
  // SETTLE_MS ends the gesture: the window then glides to the nearer whole hour (#1191).
  const SETTLE_MS = 150;
  let settleTimer: ReturnType<typeof setTimeout> | undefined;
  let glide = 0;

  /** Moves the drawn window by `points`, shifting `start` each whole hour, kept inside the day. */
  function moveBy(points: number) {
    drag += points;
    while (drag >= hour && start + hours < 24) {
      drag -= hour;
      shift(1);
    }
    while (drag <= -hour && start > 0) {
      drag += hour;
      shift(-1);
    }
    // Never before 00:00 or past 24:00.
    drag = Math.min(Math.max(drag, start > 0 ? -hour : 0), start + hours < 24 ? hour : 0);
  }

  /** The `--easing` token's cubic Bézier as a function of time (0 to 1). */
  function easing(css: string): (t: number) => number {
    const [x1, y1, x2, y2] = (css.match(/-?[\d.]+/g) ?? ['0.2', '0', '0', '1']).map(Number) as [number, number, number, number];
    const at = (a: number, b: number, u: number) => 3 * a * u * (1 - u) ** 2 + 3 * b * u * u * (1 - u) + u ** 3;
    return (t) => {
      // The curve's parameter for time t, by bisection (x grows with u).
      let lo = 0;
      let hi = 1;
      for (let i = 0; i < 20; i++) {
        const mid = (lo + hi) / 2;
        if (at(x1, x2, mid) < t) lo = mid;
        else hi = mid;
      }
      return at(y1, y2, (lo + hi) / 2);
    };
  }

  function settle() {
    if (!drag) return;
    const target = Math.abs(drag) >= hour / 2 ? Math.sign(drag) * hour : 0;
    const from = drag;
    // The motion tokens: `--duration` is 0 under Reduce motion (tokens.css).
    const style = getComputedStyle(document.documentElement);
    const ms = parseFloat(style.getPropertyValue('--duration')) || 0;
    const ease = easing(style.getPropertyValue('--easing'));
    const began = performance.now();
    const step = (now: number) => {
      const t = ms > 0 ? Math.min((now - began) / ms, 1) : 1;
      drag = from + (target - from) * ease(t);
      if (t < 1) {
        glide = requestAnimationFrame(step);
        return;
      }
      glide = 0;
      drag = 0;
      if (target) shift(Math.sign(target));
    };
    glide = requestAnimationFrame(step);
  }

  function onwheel(e: WheelEvent) {
    // Pixels, lines (16 pt each) or pages (the grid's height).
    const delta = e.deltaMode === 2 ? e.deltaY * room : e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
    cancelAnimationFrame(glide);
    glide = 0;
    moveBy(delta);
    clearTimeout(settleTimer);
    settleTimer = setTimeout(settle, SETTLE_MS);
  }

  $effect(() => () => {
    clearTimeout(settleTimer);
    cancelAnimationFrame(glide);
  });
</script>

<div class="frame">
  {#if head}<div class="top">{@render head()}</div>{/if}
  <div class="edge earlier">
    <span class="gutter"><button class="shift" aria-label="Earlier hours" title="Earlier (⇧↑)" disabled={start <= 0} onclick={() => shift(-1)}>↑</button></span>
    <!-- Keyed by position: a step reuses these, so any local state in a child carries to the next range (#499). -->
    {#each edges as e, i (i)}
      <span class="note" data-day={e.day}>{#if e.before}{@const item = e.before}<button onclick={() => reveal(item)}>{e.earlier.length} earlier</button>{/if}</span>
    {/each}
  </div>
  <div class="grid" bind:clientHeight={room} {onwheel} data-start={start} data-hours={hours} role="presentation">
    <div class="body">
      <div class="hours" aria-hidden="true">
        {#each inner as h (h)}
          <span class="hour" style:top="{px(h * 60)}px">{label(h)}</span>
        {/each}
      </div>
      <div class="columns" class:wide>
        <!-- Keyed by position: a step reuses these, so any local state in a child carries to the next range (#499). -->
        {#each days as day, i (i)}
          <div class="column" data-day={day.day} role="list" aria-label="{day.weekday} {day.date}">
            {#each inner as h (h)}<i class="line" style:top="{px(h * 60)}px" aria-hidden="true"></i>{/each}
            {#if loading}<span class="loading">Loading…</span>{/if}
            {#each shownOf(day) as item (keyOf(item))}
              {@const key = keyOf(item)}
              {@const sel = selOf(day.day, item)}
              {@const left = `calc(${(item.column / item.columns) * 100}% + 1px)`}
              {@const width = `calc(${100 / item.columns}% - 3px)`}
              {#if item.event}
                {@const e = item.event}
                {@const [from, till] = e.time.split('–')}
                {@const at = px(Math.max(item.start, startMinute))}
                {@const height = within(at, Math.max(px(Math.min(item.end, endMinute)) - at, 18))}
                {@const lines = titleLines(height, e.account)}
                <!-- Reached from the keyboard with ↑ ↓, Space and ↵ (R-22a). -->
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
                <div
                  class="block event"
                  class:second={e.colour === 1}
                  class:past={item.past}
                  class:on={selected === sel}
                  class:short={height < SHORT}
                  class:shared={item.columns > 1}
                  class:bare={height < TITLE}
                  role="listitem"
                  data-key={key}
                  data-sel={sel}
                  title="{e.title} · {e.time}{e.account ? ` · ${e.account}` : ''}"
                  aria-label="{e.title}, {e.time}{e.account ? `, ${e.account}` : ''}"
                  style:top="{at}px"
                  style:height="{height}px"
                  style:left
                  style:width
                  onclick={() => pick(item, day.day)}
                  ondblclick={() => open(item, day.day)}
                >
                  <span class="text">
                    <span class="title" class:one={lines === 1} style:--lines={lines}>{e.title}</span>
                    {#if height < SHORT}
                      <!-- One line: the start time, then the account, each only where it fits whole. -->
                      <span class="meta time">{from}</span>
                      {#if e.account}<span class="meta account">{` · ${e.account}`}</span>{/if}
                    {:else}
                      <!-- The start, the end and the account: again, each only where it fits whole. -->
                      <span class="meta line-of"><span class="time">{from}</span>{#if till}<span class="end">–{till}</span>{/if}{#if e.account && !twoUnder(height, e.account)}<span class="account">{` · ${e.account}`}</span>{/if}</span>
                      {#if twoUnder(height, e.account)}<span class="meta account own">{e.account}</span>{/if}
                    {/if}
                  </span>
                  {#if wide && e.join}
                    <button class="join" onclick={(ev) => { ev.stopPropagation(); open(item, day.day); }}>Join</button>
                  {/if}
                </div>
              {:else if item.task}
                {@const t = item.task}
                {@const at = px(Math.max(item.start, startMinute))}
                {@const height = within(at, CHIP)}
                <!-- Reached from the keyboard with ↑ ↓, Space and ↵ (R-22a). -->
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
                <div
                  class="chip"
                  class:on={selected === sel}
                  class:bare={height < TITLE + 2}
                  role="listitem"
                  data-key={key}
                  data-sel={sel}
                  title={t.title}
                  aria-label="Task: {t.title}"
                  style:top="{at}px"
                  style:height="{height}px"
                  style:left
                  style:width
                  onclick={() => pick(item, day.day)}
                >
                  <button class="check" aria-label="Done: {t.title}" onclick={(ev) => { ev.stopPropagation(); done(t.id); }}></button>
                  <span class="title">{t.title}</span>
                </div>
              {/if}
            {/each}
            {#if day.today && nowMinute >= startMinute && nowMinute < endMinute}
              <div class="now" style:top="{px(nowMinute)}px" aria-label="Now"><i></i></div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  </div>
  <div class="edge later">
    <span class="gutter"><button class="shift" aria-label="Later hours" title="Later (⇧↓)" disabled={start + hours >= 24} onclick={() => shift(1)}>↓</button></span>
    <!-- Keyed by position: a step reuses these, so any local state in a child carries to the next range (#499). -->
    {#each edges as e, i (i)}
      <span class="note" data-day={e.day}>{#if e.after}{@const item = e.after}<button onclick={() => reveal(item)}>{e.later.length} later</button>{/if}</span>
    {/each}
  </div>
</div>

<style>
  .frame { flex: 1; min-height: 0; display: flex; flex-direction: column; border-top: 1px solid var(--color-separator); }
  .grid { flex: 1; min-height: 0; overflow: clip; }
  .top { flex: none; background: var(--color-content-bg); }
  .body { position: relative; height: 100%; display: grid; grid-template-columns: var(--hour-gutter) 1fr; }
  .edge { flex: none; display: grid; grid-auto-columns: minmax(0, 1fr); grid-auto-flow: column; grid-template-columns: var(--hour-gutter); align-items: center; height: 20px; }
  .edge.earlier { border-bottom: 1px solid var(--color-separator); }
  .edge.later { border-top: 1px solid var(--color-separator); }
  .edge .gutter { display: flex; justify-content: flex-end; padding-right: var(--space-2); }
  .shift { height: 20px; min-width: 24px; padding: 0 var(--space-1); border: 0; border-radius: var(--radius-small); background: none; font-size: var(--text-caption); color: var(--color-label-secondary); }
  .shift:hover:not(:disabled) { background: var(--color-fill); color: var(--color-label); }
  .shift:disabled { color: var(--color-label-tertiary); }
  .note { min-width: 0; padding-left: var(--space-2); border-left: 1px solid var(--color-separator); }
  .note button { border: 0; background: none; padding: 0; font-size: var(--text-caption); color: var(--color-label-secondary); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .note button:hover { color: var(--color-accent-text); }
  .hours { position: relative; }
  .hour { position: absolute; right: var(--space-2); transform: translateY(-50%); font-size: var(--text-caption); color: var(--color-label-secondary); }
  .columns { position: relative; display: grid; grid-auto-columns: 1fr; grid-auto-flow: column; }
  .column { position: relative; overflow: clip; border-left: 1px solid var(--color-separator); }
  .line { position: absolute; left: 0; right: 0; height: 0; border-top: 1px solid var(--color-separator); }
  .loading { position: absolute; top: var(--space-3); left: var(--space-3); font-size: var(--text-callout); color: var(--color-label-tertiary); }
  .block { position: absolute; display: flex; align-items: flex-start; gap: var(--space-2); box-sizing: border-box; padding: var(--space-1); border-radius: var(--radius-small); overflow: hidden; cursor: default; }
  /* Beside another in the narrowest days: room for a letter and the whole "…". */
  @media (max-width: 899px) {
    .block.shared { padding-right: 0; }
  }
  .wide .block { padding-left: var(--space-2); padding-right: var(--space-2); }
  .block .text { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .title { font-size: var(--text-callout); line-height: var(--leading-callout); font-weight: var(--weight-semibold); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { font-size: var(--text-caption); line-height: var(--leading-caption); }
  /* What does not fit whole wraps out of sight; the empty first item, a
     line high, lets even the start time. */
  .line-of { display: flex; flex: none; flex-flow: row wrap; height: var(--leading-caption); overflow: hidden; }
  .line-of::before { content: ''; width: 0; height: var(--leading-caption); }
  .line-of > span { flex: none; white-space: pre; }
  .own { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* Under a line of it shows at the window's edge: its colour alone, no words cut through. */
  .bare > * { visibility: hidden; }
  /* One line is cut at the letter (above); more wrap at the words. */
  .block:not(.short) .title:not(.one) { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: var(--lines); line-clamp: var(--lines); white-space: normal; overflow-wrap: break-word; }
  /* A short block's one line: what does not fit whole beside the title wraps out of sight. */
  .block.short { padding-top: 0; padding-bottom: 0; align-items: center; }
  .block.short .text { flex-flow: row wrap; align-items: center; column-gap: var(--space-1); height: var(--leading-callout); overflow: hidden; }
  .block.short .title { max-width: 100%; }
  .block.short .meta { flex: none; line-height: var(--leading-callout); white-space: pre; }
  /* " · " brings its own spaces. */
  .block.short .account { margin-left: calc(-1 * var(--space-1)); }
  /* Join is the block in reverse, so it shows on either account's colour. */
  .join { flex: none; font-size: var(--text-callout); padding: 0 var(--space-2); height: var(--control-height-small); border-radius: var(--radius-control); border: 0; background: var(--event-ink); color: var(--event-bg); }
  .join:hover { box-shadow: 0 0 0 1px var(--event-ink); }
  .join:focus-visible { outline-color: var(--event-ink); }
  .chip { position: absolute; box-sizing: border-box; display: flex; align-items: center; gap: var(--space-1); padding: 0 var(--space-1); border: 1px solid var(--color-separator); border-radius: var(--radius-small); background: var(--color-content-bg); overflow: hidden; }
  .chip.on { border-color: var(--color-accent); }
  .chip .title { font-weight: var(--weight-regular); }
  .check { width: 14px; height: 14px; flex: none; padding: 0; border-radius: var(--radius-capsule); border: 1.5px solid var(--color-label-secondary); background: transparent; }
  .check:hover { border-color: var(--color-accent); background: var(--color-accent-selected); }
  .now { position: absolute; left: 0; right: 0; height: 0; border-top: 2px solid var(--color-red); z-index: 2; pointer-events: none; }
  .now i { position: absolute; left: 0; top: -5px; width: 8px; height: 8px; border-radius: var(--radius-capsule); background: var(--color-red); }
</style>
