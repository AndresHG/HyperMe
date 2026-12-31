// "Remind me later" in the pages (specs/1291-alerts, R-20 to R-23): a row's action with its ⌘Z, for
// Home's Today and Calendar.
import { commands, type CloseOfferView, type TaskAction } from './ipc';
import { onTopSheet } from './ui';

const PUTS_OFF: TaskAction[] = ['remind', 'remind_words', 'remind_day', 'bring_back'];

/**
 * What ⌘Z takes back here, the last one last: the to-dos put off or brought back, and for an item of a
 * meeting that was removed what puts it back. It outlives a page's redraw.
 */
const moved: (number | (() => void))[] = [];

export const undoesWith = (putBack: () => void) => moved.push(putBack);
/** It was put back, or never will be. */
export const undoneBy = (putBack: () => void) => {
  const i = moved.lastIndexOf(putBack);
  if (i >= 0) moved.splice(i, 1);
};

/** Why an undo can never work now (`CHANGED_SINCE` in `tasks/put_off.rs`). */
const CHANGED_SINCE = 'Changed since, so it stays as it is now';

/** Runs a row's action. A ⌘Z that failed keeps its place, so the next one tries it again. */
export async function rowAct(id: number, action: TaskAction, value: string | null): Promise<CloseOfferView | null> {
  const place = moved.length;
  const offer = await commands.tasksAct(id, action, value).catch((e) => {
    if (action === 'put_back' && String(e) !== CHANGED_SINCE) moved.splice(place, 0, id);
    throw e;
  });
  if (PUTS_OFF.includes(action)) moved.push(id);
  return offer;
}

/** Whether the row's own field says why `action` was refused, so the page does not (R-21). */
export const saysWhy = (action: TaskAction) => action === 'remind_words' || action === 'remind_day';

/** ⌘Z on a page, not in a field or under a sheet: the to-do to put back as it was, if it is one. */
export function toPutBack(e: KeyboardEvent): number | undefined {
  if (!e.metaKey || e.altKey || e.ctrlKey || e.shiftKey || e.key.toLowerCase() !== 'z') return;
  if (e.repeat || typing(e.target) || !onTopSheet(undefined)) return;
  const last = moved.pop();
  if (last !== undefined) e.preventDefault();
  if (typeof last !== 'function') return last;
  last();
}

/** A field that takes typing. A radio does not: the page's letters still work on it. */
export function typing(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el) return false;
  if (el instanceof HTMLInputElement) return !['radio', 'checkbox', 'button'].includes(el.type);
  return el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable;
}
