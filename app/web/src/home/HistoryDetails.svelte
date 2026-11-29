<script lang="ts">
  // One dictation's details, in a sheet over History (owner, 28 November 2026): its audio with a
  // player, the text, what speech heard before cleanup, the providers and the trace's stage bars
  // (spec 200, R-10, R-11). The row itself stays short; this replaces the details it used to open
  // inline. Its buttons hand back to History, which owns the actions.
  import type { Item } from '../lib/ipc';
  import { Button } from '../lib/ui';
  import { dayLabel, timeFormat } from './format';
  import Icon from './Icon.svelte';
  import { player, seek, toggle } from './player.svelte';
  import { stateOf } from './rows.svelte';
  import { commands } from '../lib/ipc';

  let { item, onrun, onclose }: { item: Item; onrun: (action: string) => void; onclose: () => void } = $props();

  const row = $derived(stateOf(item.id));
  const has = (id: string) => item.actions.some((a) => a.id === id);
  const languages = new Intl.DisplayNames(['en'], { type: 'language' });
  const language = $derived(item.language ? languages.of(item.language.split('-')[0] ?? item.language) : null);
  const meta = $derived([`${dayLabel(item.started_ms)}, ${timeFormat.format(new Date(item.started_ms))}`, item.app, language].filter(Boolean).join(' · '));
  const heardDiffers = $derived(has('undo-edit'));

  // The trace is read once per item, when its details first open; nothing shows without one.
  $effect(() => {
    if (row.trace !== undefined) return;
    const s = row;
    s.trace = null;
    commands
      .historyTrace(item.id)
      .then((t) => (s.trace = t ?? false))
      .catch(() => (s.trace = false));
  });

  const STAGE_NAMES: Record<string, string> = {
    mic_start: 'Microphone start',
    speech: 'Speech',
    dictionary: 'Dictionary',
    cleanup: 'Cleanup',
    insert: 'Paste',
    history_write: 'History write',
    router: 'Keywords',
    classifier: 'Classifier',
    fields: 'Tool call',
  };
  const trace = $derived(row.trace || null);
  const end = $derived(trace ? Math.max(...trace.bars.map((b) => (b.start_ms ?? 0) + (b.duration_ms ?? 0))) || 1 : 1);
  const ready = $derived(trace?.bars.find((b) => b.stage === 'insert'));

  const mine = $derived(player.id === item.id);
  const length = $derived(mine && player.length ? player.length : item.audio_ms / 1000);
  const at = $derived(mine ? player.at : 0);
  const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
</script>

<div class="details" id="details">
  <div class="head">
    <h2>Dictation</h2>
    <span class="meta">{meta}</span>
  </div>
  {#if item.has_audio}
    <div class="player">
      <button class="play" aria-label={mine && player.playing ? 'Pause' : 'Play'} onclick={() => toggle(item.id, item.audio_ms / 1000)}
        ><Icon name={mine && player.playing ? 'pause' : 'play'} size={12} /></button
      >
      <input
        type="range"
        min="0"
        max={length || 1}
        step="0.1"
        value={at}
        aria-label="Position"
        oninput={(e) => {
          if (!mine) toggle(item.id, item.audio_ms / 1000);
          seek(Number((e.target as HTMLInputElement).value));
        }}
      />
      <span class="clock">{clock(at)} / {clock(length)}</span>
    </div>
  {/if}
  <div>
    <p class="label">Text</p>
    <p class="text" class:failed={item.state === 'failed'}>{item.state === 'failed' ? item.message || 'Failed' : item.text}</p>
  </div>
  {#if item.heard && heardDiffers}
    <div>
      <p class="label">What was heard</p>
      <p class="heard">{item.heard}</p>
    </div>
  {/if}
  {#if trace}
    <div class="facts">
      {#if trace.speech}<div><span>Speech</span>{trace.speech.join(' · ')}</div>{/if}
      {#if trace.cleanup}<div><span>Cleanup</span>{trace.cleanup.join(' · ')}</div>{/if}
      {#if item.audio_ms}<div><span>Spoke</span>{Math.max(1, Math.round(item.audio_ms / 1000))} s</div>{/if}
      {#if ready}<div><span>Ready in</span>{Math.round((ready.start_ms ?? 0) + (ready.duration_ms ?? 0))} ms</div>{/if}
    </div>
    {#if trace.bars.length}
      <div class="stages">
        {#each trace.bars as b, i (i)}
          <span>{STAGE_NAMES[b.stage] || b.stage}</span>
          <div class="track"><div class="fill" style:left="{(100 * (b.start_ms ?? 0)) / end}%" style:width="{(100 * (b.duration_ms ?? 0)) / end}%"></div></div>
          <span class="ms">{Math.round(b.duration_ms ?? 0)} ms</span>
        {/each}
      </div>
    {/if}
  {/if}
  <div class="buttons">
    <Button onclick={() => onrun('delete')}><span class="danger">Delete</span></Button>
    <span class="grow"></span>
    {#if has('correct')}<Button onclick={() => onrun('correct')}>Correct for ground truth</Button>{/if}
    {#if has('copy')}<Button onclick={() => onrun('copy')}>Copy</Button>{/if}
    <Button variant="primary" onclick={onclose}>Done</Button>
  </div>
</div>

<style>
  .details { display: flex; flex-direction: column; gap: var(--space-4); padding: var(--space-5); }
  .head { display: flex; justify-content: space-between; align-items: baseline; gap: var(--space-4); }
  h2 { font: var(--weight-semibold) var(--text-title2) var(--font-system); margin: 0; color: var(--color-label); text-transform: none; letter-spacing: normal; }
  .meta { color: var(--color-label-secondary); font-size: var(--text-callout); text-align: right; }
  .player { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-3); border-radius: var(--radius-card); background: var(--color-fill); }
  .play { flex: none; width: var(--control-height-large); height: var(--control-height-large); border: 0; padding: 0; border-radius: var(--radius-capsule); background: var(--color-accent); color: var(--color-on-accent); display: flex; align-items: center; justify-content: center; }
  input[type='range'] { flex: 1; min-width: 0; margin: 0; accent-color: var(--color-accent); }
  .clock { flex: none; font-size: var(--text-callout); color: var(--color-label-secondary); font-variant-numeric: tabular-nums; }
  .label { font-size: var(--text-subheadline); font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--color-label-secondary); margin: 0 0 var(--space-1); }
  .text, .heard { margin: 0; line-height: 1.45; white-space: pre-wrap; overflow-wrap: anywhere; -webkit-user-select: text; user-select: text; }
  .text.failed { color: var(--color-orange-text); }
  .heard { color: var(--color-label-secondary); }
  .facts { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--space-3); font-size: var(--text-callout); }
  .facts div { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .facts span { display: block; color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .stages { display: grid; grid-template-columns: 110px 1fr 64px; gap: var(--space-1) var(--space-2); align-items: center; font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .track { position: relative; height: 8px; }
  .fill { position: absolute; top: 0; height: 8px; min-width: 2px; border-radius: var(--radius-small); background: var(--color-accent); opacity: 0.7; }
  .ms { text-align: right; font-variant-numeric: tabular-nums; }
  .buttons { display: flex; align-items: center; gap: var(--space-2); padding-top: var(--space-4); border-top: var(--border-width) solid var(--color-separator); }
  .grow { flex: 1; }
  .danger { color: var(--color-red-text); }
</style>
