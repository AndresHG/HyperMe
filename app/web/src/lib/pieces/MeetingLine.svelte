<script lang="ts">
  // One meeting of the day: its time, title, "now · until …" or "in 12 min", and Join while it
  // has a link and has not ended. Shared by Home's Schedule and the quick sheet's next-event
  // line (spec 391, R-18, R-44, D-7).
  import { duration } from '../format';
  import type { MeetingRow } from '../ipc';

  let { meeting, next = false, onjoin }: { meeting: MeetingRow; next?: boolean; onjoin: (link: string) => void } = $props();
</script>

<div class="meet" class:past={meeting.past} class:next data-piece="meeting-line">
  <time>{meeting.start}</time>
  <span class="title">
    <b>{meeting.title}</b>
    {#if meeting.now}<span class="soon">now · until {meeting.end}</span>
    {:else if meeting.starts_in_min != null}<span class="soon">in {duration(meeting.starts_in_min * 60)}</span>{/if}
  </span>
  {#if meeting.link && !meeting.past}
    <button onclick={() => onjoin(meeting.link ?? '')}>Join</button>
  {/if}
</div>

<style>
  .meet { display: flex; gap: var(--space-3); align-items: center; padding: var(--space-2) var(--space-3); border-radius: var(--radius-card); }
  .meet time { width: 42px; flex: none; font-variant-numeric: tabular-nums; color: var(--color-label-secondary); }
  .meet .title { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .meet .title b { font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meet .soon { font-size: var(--text-callout); color: var(--color-accent-text); font-weight: 600; }
  .meet.past { color: var(--color-label-secondary); }
  .meet.past time { color: var(--color-label-secondary); }
  .meet.next { background: var(--color-accent-soft); }
  .meet.next time, .meet.next .title b { font-weight: 600; color: var(--color-label); }
  .meet button { padding: var(--space-1) var(--space-3); border-radius: var(--radius-control); border: 0; background: var(--color-accent); color: var(--color-on-accent); font-size: var(--text-callout); font-weight: 600; }
</style>
