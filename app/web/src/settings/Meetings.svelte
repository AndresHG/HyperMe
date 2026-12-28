<script lang="ts">
  // Meetings (#1502; spec 1293, R-27, R-40, R-50, R-55): how long the sound is kept, who writes the
  // notes, and what is done by itself when a meeting ends. Who reads the text comes from Rust, by the
  // rule a new meeting follows, so the page never says something else.
  import { commands, type KeepSound, type MeetingSettings } from '../lib/ipc';
  import { Button } from '../lib/ui';
  import { useSettings } from './state.svelte';

  let { m, on }: { m: MeetingSettings; on: boolean } = $props();
  const s = useSettings();

  /** A limit that would delete sound now: nothing is saved until the user says so. */
  let asking = $state<{ keep: KeepSound; count: number } | null>(null);
  $effect(() => {
    if (!on) asking = null;
  });

  async function keepSound(keep: KeepSound, agreed = 0) {
    try {
      const count = await commands.meetingsKeepSound(keep, agreed);
      s.error = '';
      await s.refreshMeetings();
      asking = count ? { keep, count } : null;
    } catch (e) {
      asking = null;
      s.fail(e);
      return false;
    }
    return true;
  }
  async function pickSound(e: Event & { currentTarget: HTMLSelectElement }) {
    const select = e.currentTarget;
    if (!(await keepSound(select.value as KeepSound))) select.value = m.keep_sound;
  }
  async function save(key: string, input: HTMLInputElement | HTMLSelectElement) {
    await s.save('meetings', key, input instanceof HTMLInputElement ? input.checked : input.value);
    await s.refreshMeetings();
    // What is saved, also when the change was refused.
    if (input instanceof HTMLSelectElement) input.value = m.cleanup;
    else input.checked = !![...m.after, ...m.ask_in].find((a) => a.setting === key)?.on;
  }
</script>

<section id="meetings" class:on>
  <h1>Meetings</h1>
  {#if m.too_old}
    <p class="lead" data-search data-words="meetings transcribe calls">Meetings need macOS 26 or later, which can turn a call into text on this Mac.</p>
  {:else}
    <p class="lead">The sound of a meeting never leaves this Mac. Its text and notes stay until you delete the meeting.</p>
    <div class="row" data-words="meetings sound audio recording retention days delete">
      <div class="what">
        Keep the sound<small
          >{(asking?.keep ?? m.keep_sound) === 'until-notes' ? 'A meeting without notes, or where one side gave no words, keeps its sound for 30 days.' : 'Older sound is deleted.'} Sound that could not be read
          stays.</small
        >
      </div>
      <select aria-label="Keep the sound" value={asking?.keep ?? m.keep_sound} onchange={pickSound}>
        <option value="until-notes">Until the notes are ready</option>
        <option value="7-days">7 days</option>
        <option value="30-days">30 days</option>
      </select>
    </div>
    {#if asking}
      {@const { keep, count } = asking}
      <div class="row" id="meetings-ask" role="alert">
        <div class="what">Delete the sound of {count} {count === 1 ? 'meeting' : 'meetings'} now?<small>This cannot be undone. The text and the notes stay.</small></div>
        <span class="actions">
          <Button size="small" onclick={() => keepSound(keep, count)}>Delete sound</Button>
          <Button size="small" variant="borderless" onclick={() => (asking = null)}>Cancel</Button>
        </span>
      </div>
    {/if}
    <div class="row" data-words="meetings notes provider cloud local privacy off">
      <div class="what">Who writes the notes<small id="meetings-who">{m.who_reads}</small></div>
      <select aria-label="Who writes the notes" value={m.cleanup} onchange={(e) => save('cleanup', e.currentTarget)}>
        <option value="cloud">Cloud</option>
        <!-- Not offered until a long meeting has been measured on one (spec 1293); shown when it is set. -->
        {#if m.cleanup === 'this-mac'}<option value="this-mac">On this Mac</option>{/if}
        <option value="off">Off</option>
      </select>
    </div>
    {#each m.ask_in as a (a.setting)}
      <div class="row" data-words="meetings calls transcribe ask browser google meet">
        <div class="what">
          {a.title}<small>When a call starts there, HyperMe asks whether to transcribe it. Nothing is recorded before you press Transcribe.</small>
        </div>
        <input type="checkbox" aria-label={a.title} checked={a.on} onchange={(e) => save(a.setting, e.currentTarget)} />
      </div>
    {/each}
    {#each m.after as a (a.setting)}
      <div class="row" data-words="meetings notes automatic">
        <div class="what">
          {a.title}<small>{m.by_itself ? 'Counts from the next meeting. When off, press Make notes on the meeting.' : 'Choose first who writes the notes.'}</small>
        </div>
        <input
          type="checkbox"
          aria-label={a.title}
          checked={a.on && m.by_itself}
          disabled={!m.by_itself}
          onchange={(e) => save(a.setting, e.currentTarget)}
        />
      </div>
    {/each}
  {/if}
</section>

<style>
  .actions { display: flex; gap: var(--space-2); flex: none; }
</style>
