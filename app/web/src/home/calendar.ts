// Small helpers for the Calendar section (specs/232-calendar): days as `YYYY-MM-DD`, the
// range a view shows, and the key of an item on the grid. Nothing is stored by the page
// (spec 98, R-24).
import type { GridItem } from '../lib/ipc';

/** A local day as `YYYY-MM-DD`. */
export function iso(d: Date): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

/** `day` moved by `n` days, on the wall clock. */
export function addDays(day: string, n: number): string {
  const [y = 1970, m = 1, d = 1] = day.split('-').map(Number);
  return iso(new Date(y, m - 1, d + n));
}

/** The minutes since local midnight now. */
export function minuteNow(): number {
  const d = new Date();
  return d.getHours() * 60 + d.getMinutes();
}

/** The key an item is opened by: an event's own key, or its task's. */
export function keyOf(item: GridItem): string {
  return item.event ? item.event.key : `task/${item.task?.id ?? ''}`;
}

/** The key an item is selected by: its day and its key. An event over several days has the same
 * key in each of them, and each copy is a stop of its own for ↑ and ↓ (R-22a). */
export function selOf(day: string, item: GridItem): string {
  return `${day}/${keyOf(item)}`;
}

/** The Monday of `day`'s week: Week view starts on Monday (R-3). */
export function mondayOf(day: string): string {
  const [y = 1970, m = 1, d = 1] = day.split('-').map(Number);
  const weekday = new Date(y, m - 1, d).getDay();
  return addDays(day, -((weekday + 6) % 7));
}
