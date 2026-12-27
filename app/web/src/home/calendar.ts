// Small helpers for the Calendar section (specs/232-calendar): days as `YYYY-MM-DD`, the
// range a view shows, and the key of an item on the grid. Nothing is stored by the page
// (spec 98, R-24).
import type { DayView, EventBar, EventRow, GridItem } from '../lib/ipc';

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

/** The key an item is selected by: its day and its key. A timed event over several days
 * has the same key in each of them, and each copy is a stop of its own for ↑ and ↓ (R-22a); in Week
 * an all-day one is one bar, by its first day there (#1378). */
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

// Week's strip (#1378): an all-day event is one bar over its days, in one row; the tasks take the
// free rows of their day.

/** The strip's rows. A day that hides something has "+N more" on the last one. */
export const STRIP_ROWS = 4;

/** An event or task of the strip: its days in the range, and its row, or null when hidden. */
export interface StripItem {
  sel: string;
  item: GridItem;
  first: number;
  days: number;
  row: number | null;
  /** The event goes on outside the range: the bar is cut at that edge. */
  before: boolean;
  after: boolean;
}

const untimed = (event: EventRow | null, task: GridItem['task']): GridItem => ({ event, task, start: 0, end: 0, column: 0, columns: 1, past: false });

/** Week's strip in the order ↑ and ↓ take it: day by day, what starts there from the top row down,
 *  then what the day hides, bars first. A bar hidden on one of its days is hidden on all of them.
 *  Nothing here depends on what is selected. */
export function stripOf(days: DayView[], bars: EventBar[]): StripItem[] {
  const last = STRIP_ROWS - 1;
  const covers = (bar: EventBar, at: number) => bar.first <= at && at < bar.first + bar.days;
  // Short of room: a bar past the last row, or more tasks than rows the bars leave free.
  const short = days.map((day, at) => {
    const here = bars.filter((b) => covers(b, at));
    const shown = here.filter((b) => b.row <= last).length;
    return shown < here.length || day.tasks.length > STRIP_ROWS - shown;
  });
  const hidden = (bar: EventBar) => bar.row > last || (bar.row === last && short.some((is, at) => is && covers(bar, at)));
  return days.flatMap((day, at) => {
    const taken = new Set(bars.filter((b) => covers(b, at) && !hidden(b)).map((b) => b.row));
    // "+N more" has the last row where the day hides something.
    if (short[at] || bars.some((b) => covers(b, at) && hidden(b))) taken.add(last);
    const free = Array.from({ length: STRIP_ROWS }, (_, row) => row).filter((row) => !taken.has(row));
    const starting = bars.flatMap((bar): StripItem[] => {
      const event = bar.first === at ? day.all_day.find((e) => e.key === bar.key) : undefined;
      if (!event) return [];
      const item = untimed(event, null);
      return [{ sel: selOf(day.day, item), item, first: at, days: bar.days, row: hidden(bar) ? null : bar.row, before: bar.before, after: bar.after }];
    });
    const tasks = day.tasks.map((task, n): StripItem => {
      const item = untimed(null, task);
      return { sel: selOf(day.day, item), item, first: at, days: 1, row: free[n] ?? null, before: false, after: false };
    });
    const all = [...starting, ...tasks];
    return [...all.filter((i) => i.row !== null).sort((a, b) => (a.row ?? 0) - (b.row ?? 0)), ...all.filter((i) => i.row === null)];
  });
}
