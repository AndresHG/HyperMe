<script lang="ts">
  // Week view (specs/232-calendar, R-3, design.md "Week view"): Google Calendar's week. A row of
  // day heads, Monday first, today's date in the accent circle; a strip with the all-day events, one
  // bar each over its days (#1378), and each day's tasks without a due time, up to four rows; and
  // seven columns of the hour grid Day view uses (CalendarGrid). A task in the strip is compact, its circle and title (it is
  // marked done there); renaming, another day and drop are in Day view. Clicking a day head, or "+N more", opens that day in Day
  // view (R-11). Tasks show by their day only, never inside an event (R-7). Heads and strip cells
  // are keyed by position, as the grid's columns are, so a step reuses them (#499); the strip's
  // items are keyed by day and key, so none takes another's state.
  import type { DayView, GridItem, TaskAction } from '../lib/ipc';
  import TaskRow from '../lib/pieces/TaskRow.svelte';
  import { STRIP_ROWS, type StripItem } from './calendar';
  import CalendarGrid from './CalendarGrid.svelte';

  let {
    days,
    strip,
    start,
    hours = $bindable(10),
    nowMinute,
    selected,
    loading,
    pick,
    open,
    act,
    shift,
    reveal,
    openDay,
  }: {
    days: DayView[];
    /** The all-day events and tasks above the hours, in the order ↑ and ↓ take them. */
    strip: StripItem[];
    start: number;
    hours?: number;
    nowMinute: number;
    selected: string | null;
    loading: boolean;
    pick: (item: GridItem, day: string) => void;
    open: (item: GridItem, day: string) => void;
    act: (id: number, action: TaskAction, value?: string) => Promise<string>;
    shift: (n: number) => void;
    reveal: (item: GridItem) => void;
    /** Shows `day` in Day view. */
    openDay: (day: string) => void;
  } = $props();

  // A hidden item reached with ↓ shows on a row of its own under the four, over all its days.
  const shown = $derived(strip.flatMap((s) => (s.row !== null || s.sel === selected ? [{ ...s, row: s.row ?? STRIP_ROWS }] : [])));
  const rows = $derived(Math.max(...shown.map((s) => s.row + 1), strip.some((s) => s.row === null) ? STRIP_ROWS : 0));
  // What each day does not show, for its "+N more".
  const more = $derived(days.map((_, i) => strip.filter((s) => s.row === null && s.sel !== selected && s.first <= i && i < s.first + s.days).length));
  const short = (weekday: string) => weekday.slice(0, 3);
</script>

