// The one ground-truth correction being edited (#370). Its text lives in its row's state
// (rows.svelte.ts), which outlives the History page, so a changed correction is only ever dropped
// by Discard or replaced by a successful save: leaving History keeps it and History reopens it,
// and closing the window asks first, through Tauri's own close-requested event.
import { getCurrentWindow } from '@tauri-apps/api/window';
import { stateOf } from './rows.svelte';

export const draft = $state<{
  /** The dictation whose correction is open. */
  id: number | null;
  /** A close of the window waits for History's Discard question. */
  closing: boolean;
  /** A save is on its way: a second ⌘↵, even from History opened again, waits. */
  saving: boolean;
}>({ id: null, closing: false, saving: false });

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

// Only while a changed correction is open: otherwise the window closes as it always has.
$effect.root(() => {
  const dirty = $derived(changed());
  $effect(() => {
    if (!dirty) return;
    const off = getCurrentWindow().onCloseRequested((e) => {
      e.preventDefault();
      draft.closing = true;
      if (location.hash.replace(/^#/, '').split('/')[0] !== 'history') location.hash = 'history';
    });
    return () => void off.then((f) => f());
  });
});
