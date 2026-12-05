// Small helpers for the Calendar section (specs/232-calendar): days as `YYYY-MM-DD`, the
// range a view shows, and the key of an item on the grid. Nothing is stored by the page
// (spec 98, R-24).
import type { DayView, GridItem } from '../lib/ipc';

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

/** The days of `[from, to)` with nothing on them yet: what a step shows until the range's first
 *  answer, with "Loading…", so the grid stays in place and only its contents change (#499, R-16). */
export function blankDays(from: string, to: string): DayView[] {
  const today = iso(new Date());
  const days: DayView[] = [];
  for (let day = from; day < to; day = addDays(day, 1)) {
    const [y = 1970, m = 1, d = 1] = day.split('-').map(Number);
    const weekday = new Date(y, m - 1, d).toLocaleDateString('en-GB', { weekday: 'long' });
    days.push({ day, weekday, date: String(d), today: day === today, all_day: [], tasks: [], timed: [], now: null });
  }
  return days;
}

/** The Monday of `day`'s week: Week view starts on Monday (R-3). */
export function mondayOf(day: string): string {
  const [y = 1970, m = 1, d = 1] = day.split('-').map(Number);
  const weekday = new Date(y, m - 1, d).getDay();
  return addDays(day, -((weekday + 6) % 7));
}

// The hour window (R-3a to R-3e, D-10): the grid shows `hours` whole hours from `start`, never
// the whole day.

/** The hours of a full window, and the fewest a short page shows (R-3a, R-3b). */
export const WINDOW_HOURS = 10;
const MIN_HOURS = 4;
/** The smallest hour row, in points (R-3b). */
const MIN_HOUR_PT = 24;

/** How many whole hours fit in `room` points at 24 pt or more each (R-3b). */
export function hoursThatFit(room: number): number {
  return Math.max(MIN_HOURS, Math.min(WINDOW_HOURS, Math.floor(room / MIN_HOUR_PT)));
}

const clampStart = (start: number, hours: number) => Math.max(0, Math.min(24 - hours, start));

/** The window's first hour before any shift: 3 hours before the current hour when the range holds
 *  today, 08:00 otherwise. A shorter window keeps the same middle, and on today it always holds
 *  the current hour (R-3a, R-3b). */
export function baseStart(today: boolean, nowMinute: number, hours: number): number {
  const hour = Math.floor(nowMinute / 60);
  const full = today ? clampStart(hour - 3, WINDOW_HOURS) : 8;
  let start = full + Math.floor((WINDOW_HOURS - hours) / 2);
  if (today) start = Math.max(Math.min(start, hour), hour - hours + 1);
  return clampStart(start, hours);
}

/** The first hour once shifted by `shift`, inside the day (R-3c). */
export function shiftedStart(base: number, shift: number, hours: number): number {
  return clampStart(base + shift, hours);
}

/** Where an item lies against the window: wholly before, wholly after, or shown (R-3d). */
export function sideOf(item: { start: number; end: number }, start: number, hours: number): 'earlier' | 'later' | 'in' {
  if (item.end <= start * 60 && item.start < start * 60) return 'earlier';
  if (item.start >= (start + hours) * 60) return 'later';
  return 'in';
}

/** The nearest first hour that shows `item` whole, or as much of it as the window holds (R-3d). */
export function startShowing(item: { start: number; end: number }, start: number, hours: number): number {
  const first = Math.floor(item.start / 60);
  const last = Math.ceil(Math.max(item.end, item.start + 1) / 60);
  if (first < start) return clampStart(first, hours);
  if (last > start + hours) return clampStart(Math.min(first, last - hours), hours);
  return start;
}
