<script lang="ts">
  // Week view (specs/232-calendar, R-3, design.md "Week view"): Google Calendar's week. A row of
  // day heads, Monday first, today's date in the accent circle; a strip per day with its all-day
  // events and then its tasks without a due time, up to four rows; and seven columns of the hour
  // grid Day view uses (CalendarGrid). A task in the strip is compact, its circle and title (it is
  // marked done there); renaming, another day and drop are in Day view. Clicking a day head, or "+N more", opens that day in Day
  // view (R-11). Tasks show by their day only, never inside an event (R-7). Heads and strip cells
  // are keyed by position, as the grid's columns are, so a step reuses them (#499).
  import type { DayView, GridItem, TaskAction } from '../lib/ipc';
  import TaskRow from '../lib/pieces/TaskRow.svelte';
  import CalendarGrid from './CalendarGrid.svelte';

  let {
    days,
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
    start: number;
    hours?: number;
    nowMinute: number;
    selected: string | null;
    loading: boolean;
    pick: (item: GridItem, day: string) => void;
    open: (item: GridItem, day: string) => void;
    act: (id: number, action: TaskAction, value?: string) => void;
    shift: (n: number) => void;
    reveal: (item: GridItem) => void;
    /** Shows `day` in Day view. */
    openDay: (day: string) => void;
  } = $props();

  // Up to four rows a day, the last one "+N more" when the day has more (design.md).
  const ROWS = 4;
  const strip = $derived(
    days.map((day) => {
      const rows = day.all_day.length + day.tasks.length;
      const room = rows > ROWS ? ROWS - 1 : ROWS;
      const events = day.all_day.slice(0, room);
      const tasks = day.tasks.slice(0, room - events.length);
      // A task reached with ↓ shows even when it is past the four rows.
      const reached = day.tasks.find((t) => `${day.day}/task/${t.id}` === selected && !tasks.includes(t));
      if (reached) tasks.push(reached);
      return { day, events, tasks, more: rows - events.length - tasks.length };
    }),
  );
  const anyStrip = $derived(strip.some((s) => s.events.length || s.tasks.length));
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
      {#if anyStrip}
        <div class="row cells">
          <span class="gutter"></span>
          <!-- Keyed by position: a step reuses these, so any local state in a child carries to the next range (#499). -->
          {#each strip as s, i (i)}
            <div class="cell" data-day={s.day.day}>
              {#each s.events as e (e.key)}
                <button
                  data-key={e.key}
                  data-sel="{s.day.day}/{e.key}"
                  class="allday event"
                  class:second={e.colour === 1}
                  class:on={selected === `${s.day.day}/${e.key}`}
                  title="{e.title} · {e.time}{e.account ? ` · ${e.account}` : ''}"
                  onclick={() => pick({ event: e, task: null, start: 0, end: 0, column: 0, columns: 1, past: false }, s.day.day)}
                >
                  <span class="title">{e.title}</span>{#if e.account}<span class="account">{e.account}</span>{/if}
                </button>
              {/each}
              {#each s.tasks as t (t.id)}
                <!-- Compact: the circle and the title; the day's other task actions are in Day view. -->
                <div data-key="task/{t.id}" data-sel="{s.day.day}/task/{t.id}">
                  <TaskRow line={t} actions={['done']} selected={selected === `${s.day.day}/task/${t.id}`} act={(action, value) => act(t.id, action, value)} />
                </div>
              {/each}
              {#if s.more}<button class="more" onclick={() => openDay(s.day.day)}>+{s.more} more</button>{/if}
            </div>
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
  .cell { min-width: 0; display: flex; flex-direction: column; gap: var(--space-1); padding: 0 var(--space-1) var(--space-2); border-left: 1px solid var(--color-separator); }
  /* One line: the account shows only where it fits whole beside the title. */
  .allday { display: flex; flex-flow: row wrap; align-content: flex-start; column-gap: var(--space-1); min-width: 0; height: 20px; line-height: 20px; overflow: hidden; text-align: left; padding: 0 var(--space-1); border: 0; border-radius: var(--radius-small); }
  .allday .title { flex: 1 0 auto; max-width: 100%; font-size: var(--text-caption); font-weight: var(--weight-semibold); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .allday .account { flex: none; font-size: var(--text-caption); }
  /* Outlined, as a timed task's chip in the grid (#1363). */
  .cell :global(.task) { box-sizing: border-box; min-width: 0; min-height: 20px; padding: 0 var(--space-1); font-size: var(--text-callout); border: 1px solid var(--color-separator); border-radius: var(--radius-small); }
  .cell :global(.task.sel) { border-color: var(--color-accent); }
  /* The row's gap and its text's height live on its line and text (#1029); keep the week's 4 and
     its 20-point rows. */
  .cell :global(.task .line) { gap: var(--space-1); }
  .cell :global(.task .text) { height: auto; }
  /* A cell may be narrower than the few letters a row keeps elsewhere: cut, never into the next day. */
  .cell :global(.task :is(.text, .title)) { min-width: 0; }
  .cell :global(.task .check) { width: 14px; height: 14px; }
  .more { align-self: flex-start; border: 0; background: none; padding: 0 var(--space-2); color: var(--color-accent-text); font-size: var(--text-caption); }
</style>
