<script lang="ts">
  // The pill (docs/UX.md, "The pill" and "The voice while you talk", U-13 to U-16). Rust sends
  // each state as the `pill` event and sizes the panel; this page draws it. Nothing runs while
  // the pill is hidden or at rest.
  import { onMount, type Component } from 'svelte';
  import { commands, on, type Card, type Payload, type PillView } from '../lib/ipc';
  import CardView from './Card.svelte';
  import { Voice, type Motion } from './voice';

  let kind = $state('hidden');
  let label = $state('');
  let card = $state<Card | null>(null);
  // Card keys: whether the card on screen answers to its keys, or to a click only.
  let keys = $state<string | null>(null);
  // The time the card on screen has left, from Rust (issue 1361).
  let time = $state<Payload<'card-time'> | null>(null);
  let canvas: HTMLCanvasElement;
  let voice: Voice;
  // The quick sheet (spec 391): its code loads when it first opens, not at rest (R-34); each
  // opening is a fresh sheet.
  type SheetProps = { keys: string | null; ask: boolean; onclose: () => void };
  let Sheet = $state<Component<SheetProps> | null>(null);
  let opening = $state(0);
  // Opened by the shortcut: the ask box has the cursor at once (spec 391, R-6).
  let ask = $state(false);

  // Recording, held or hands-free: the bars follow the voice.
  const voiced = (k: string) => k === 'recording' || k === 'locked';
  const motionOf = (k: string): Motion => (voiced(k) ? 'voice' : k === 'working' ? 'working' : 'still');
  // #1233: the last seconds of a dictation ("0:09") stand in the bars' place.
  const counting = $derived(voiced(kind) && label !== '');
  const moving = $derived(motionOf(kind) !== 'still' && !counting);
  const muted = $derived(kind === 'quiet' || kind === 'notice');

  async function openSheet(view: PillView) {
    // The sheet already open stays as it is: a repeated view never rebuilds it (it would lose
    // its tab, selection and ⌘Z).
    // The shortcut's second view says the box has the cursor (R-6): the open sheet puts it there.
    if (kind === 'sheet') {
      if (view.label === 'ask') ask = true;
      return;
    }
    ask = view.label === 'ask';
    card = null;
    keys = null;
    kind = 'sheet';
    voice.set('still');
    opening++;
    Sheet ??= (await import('./sheet/QuickSheet.svelte')).default;
  }

  function render(view: PillView) {
    card = null;
    if (view.kind === 'sheet') {
      openSheet(view);
      return;
    }
    if (view.kind === 'card') {
      commands.pillCard().then((c) => {
        if (c) showCard(c);
      });
      return;
    }
    const was = kind;
    kind = view.kind;
    label = view.label;
    voice.set(motionOf(kind));
    // The first frame of a dictation, for scripts/measure-pill.sh: the second animation frame
    // after the change is the one the compositor has shown. Rust writes a mark only while
    // measuring.
    if (kind === 'recording' && was !== 'recording') {
      requestAnimationFrame(() => requestAnimationFrame(() => commands.pillDrawn(kind)));
    }
  }

  function hide() {
    card = null;
    kind = 'hidden';
    voice.set('still');
  }

  /** The sheet asked to close (Esc, a pop-out, a sheet that could not open): Rust hides the
   * panel and the bubble settles; the page stops drawing it at once. */
  function closeSheet() {
    hide();
    commands.sheetClose();
  }

  function showCard(view: Card) {
    // Spec 382 R-29 (review of PR 437): the similar issues filling in update the same command
    // card, whose keys Rust still holds and sends no new event for, so they stay shown. So with an
    // alert whose words change (spec 1291); a new one's event comes right after it. So with a
    // meeting's card in its other language (spec 1293): ↵ is still its yes, and it must say so. So with
    // an answer's card at each step and piece of its text: what changes its keys (spec 922 R-33), or a
    // new answer, has an event of its own right after it.
    const same =
      (card?.kind === 'command' && view.kind === 'command' && card.serial === view.serial) ||
      (card?.kind === 'alert' && view.kind === 'alert') ||
      (card?.kind === 'answer' && view.kind === 'answer') ||
      (card?.kind === 'meeting' && view.kind === 'meeting' && card.serial === view.serial);
    const wasDraft = card?.kind === 'command' && card.sheet_frame;
    const held = keys;
    hide();
    kind = 'card';
    card = view;
    keys = same ? held : null;
    // Spec 1049 R-11: a Draft's first frame, the second animation frame after it came, is
    // reported so Rust orders the native quick panel out only once the Draft is on screen.
    if (view.kind === 'command' && view.sheet_frame && !wasDraft) {
      requestAnimationFrame(() => requestAnimationFrame(() => commands.pillDrawn('draft')));
    }
  }

  function handsFree(event: MouseEvent, stop: boolean) {
    // #167 AC-4: the click stays off the pill itself.
    event.stopPropagation();
    commands.pillHandsFree(stop);
  }

  onMount(() => {
    voice = new Voice(canvas, window.matchMedia('(prefers-reduced-motion: reduce)'));
    // Ready for the next key-down before its event arrives, but still.
    voice.set('voice');
    voice.set('still');
    // A view sent before these listeners exist is lost (the bead is sent at launch), so once
    // they are in place the page asks for the current one, unless an event has already come.
    let heard = false;
    Promise.all([
      on('pill', (view) => {
        heard = true;
        render(view);
      }),
      on('pill-hidden', () => {
        heard = true;
        hide();
      }),
      on('card', (view) => {
        heard = true;
        showCard(view);
      }),
      on('card-keys', (state) => (keys = state)),
      on('card-time', (left) => (time = left)),
      on('level', (level) => voice.level(level ?? 0)),
    ])
      .then(() => commands.pillView())
      .then((view) => {
        if (!heard && view) render(view);
      });
  });
