<script lang="ts">
  // The hour grid (specs/232-calendar, design.md "Week view" and "Day view"): a 48 pt row per
  // hour from 00:00 to 24:00, one column per day given. Day view passes one day; Week (slice
  // A3) passes seven. Events are blocks from start to end, tasks with a due time are chips at
  // their time, overlapping items share the column side by side, and today's column has the red
  // current-time line (R-5). Only this grid scrolls; the page never does (DESIGN.md). Week puts
  // its day heads and strip in `head`, which stays at the top as the hours scroll. The head sits
  // above the scroller, not sticky inside it, and the scroller draws no border: each of those made
  // WebKit draw another layer over the grid (#478). Its right edge leaves room for a scrollbar
  // that takes space, so its columns still line up with the grid's.
  import type { Snippet } from 'svelte';
  import type { DayView, GridItem } from '../lib/ipc';
  import { keyOf, selOf } from './calendar';

  let {
    days,
    opening,
    nowMinute,
    selected,
    wide = false,
    scroller = $bindable(),
    loading = false,
    head,
    pick,
    open,
    done,
  }: {
    days: DayView[];
    /** The minute the grid shows at its top when it opens (R-3). */
    opening: number;
    /** The current time in minutes, ticked by the page once a minute while visible. */
    nowMinute: number;
    /** The selected item's day and key (`selOf`). */
    selected: string | null;
    /** Day view: room for the account word and Join on the block. */
    wide?: boolean;
    scroller?: HTMLElement;
    /** A fetch outside the cache runs: a faint "Loading…" over the columns, never "free" (R-16). */
    loading?: boolean;
    /** Rows above the hours that stay in view while they scroll (Week's heads and strip). */
    head?: Snippet;
    pick: (item: GridItem, day: string) => void;
    open: (item: GridItem, day: string) => void;
    done: (id: number) => void;
  } = $props();

  // A scrollbar that takes room (System Settings → Always show scroll bars); 0 with overlay ones.
  // Measured from the hours inside the scroller, whose width changes when a scrollbar comes or
  // goes, so the head follows a change of that setting while the page is open.
  let outer = $state(0);
  let inner = $state(0);
  const gutter = $derived(Math.max(0, outer - inner));

  const HOUR = 48;
  const hours = Array.from({ length: 24 }, (_, h) => h);
  const px = (minute: number) => (minute * HOUR) / 60;
  const label = (h: number) => `${String(h).padStart(2, '0')}:00`;

  // Opens at 07:00 or the first item of the range (R-3), once per range shown.
  $effect(() => {
    if (scroller) scroller.scrollTop = Math.max(0, px(opening) - HOUR / 2);
  });
</script>

