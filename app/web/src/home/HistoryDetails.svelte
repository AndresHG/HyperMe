<script lang="ts">
  // One dictation's details, in a sheet over History (owner, 28 November 2026): its audio with a
  // player, the text, what speech heard before cleanup, the providers and the trace's stage bars
  // (spec 200, R-10, R-11). The row itself stays short; this replaces the details it used to open
  // inline. Its buttons hand back to History, which owns the actions.
  //
  // Correct for ground truth edits the text here, beside the audio bar (owner, 30 November 2026;
  // #370, amending spec 267 R-4): the bar keeps working by mouse and by keys that never type,
  // ⌥⌘← ⌥⌘→ to step 5 s, and the editor keeps its text, caret and selection. Space plays or pauses
  // while the player has the focus; ⌥Space is the quick panel's alone (#1493).
  import type { Item } from '../lib/ipc';
  import { Button } from '../lib/ui';
  import { dayLabel, timeFormat } from '../lib/format';
  import Icon from './Icon.svelte';
  import { untrack } from 'svelte';
  import { HELD, player, seek, toggle } from './player.svelte';
  import { stateOf } from './rows.svelte';
  import { commands } from '../lib/ipc';
  import { fitText, onTopSheet } from '../lib/ui';

  let {
    item,
    onrun,
    onclose,
    oncancel,
    onsave,
  }: {
    item: Item;
    onrun: (action: string) => void;
    onclose: () => void;
    /** Ends the edit: History asks first when the text changed (#370). */
    oncancel: () => void;
    /** Save as ground truth (spec 267, R-4). */
    onsave: () => void;
  } = $props();

  const row = $derived(stateOf(item.id));
  const has = (id: string) => item.actions.some((a) => a.id === id);
  const languages = new Intl.DisplayNames(['en'], { type: 'language' });
  const language = $derived(item.language ? languages.of(item.language.split('-')[0] ?? item.language) : null);
  const meta = $derived([`${dayLabel(item.started_ms)}, ${timeFormat.format(new Date(item.started_ms))}`, item.app, language].filter(Boolean).join(' · '));
  const heardDiffers = $derived(has('undo-edit'));
  const editing = $derived(row.mode?.kind === 'correct' ? row.mode : null);
  let editor = $state<HTMLTextAreaElement>();

  // Spec 267, R-4: Correct opens the whole text, selected, ready to type over.
  // Opened again (History came back to it), it only takes the focus (#370).
  $effect(() => {
    const mode = row.mode;
    if (mode?.kind !== 'correct' || !editor) return;
    editor.focus();
    untrack(() => {
      if (mode.opened) return;
      editor?.select();
      mode.opened = true;
    });
  });

  /** Back to the editor as it was (WebKit keeps a text area's selection while it is not focused). */
  export function focusEditor() {
    editor?.focus();
  }

  let correctButton = $state<HTMLButtonElement>();
  let doneButton = $state<HTMLButtonElement>();
  /** After an edit ends, the focus stays in the sheet. */
  export function focusAfterEdit() {
    (correctButton ?? doneButton)?.focus();
  }

  // A failed save's message goes once the text changes.
  $effect(() => {
    void editing?.text;
    untrack(() => {
      if (row.say?.bad) row.say = null;
    });
  });

  const STEP = 5;
  function play() {
    toggle(item.id, item.audio_ms / 1000);
  }
  function step(by: number) {
    if (!mine) play();
    seek(player.at + by);
  }

  // The player's keys work while typing: a modifier keeps them out of the text (#370, AC-2).
  // Only while the details are the sheet on top: a question or Settings over them has the keys
  // (#374, AC-1).
  let root = $state<HTMLDivElement>();
  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || !root || !onTopSheet(root)) return;
    if (item.has_audio && e.altKey && e.metaKey && !e.shiftKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
      e.preventDefault();
      step(e.key === 'ArrowLeft' ? -STEP : STEP);
    } else if (e.metaKey && !e.altKey && !e.shiftKey && e.key === 'e' && !editing && has('correct')) {
      e.preventDefault();
      onrun('correct');
    }
  }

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

<svelte:window {onkeydown} />

