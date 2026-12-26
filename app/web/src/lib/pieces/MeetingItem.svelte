<script lang="ts">
  // An open item of a meeting (specs/1293-meetings, R-36 to R-38), on the meeting's page and in "From
  // your meetings" on Home: whose, by when, its quote, and Accept, Edit and Remove while it waits.
  import { tick } from 'svelte';
  import type { MeetingLine } from '../ipc';
  import { LOCALE } from '../format';
  import { Button, Field } from '../ui';
  import MeetingQuotes from './MeetingQuotes.svelte';

  interface Props {
    line: MeetingLine;
    /** An action runs: no other press until it ends. */
    acting: boolean;
    leads: (turn: number) => (() => void) | undefined;
    /** Makes it a to-do with this title. Answers whether it was done. */
    accept: (title: string) => Promise<boolean | null>;
    remove: () => void;
    makeMine?: () => void;
  }
  let { line, acting, leads, accept, remove, makeMine }: Props = $props();

  let editing = $state(false);
  let draft = $state('');
  const dueFormat = new Intl.DateTimeFormat(LOCALE, { weekday: 'short', day: 'numeric', month: 'short' });

  const whenDue = $derived.by(() => {
    if (line.due) return ` · due ${dueFormat.format(new Date(`${line.due}T12:00`))}`;
    return line.due_said ? ` · "${line.due_said}"` : '';
  });

  async function add(title: string) {
    if (await accept(title)) editing = false;
  }

  async function edit() {
    editing = true;
    draft = line.text;
    await tick();
    document.querySelector<HTMLInputElement>('#edit-item')?.focus();
  }

  function editKeys(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.isComposing) add(draft);
    else if (e.key === 'Escape') editing = false;
  }
</script>

{#if editing}
  <div class="edit">
    <Field id="edit-item" aria-label="To-do" bind:value={draft} onkeydown={editKeys} />
    <Button variant="primary" disabled={acting || !draft.trim()} onclick={() => add(draft)}>Add to my to-dos</Button>
    <Button onclick={() => (editing = false)}>Cancel</Button>
  </div>
{:else}
  <p class="said">{line.text}</p>
  <p class="facts">{line.owner || 'Not clear whose'}{whenDue}</p>
{/if}
<MeetingQuotes {line} {leads} />
{#if line.accepted}
  <span class="tag">In your to-dos</span>
{:else if !editing}
  <div class="actions">
    {#if line.mine}
      <Button size="small" disabled={acting} onclick={() => add(line.text)}>Accept</Button>
      <Button size="small" disabled={acting} onclick={edit}>Edit</Button>
    {:else if makeMine}
      <Button size="small" disabled={acting} onclick={makeMine}>Make it mine</Button>
    {/if}
    <Button size="small" variant="borderless" disabled={acting} onclick={remove}>Remove</Button>
  </div>
{/if}

<style>
  p { margin: 0; }
  .said { user-select: text; -webkit-user-select: text; overflow-wrap: anywhere; }
  .facts { color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .actions { display: flex; gap: var(--space-2); }
  .edit { display: flex; gap: var(--space-2); width: 100%; }
  .edit > :global(.field) { flex: 1; }
</style>