<div class="frame">
  {#if head}<div class="top" style:padding-right="{gutter}px">{@render head()}</div>{/if}
  <div class="grid" bind:this={scroller} bind:offsetWidth={outer} role="presentation">
    <div class="body" bind:offsetWidth={inner} style:height="{HOUR * 24}px">
      <div class="hours" aria-hidden="true">
        {#each hours as h (h)}
          {#if h > 0}<span class="hour" style:top="{h * HOUR}px">{label(h)}</span>{/if}
        {/each}
      </div>
      <div class="columns" class:wide>
        {#each days as day (day.day)}
          <div class="column" data-day={day.day} role="list" aria-label="{day.weekday} {day.date}">
            {#each hours as h (h)}<i class="line" style:top="{h * HOUR}px" aria-hidden="true"></i>{/each}
            {#if loading}<span class="loading">Loading…</span>{/if}
            {#each day.timed as item (keyOf(item))}
              {@const key = keyOf(item)}
              {@const sel = selOf(day.day, item)}
              {@const left = `calc(${(item.column / item.columns) * 100}% + 1px)`}
              {@const width = `calc(${100 / item.columns}% - 3px)`}
              {#if item.event}
                {@const e = item.event}
                {@const height = Math.max(px(item.end - item.start), 18)}
                <!-- Reached from the keyboard with ↑ ↓, Space and ↵ (R-22a). -->
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
                <div
                  class="block"
                  class:past={item.past}
                  class:on={selected === sel}
                  class:short={height < 36}
                  role="listitem"
                  data-key={key}
                  data-sel={sel}
                  aria-label="{e.title}, {e.time}{e.account ? `, ${e.account}` : ''}"
                  style:top="{px(item.start)}px"
                  style:height="{height}px"
                  style:left
                  style:width
                  onclick={() => pick(item, day.day)}
                  ondblclick={() => open(item, day.day)}
                >
                  <span class="text">
                    <span class="title">{e.title}</span>
                    <span class="meta">{e.time}{#if e.account}<span class="account"> · {e.account}</span>{/if}</span>
                  </span>
                  {#if wide && e.join}
                    <button class="join" onclick={(ev) => { ev.stopPropagation(); open(item, day.day); }}>Join</button>
                  {/if}
                </div>
              {:else if item.task}
                {@const t = item.task}
                <!-- Reached from the keyboard with ↑ ↓, Space and ↵ (R-22a). -->
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
                <div
                  class="chip"
                  class:on={selected === sel}
                  role="listitem"
                  data-key={key}
                  data-sel={sel}
                  aria-label="Task: {t.title}"
                  style:top="{px(item.start)}px"
                  style:left
                  style:width
                  onclick={() => pick(item, day.day)}
                >
                  <button class="check" aria-label="Done: {t.title}" onclick={(ev) => { ev.stopPropagation(); done(t.id); }}></button>
                  <span class="title">{t.title}</span>
                </div>
              {/if}
            {/each}
            {#if day.today}
              <div class="now" style:top="{px(nowMinute)}px" aria-label="Now"><i></i></div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>

<style>
  .frame { flex: 1; min-height: 0; display: flex; flex-direction: column; border-top: 1px solid var(--color-separator); }
  .grid { flex: 1; min-height: 0; overflow-y: auto; }
  .top { flex: none; background: var(--color-content-bg); border-bottom: 1px solid var(--color-separator); }
  .body { position: relative; display: grid; grid-template-columns: var(--hour-gutter) 1fr; }
  .hours { position: relative; }
  .hour { position: absolute; right: var(--space-2); transform: translateY(-50%); font-size: var(--text-caption); color: var(--color-label-secondary); }
  .columns { position: relative; display: grid; grid-auto-columns: 1fr; grid-auto-flow: column; }
  .column { position: relative; border-left: 1px solid var(--color-separator); }
  .line { position: absolute; left: 0; right: 0; height: 0; border-top: 1px solid var(--color-separator); }
  .loading { position: absolute; top: var(--space-3); left: var(--space-3); font-size: var(--text-callout); color: var(--color-label-tertiary); }
  .block { position: absolute; display: flex; align-items: flex-start; gap: var(--space-2); box-sizing: border-box; padding: var(--space-1) var(--space-2); border-radius: var(--radius-small); background-color: var(--color-content-bg); background-image: linear-gradient(var(--color-accent-soft), var(--color-accent-soft)); border-left: 3px solid var(--color-accent); overflow: hidden; cursor: default; }
  .block.on { background-image: linear-gradient(var(--color-accent-selected), var(--color-accent-selected)); box-shadow: 0 0 0 1px var(--color-accent); }
  .block.past { color: var(--color-label-tertiary); }
  .block .text { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .block.short .text { flex-direction: row; gap: var(--space-1); }
  .title { font-size: var(--text-callout); font-weight: var(--weight-semibold); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { font-size: var(--text-caption); color: var(--color-label-secondary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .block.past .meta { color: var(--color-label-tertiary); }
  .join { flex: none; font-size: var(--text-callout); padding: 0 var(--space-2); height: var(--control-height-small); border-radius: var(--radius-control); border: 0; background: var(--color-accent); color: var(--color-on-accent); }
  .join:hover { background: var(--color-accent-strong); }
  .chip { position: absolute; height: 24px; box-sizing: border-box; display: flex; align-items: center; gap: var(--space-2); padding: 0 var(--space-2); border: 1px solid var(--color-separator); border-radius: var(--radius-small); background: var(--color-content-bg); overflow: hidden; }
  .chip.on { border-color: var(--color-accent); }
  .chip .title { font-weight: var(--weight-regular); }
  .check { width: 14px; height: 14px; flex: none; padding: 0; border-radius: var(--radius-capsule); border: 1.5px solid var(--color-label-secondary); background: transparent; }
  .check:hover { border-color: var(--color-accent); background: var(--color-accent-selected); }
  .now { position: absolute; left: 0; right: 0; height: 0; border-top: 2px solid var(--color-red); z-index: 2; pointer-events: none; }
  .now i { position: absolute; left: -5px; top: -5px; width: 8px; height: 8px; border-radius: var(--radius-capsule); background: var(--color-red); }
</style>