<div class="details" id="details" bind:this={root}>
  <div class="head">
    <h2>Dictation</h2>
    <span class="meta">{meta}</span>
  </div>
  {#if item.has_audio}
    <div class="player">
      <!-- A click keeps the focus where it is, so the editor keeps its caret. Held, it keeps the
           focus too (`toggle` plays nothing then): off, the focus went on to Delete, and Space with it. -->
      <button
        class="play"
        aria-label={mine && player.playing ? 'Pause' : 'Play'}
        title={player.held ? HELD : mine && player.playing ? 'Pause' : 'Play'}
        aria-disabled={player.held}
        onmousedown={(e) => editing && e.preventDefault()}
        onkeydown={(e) => {
          // Only Space alone plays: with a modifier it is another shortcut, should it reach the page (#1493).
          if (e.code === 'Space' && (e.altKey || e.metaKey || e.ctrlKey || e.shiftKey)) e.preventDefault();
        }}
        onclick={play}
        ><Icon name={mine && player.playing ? 'pause' : 'play'} size={12} /></button
      >
      <input
        type="range"
        min="0"
        max={length || 1}
        step="0.1"
        value={at}
        aria-label="Position"
        disabled={player.held}
        onkeydown={(e) => {
          // On the button beside it Space is the browser's own click.
          if (e.key !== ' ' || e.altKey || e.metaKey || e.ctrlKey || e.shiftKey) return;
          e.preventDefault();
          if (!e.repeat) play();
        }}
        oninput={(e) => {
          if (!mine) play();
          seek(Number((e.target as HTMLInputElement).value));
        }}
        onpointerup={() => editing && focusEditor()}
        onchange={() => editing && focusEditor()}
      />
      <span class="clock">{clock(at)} / {clock(length)}</span>
    </div>
    {#if player.held}<p class="hint" role="status">{HELD}</p>{/if}
  {/if}
  {#if editing}
    <div class="edit">
      <p class="label">Text as it should have been</p>
      <textarea
        bind:this={editor}
        bind:value={editing.text}
        use:fitText={{ min: 4, max: 10, text: editing.text }}
        aria-label="The text as it should have been"
        onkeydown={(e) => {
          if (e.isComposing) return;
          if (e.key === 'Enter' && e.metaKey) {
            e.preventDefault();
            e.stopPropagation();
            onsave();
          }
          if (e.key === 'Escape') {
            e.preventDefault();
            e.stopPropagation();
            oncancel();
          }
        }}
      ></textarea>
      <!-- A save that failed says so here: the row is under the sheet. -->
      {#if row.say?.bad}<p class="hint bad" id="correct-error">{row.say.text}</p>{/if}
      <p class="hint">Leave it empty if nothing should have been typed.</p>
      <p class="hint">
        <kbd>⌥⌘←</kbd><kbd>⌥⌘→</kbd> {STEP} s back or forward · <kbd>⌘↵</kbd> Save · <kbd>Esc</kbd> Cancel
      </p>
    </div>
  {:else}
    <div>
      <p class="label">Text</p>
      <p class="text" class:failed={item.state === 'failed'}>{item.state === 'failed' ? item.message || 'Failed' : item.text}</p>
    </div>
  {/if}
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
    {#if editing}
      <span class="grow"></span>
      <Button onclick={oncancel}>Cancel</Button>
      <Button variant="primary" onclick={onsave}>Save as ground truth</Button>
    {:else}
      <Button onclick={() => onrun('delete')}><span class="danger">Delete</span></Button>
      <span class="grow"></span>
      {#if has('correct')}<Button bind:ref={correctButton} onclick={() => onrun('correct')}>Correct for ground truth</Button>{/if}
      {#if has('copy')}<Button onclick={() => onrun('copy')}>Copy</Button>{/if}
      <Button variant="primary" bind:ref={doneButton} onclick={onclose}>Done</Button>
    {/if}
  </div>
</div>

<style>
  /* The sheet keeps this off its edges (Sheet, size medium). */
  .details { display: flex; flex-direction: column; gap: var(--space-4); }
  .head { display: flex; justify-content: space-between; align-items: baseline; gap: var(--space-4); }
  h2 { font: var(--weight-semibold) var(--text-title2) var(--font-system); margin: 0; color: var(--color-label); text-transform: none; letter-spacing: normal; }
  .meta { color: var(--color-label-secondary); font-size: var(--text-callout); text-align: right; }
  .player { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-3); border-radius: var(--radius-card); background: var(--color-fill); }
  .play { flex: none; width: var(--control-height-large); height: var(--control-height-large); border: 0; padding: 0; border-radius: var(--radius-capsule); background: var(--color-accent); color: var(--color-on-accent); display: flex; align-items: center; justify-content: center; }
  .play[aria-disabled='true'] { background: transparent; color: var(--color-label-tertiary); }
  input[type='range'] { flex: 1; min-width: 0; margin: 0; accent-color: var(--color-accent); }
  .clock { flex: none; font-size: var(--text-callout); color: var(--color-label-secondary); font-variant-numeric: tabular-nums; }
  .label { font-size: var(--text-subheadline); font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--color-label-secondary); margin: 0 0 var(--space-1); }
  .text, .heard { margin: 0; line-height: 1.45; white-space: pre-wrap; overflow-wrap: anywhere; -webkit-user-select: text; user-select: text; }
  .text.failed { color: var(--color-orange-text); }
  .heard { color: var(--color-label-secondary); }
  .edit { display: flex; flex-direction: column; gap: var(--space-1); }
  textarea { font: inherit; font-size: var(--text-body); line-height: var(--leading-body); padding: var(--space-2); border-radius: var(--radius-control); border: var(--border-width) solid var(--color-accent); background: var(--color-content-bg); color: inherit; resize: vertical; }
  .hint { margin: 0; font-size: var(--text-callout); color: var(--color-label-secondary); }
  .hint.bad { color: var(--color-red-text); }
  kbd { font: var(--text-subheadline) var(--font-system); color: var(--color-label-secondary); padding: 0 var(--space-1); }
  .facts { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--space-3); font-size: var(--text-callout); }
  .facts div { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .facts span { display: block; color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .stages { display: grid; grid-template-columns: 110px 1fr 64px; gap: var(--space-1) var(--space-2); align-items: center; font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .track { position: relative; height: 8px; }
  .fill { position: absolute; top: 0; height: 8px; min-width: 2px; border-radius: var(--radius-small); background: var(--color-accent); opacity: 0.7; }
  .ms { text-align: right; font-variant-numeric: tabular-nums; }
  /* Pinned to the sheet's bottom edge, over what scrolls under it, so Save and Cancel are always in
     view (#1050, owner, 18 December 2026: "Botones fijos abajo"). It reaches through the sheet's
     own padding to its edge, with that padding as its own. */
  .buttons { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-4) 0 var(--space-5); margin-bottom: calc(-1 * var(--space-5)); border-top: var(--border-width) solid var(--color-separator); position: sticky; bottom: calc(-1 * var(--space-5)); background: var(--color-content-bg); }
  .grow { flex: 1; }
  .danger { color: var(--color-red-text); }
</style>
