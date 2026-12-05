<script lang="ts">
  // Day view (specs/232-calendar, R-4, D-6): Google Calendar's day view. A head with the weekday
  // and date, a strip with the day's all-day events and its tasks without a due time, and one
  // wide column of the hour grid. Tasks show by their day only, never inside an event (R-7).
  import type { DayView, GridItem, TaskAction } from '../lib/ipc';
  import CalendarGrid from './CalendarGrid.svelte';
  import TaskRow from '../lib/pieces/TaskRow.svelte';

  let {
    day,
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
  }: {
    day: DayView;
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
  } = $props();

  // Up to six rows, then "+N more" opens the strip in place (design.md, "Day view"). Day view
  // stays mounted through a step (#499), so the open strip belongs to the day it was opened on.
  const ROWS = 6;
  let openedFor = $state<string | null>(null);
  const expanded = $derived(openedFor === day.day);
  const rows = $derived(day.all_day.length + day.tasks.length);
  const shownEvents = $derived(expanded ? day.all_day : day.all_day.slice(0, ROWS));
  const firstTasks = $derived(expanded ? day.tasks : day.tasks.slice(0, Math.max(0, ROWS - shownEvents.length)));
  // A task reached with ↓ shows even when it is past the six rows.
  const shownTasks = $derived.by(() => {
    const reached = day.tasks.find((t) => `${day.day}/task/${t.id}` === selected && !firstTasks.includes(t));
    return reached ? [...firstTasks, reached] : firstTasks;
  });
  const hidden = $derived(rows - shownEvents.length - shownTasks.length);
</script>

<div class="day">
  <div class="head">
    <span class="weekday">{day.weekday}</span>
    <span class="date" class:today={day.today}>{day.date}</span>
  </div>
  {#if rows}
    <div class="strip" class:open={expanded}>
      {#each shownEvents as e (e.key)}
        <button data-key={e.key} data-sel="{day.day}/{e.key}" class="allday" class:on={selected === `${day.day}/${e.key}`} onclick={() => pick({ event: e, task: null, start: 0, end: 0, column: 0, columns: 1, past: false }, day.day)}>
          <span class="title">{e.title}</span>{#if e.account}<span class="account">{e.account}</span>{/if}
        </button>
      {/each}
      {#each shownTasks as t (t.id)}
        <div data-key="task/{t.id}" data-sel="{day.day}/task/{t.id}">
          <TaskRow line={t} selected={selected === `${day.day}/task/${t.id}`} act={(action, value) => act(t.id, action, value)} />
        </div>
      {/each}
      {#if hidden}<button class="more" onclick={() => (openedFor = day.day)}>+{hidden} more</button>{/if}
    </div>
  {/if}
  <CalendarGrid days={[day]} {start} bind:hours {nowMinute} {selected} {loading} wide {pick} {open} {shift} {reveal} done={(id) => act(id, 'done')} />
</div>

<style>
  .day { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .head { display: flex; align-items: center; gap: var(--space-2); padding: 0 0 var(--space-2) var(--hour-gutter); }
  .weekday { font-size: var(--text-subheadline); color: var(--color-label-secondary); text-transform: uppercase; letter-spacing: .06em; }
  .date { font-size: var(--text-title3); font-weight: var(--weight-semibold); min-width: 28px; height: 28px; display: inline-flex; align-items: center; justify-content: center; border-radius: var(--radius-capsule); }
  .date.today { background: var(--color-accent); color: var(--color-on-accent); }
  .strip { display: flex; flex-direction: column; gap: var(--space-1); padding: 0 0 var(--space-2) var(--hour-gutter); max-height: 30%; overflow: hidden; }
  .strip.open { max-height: 50%; overflow-y: auto; }
  .allday { display: flex; align-items: center; gap: var(--space-2); text-align: left; padding: var(--space-1) var(--space-2); border: 0; border-left: 3px solid var(--color-accent); border-radius: var(--radius-small); background: var(--color-accent-soft); }
  .allday.on { background: var(--color-accent-selected); }
  .allday .title { flex: 1; min-width: 0; font-size: var(--text-callout); font-weight: var(--weight-semibold); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .allday .account { font-size: var(--text-caption); color: var(--color-label-secondary); }
  .more { align-self: flex-start; border: 0; background: none; padding: var(--space-1) var(--space-2); color: var(--color-accent-text); font-size: var(--text-callout); }
</style>
