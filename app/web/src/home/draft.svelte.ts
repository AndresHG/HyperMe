// The one ground-truth correction being edited (#370). Its text lives in its row's state
// (rows.svelte.ts), which outlives the History page, so a changed correction is only ever dropped
// by Discard or replaced by a successful save: leaving History keeps it and History reopens it,
// and closing the window asks first, through Tauri's own close-requested event. Quitting asks
// too (#375): Rust knows from here whether the correction has changed, and asks History only then.
import { getCurrentWindow } from '@tauri-apps/api/window';
import { commands, on, type End } from '../lib/ipc';
import { stateOf } from './rows.svelte';

export const draft = $state<{
  /** The dictation whose correction is open. */
  id: number | null;
  /** A close of the window waits for History's Discard question. */
  closing: boolean;
  /** A quit or restart of HyperMe waits for History's question (#375). */
  quitting: End | null;
  /** A save is on its way: a second ⌘↵, even from History opened again, waits, and so does a
   * quit, which the save ends when it lands (#375). */
  saving: boolean;
}>({ id: null, closing: false, quitting: null, saving: false });

/** Whether the open correction differs from the text it opened with. */
export function changed(): boolean {
  if (draft.id === null) return false;
  const mode = stateOf(draft.id).mode;
  return mode?.kind === 'correct' && mode.text !== mode.from;
}

/** Closes the window for good, after Discard. */
export function closeWindow() {
  void getCurrentWindow().destroy();
}

/** Brings History up to ask, from any section. */
function toHistory() {
  if (location.hash.replace(/^#/, '').split('/')[0] !== 'history') location.hash = 'history';
}

// Rust sends a quit or restart here only while it thinks the correction has changed (#375, AC-2,
// AC-7). Its answer can lag behind a save that just finished: with nothing changed here, HyperMe
// ends at once (AC-10).
void on('home://quit', (how) => {
  if (!changed()) return void commands.homeQuit();
  draft.quitting = how;
  toHistory();
});

// Only while a changed correction is open: otherwise the window closes as it always has.
$effect.root(() => {
  const dirty = $derived(changed());
  // #375, AC-1: Rust decides a quit without asking the page.
  $effect(() => void commands.homeDraftChanged(dirty));
  // #375, AC-10: a quit waiting for History's question with nothing changed any more (a save
  // landed, the dictation was deleted) ends at once, so no question shows up later by itself.
  $effect(() => {
    if (!draft.quitting || dirty) return;
    draft.quitting = null;
    void commands.homeQuit();
  });
  $effect(() => {
    if (!dirty) return;
    const off = getCurrentWindow().onCloseRequested((e) => {
      e.preventDefault();
      draft.closing = true;
      toHistory();
    });
    return () => void off.then((f) => f());
  });
});