</script>

<!-- The panel never takes focus (it would steal it from the app being dictated into), so the
     pill answers clicks only. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div id="pill" class="pill {kind}" role="status" aria-live="polite" onclick={() => commands.pillClicked()}>
  <!-- Each state has an icon and a word, never colour alone (docs/UX.md). -->
  <span class="icon">{#if kind === 'recording'}<span class="dot"></span>{:else if kind === 'notice'}<span class="muted">🔒</span>{:else if kind === 'error'}<span class="alarm">!</span>{:else if kind === 'retry'}<span class="alarm">↻</span>{:else if kind === 'undo'}<span class="muted">↩</span>{/if}</span>
  <canvas bind:this={canvas} class:on={moving} aria-hidden="true"></canvas>
  <!-- VoiceOver does not say the seconds: its voice would be in the dictation. -->
  <span class="label" class:muted class:counting aria-hidden={counting}>{label}</span>
  <button class="hf cancel" aria-label="Cancel dictation" title="Cancel (Esc)" onclick={(e) => handsFree(e, false)}>✕</button>
  <button class="hf stop" aria-label="Done, paste" title="Done, paste" onclick={(e) => handsFree(e, true)}>✓</button>
</div>
<CardView {card} {keys} {time} />
{#if kind === 'sheet' && Sheet}
  {#key opening}<Sheet {keys} {ask} onclose={closeSheet} />{/key}
{/if}

<style>
  /* Tokens and states from docs/UX.md, "Visual language", "The pill" and "The voice while you
     talk" (U-14, U-15). */
  .pill {
    position: relative;
    width: 100%;
    height: 100%;
    border-radius: var(--radius-capsule);
    background: var(--color-pill-bg);
    box-shadow: inset 0 0 0 1px var(--color-pill-border);
    color: var(--color-pill-label);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 var(--space-8);
    font: 500 var(--text-body) var(--font-system);
    white-space: nowrap;
    /* The one spring from the bead's centre for every size change (docs/UX.md, 180 ms). */
    transition: width var(--duration) var(--easing), height var(--duration) var(--easing);
  }
  .pill.error, .pill.retry { box-shadow: inset 0 0 0 1.5px var(--color-recording); }
  /* The bead at rest (U-13, B: glass): a small dark glass bead with a soft highlight. Still:
     no animation runs while idle. */
  .pill.idle {
    width: 14px;
    height: 14px;
    padding: 0;
    background: var(--pill-bead);
    box-shadow: var(--shadow-bead);
  }
  .pill.idle::after {
    content: '';
    position: absolute;
    left: 3px;
    top: 2.5px;
    width: 4px;
    height: 4px;
    border-radius: var(--radius-capsule);
    background: var(--pill-bead-highlight);
  }
  .pill.idle > * { display: none !important; }
  /* Until the first view arrives, and whenever the panel is hidden or shows a card, nothing is
     drawn. */
  .pill.hidden, .pill.card, .pill.sheet { display: none; }
  /* The state's mark sits at the left edge, so the label and the voice stay in the exact centre. */
  .icon { position: absolute; left: 14px; top: 0; bottom: 0; display: flex; align-items: center; }
  .icon:empty { display: none; }
  .dot { width: 8px; height: 8px; border-radius: var(--radius-capsule); background: var(--color-recording); }
  .alarm { color: var(--color-recording); }
  /* Hands-free (#167): ✕ cancels at the left, ✓ stops and pastes at the right. Shown only in
     the locked state. */
  .hf {
    position: absolute; top: 0; bottom: 0; margin: auto 0; width: 20px; height: 20px;
    border: 0; padding: 0; border-radius: var(--radius-capsule); display: none; align-items: center;
    justify-content: center; background: var(--color-pill-hover); color: var(--color-pill-label-secondary);
    font: 600 var(--text-subheadline) var(--font-system);
  }
  .hf:hover { color: var(--color-pill-label); background: var(--color-pill-pressed); }
  .hf.cancel { left: 8px; }
  /* Green check, not a red stop: it accepts the dictation and pastes it (owner, 27 November). */
  .hf.stop { right: 8px; background: var(--color-done-soft); color: var(--color-done); font-size: var(--text-callout); }
  .hf.stop:hover { background: var(--color-done-soft-strong); color: var(--color-done); }
  .pill.locked .hf { display: flex; }
  canvas { flex: none; display: none; }
  canvas.on { display: block; }
  @media (prefers-reduced-motion: reduce) {
    /* Reduce motion: no spring, a short cross-fade instead. */
    .pill { transition: opacity 120ms linear; }
  }
  .label { overflow: hidden; text-overflow: ellipsis; }
  .label:empty { display: none; }
  .label.counting { font-weight: 600; font-variant-numeric: tabular-nums; }
  .muted { color: var(--color-pill-label-secondary); }
</style>