<div class="week">
  <CalendarGrid {days} {start} bind:hours {nowMinute} {selected} {loading} {pick} {open} {shift} {reveal} done={(id) => act(id, 'done')}>
    {#snippet head()}
      <div class="row heads">
        <span class="gutter"></span>
        <!-- Keyed by position: a step reuses these, so any local state in a child carries to the next range (#499). -->
        {#each days as day, i (i)}
          <button class="head" data-day={day.day} title="Open {day.weekday} in Day view" onclick={() => openDay(day.day)}>
            <span class="weekday">{short(day.weekday)}</span>
            <span class="date" class:today={day.today}>{day.date}</span>
          </button>
        {/each}
      </div>
      {#if strip.length}
        <div class="row cells" style:grid-template-rows="repeat({rows}, minmax(20px, auto))">
          <!-- Keyed by position: a step reuses these, so any local state in a child carries to the next range (#499). -->
          {#each days as day, i (i)}
            <div class="cell" data-day={day.day} style:grid-column={i + 2}></div>
          {/each}
          {#each shown as s (s.sel)}
            {@const { event, task } = s.item}
            {#if event}
              <button
                data-key={event.key}
                data-sel={s.sel}
                class="allday event"
                class:second={event.colour === 1}
                class:on={selected === s.sel}
                class:before={s.before}
                class:after={s.after}
                style:grid-column="{s.first + 2} / span {s.days}"
                style:grid-row={s.row + 1}
                title="{event.title} · {event.when}{event.account ? ` · ${event.account}` : ''}"
                onclick={() => pick(s.item, days[s.first]?.day ?? '')}
              >
                <span class="title">{event.title}</span>{#if event.account}<span class="account">{event.account}</span>{/if}
              </button>
            {:else if task}
              <!-- Compact: the circle and the title; the day's other task actions are in Day view. -->
              <div class="todo" data-key="task/{task.id}" data-sel={s.sel} title={task.title} style:grid-column={s.first + 2} style:grid-row={s.row + 1}>
                <TaskRow line={task} actions={['done']} selected={selected === s.sel} act={(action, value) => act(task.id, action, value)} />
              </div>
            {/if}
          {/each}
          {#each days as day, i (i)}
            {#if more[i]}<button class="more" data-day={day.day} style:grid-column={i + 2} style:grid-row={STRIP_ROWS} onclick={() => openDay(day.day)}>+{more[i]} more</button>{/if}
          {/each}
        </div>
      {/if}
    {/snippet}
  </CalendarGrid>
</div>

<style>
  .week { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .row { display: grid; grid-template-columns: var(--hour-gutter) repeat(7, minmax(0, 1fr)); }
  .head { display: flex; flex-direction: column; align-items: center; gap: 0; padding: var(--space-1) 0; border: 0; border-left: 1px solid transparent; border-radius: 0; background: none; }
  .head:hover .date:not(.today) { background: var(--color-fill); }
  .weekday { font-size: var(--text-subheadline); color: var(--color-label-secondary); text-transform: uppercase; letter-spacing: .06em; }
  .date { font: var(--weight-regular) var(--text-title1)/var(--leading-title1) var(--font-system); min-width: 36px; height: 36px; display: inline-flex; align-items: center; justify-content: center; border-radius: var(--radius-capsule); }
  .date.today { background: var(--color-accent-strong); color: var(--color-on-accent); }
  /* The days behind, then the items over them, placed by day and row in the page's order. */
  .cells { row-gap: var(--space-1); padding-bottom: var(--space-2); }
  .cell { grid-row: 1 / -1; min-width: 0; margin-bottom: calc(-1 * var(--space-2)); border-left: 1px solid var(--color-separator); }
  /* One line: the account shows only where it fits whole beside the title. */
  .allday { display: flex; flex-flow: row wrap; align-content: flex-start; column-gap: var(--space-1); min-width: 0; height: 20px; line-height: 20px; overflow: hidden; text-align: left; padding: 0 var(--space-1); border: 0; border-radius: var(--radius-small); }
  .cells :is(.allday, .todo, .more) { margin: 0 var(--space-1); }
  /* Cut at the week's edge: straight, and against it. */
  .cells .before { margin-left: 0; border-start-start-radius: 0; border-end-start-radius: 0; }
  .cells .after { margin-right: 0; border-start-end-radius: 0; border-end-end-radius: 0; }
  .todo { min-width: 0; }
  .allday .title { flex: 1 0 auto; max-width: 100%; font-size: var(--text-caption); font-weight: var(--weight-semibold); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .allday .account { flex: none; font-size: var(--text-caption); }
  /* Outlined, as a timed task's chip in the grid (#1363). */
  .todo :global(.task) { box-sizing: border-box; min-width: 0; min-height: 20px; padding: 0 var(--space-1); font-size: var(--text-callout); border: 1px solid var(--color-separator); border-radius: var(--radius-small); }
  /* In the narrowest days: room for a letter and the whole "…". */
  @media (max-width: 899px) {
    .todo :global(.task) { padding-right: 0; }
  }
  .todo :global(.task.sel) { border-color: var(--color-accent); }
  /* The row's gap and its text's height live on its line and text (#1029); keep the week's 4 and
     its 20-point rows. */
  .todo :global(.task .line) { gap: var(--space-1); }
  .todo :global(.task .text) { height: auto; }
  /* A cell may be narrower than the few letters a row keeps elsewhere: cut, never into the next day. */
  .todo :global(.task :is(.text, .title)) { min-width: 0; }
  .todo :global(.task .check) { width: 14px; height: 14px; }
  .more { justify-self: start; align-self: start; border: 0; background: none; padding: 0 var(--space-1); color: var(--color-accent-text); font-size: var(--text-caption); white-space: nowrap; }
</style>
