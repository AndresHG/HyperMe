<script lang="ts">
  // Home → Meetings (specs/1293-meetings, R-49, R-54): the list by day, and the page of one
  // meeting when the address names it (`#meetings/<id>`). Nothing opens a page by itself.
  import { onDestroy, onMount } from 'svelte';
  import { commands, on, type MeetingListed } from '../lib/ipc';
  import { Card } from '../lib/ui';
  import { duration, groupByDay, timeFormat } from '../lib/format';
  import Meeting from './Meeting.svelte';

  let { id }: { id: string | null } = $props();

  const STATES: Record<string, string> = {
    recording: 'Recording',
    cut: 'Cut off',
    to_read: 'Not read yet',
    reading: 'Reading the sound…',
    read_failed: 'Could not be read',
    no_words: 'No words found',
    text: 'Text ready',
    making_notes: 'Making the notes…',
    notes: 'Notes ready',
    nothing_found: 'Nothing to note',
    notes_failed: 'Notes failed',
  };
  const WARN = ['cut', 'read_failed', 'notes_failed'];

  let list = $state<MeetingListed[] | null>(null);
  let failed = $state('');
  let latest = 0;

  async function load() {
    if (id) return;
    const mine = ++latest;
    try {
      const answer = await commands.meetingsList();
      if (mine !== latest) return;
      list = answer;
      failed = '';
    } catch (e) {
      if (mine === latest) failed = String(e);
    }
  }

  const listening = on('home://refresh', (target) => {
    if (target === 'meetings') load();
  });
  onDestroy(() => void listening.then((stop) => stop()));
  onMount(() => void load());
</script>

{#if id}
  <Meeting {id} />
{:else}
  <section id="page-meetings" aria-labelledby="meetings-title">
    <header>
      <div>
        <h1 id="meetings-title">Meetings</h1>
        <p class="lead">The calls you chose to transcribe, with their notes and text.</p>
      </div>
    </header>
    {#if failed}
      <p class="error" role="alert">{failed}</p>
    {:else if list === null}
      <p class="empty">Loading your meetings…</p>
    {:else if list.length === 0}
      <p class="empty">No meetings yet. A call you transcribe shows here from the moment it starts.</p>
    {:else}
      {#each groupByDay(list, (m) => m.started_ms) as day (day.label)}
        <h2>{day.label}</h2>
        <Card>
          {#each day.items as m (m.id)}
            <button type="button" class="meeting" data-id={m.id} onclick={() => (location.hash = `meetings/${m.id}`)}>
              <span class="time">{timeFormat.format(new Date(m.started_ms))}</span>
              <span class="title">{m.title}</span>
              <span class="time">{m.lasted ? duration(m.lasted) : ''}</span>
              <span class="tag" class:warn={WARN.includes(m.state)} class:new={m.state === 'recording'}>{STATES[m.state] ?? ''}</span>
            </button>
          {/each}
        </Card>
      {/each}
    {/if}
  </section>
{/if}

<style>
  h2 { margin-top: var(--space-5); }
  .meeting { display: flex; align-items: center; gap: var(--space-3); width: 100%; box-sizing: border-box; padding: var(--space-3) var(--space-4); border: 0; background: none; text-align: left; font-size: var(--text-body); }
  .meeting + .meeting { border-top: var(--border-width) solid var(--color-separator); }
  .meeting:hover { background: var(--color-hover); }
  .time { flex: none; color: var(--color-label-secondary); font-size: var(--text-subheadline); font-variant-numeric: tabular-nums; }
  .title { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tag { flex: none; }
</style>
