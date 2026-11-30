// The Dictionary page's rows (spec 93, #369): one row per word, its misspellings beside it, in
// the stored order. Every change names the word and misspelling it acts on by their text, not
// their place, so the page can apply it to the stored list as it is when it saves (a word learned
// while the page was open stays). None changes the entries it is given.
import type { DictionaryEntry } from '../lib/ipc';

// The matcher compares lower case without accents (ñ stays), so the page groups words the same.
export const key = (s: string) =>
  s.trim().toLowerCase().replace(/[áàéèíìóòúùü]/g, (c) => 'aaeeiioouuu'['áàéèíìóòúùü'.indexOf(c)] ?? c);

/** A word on the page, and one of its misspellings, or null for the word itself. */
export interface Target {
  word: string;
  heard: string | null;
}

const copy = (entries: DictionaryEntry[]) => entries.map((e) => ({ written: e.written, heard: [...e.heard] }));
const find = (entries: DictionaryEntry[], word: string) => entries.find((e) => key(e.written) === key(word));
const at = (entry: DictionaryEntry, heard: string) => entry.heard.findIndex((h) => key(h) === key(heard));

function join(entry: DictionaryEntry, heard: string, place = entry.heard.length) {
  if (heard && at(entry, heard) < 0) entry.heard.splice(place, 0, heard);
}

/** One row per word: entries whose words have the same `key` become one, where the first was. */
export function group(entries: DictionaryEntry[]): DictionaryEntry[] {
  const rows: DictionaryEntry[] = [];
  for (const e of entries) {
    let row = find(rows, e.written);
    if (!row) {
      row = { written: e.written, heard: [] };
      rows.push(row);
    }
    for (const h of e.heard) join(row, h);
  }
  return rows;
}

/** Adds `word`, or `heard` → `word`. A word already there keeps its row and spelling (AC-4). */
export function add(entries: DictionaryEntry[], word: string, heard: string): DictionaryEntry[] {
  const next = copy(entries);
  const row = find(next, word);
  if (row) join(row, heard);
  else next.unshift({ written: word, heard: heard ? [heard] : [] });
  return next;
}

/** Takes one misspelling out of its word; the word stays, with none left if it was the last. */
export function removeHeard(entries: DictionaryEntry[], word: string, heard: string): DictionaryEntry[] {
  const next = copy(entries);
  const row = find(next, word);
  if (row) row.heard = row.heard.filter((h) => key(h) !== key(heard));
  return next;
}

export const removeWord = (entries: DictionaryEntry[], word: string) => copy(entries).filter((e) => key(e.written) !== key(word));

/** Renames `was` in `entries` (a copy, changed in place) with its misspellings; a name another
 *  row has joins that row (only when the user edits the word itself). */
function rename(entries: DictionaryEntry[], was: DictionaryEntry, word: string): DictionaryEntry[] {
  const other = entries.find((e) => e !== was && key(e.written) === key(word));
  if (!other) {
    was.written = word;
    return entries;
  }
  for (const h of was.heard) join(other, h);
  return entries.filter((e) => e !== was);
}

/** Saves an edit of `t` as `heard` → `word` (`heard` empty for a word alone). */
export function replace(entries: DictionaryEntry[], t: Target, word: string, heard: string): DictionaryEntry[] {
  let next = copy(entries);
  const row = find(next, t.word);
  const place = row && t.heard !== null ? at(row, t.heard) : -1;
  if (!row || (t.heard !== null && place < 0)) return add(next, word, heard);
  const taken = next.some((e) => e !== row && key(e.written) === key(word));
  if (t.heard === null || key(row.written) === key(word) || (row.heard.length === 1 && !taken)) {
    // The word itself, a misspelling staying with its word (a new spelling of the word renames
    // it), or a word's only misspelling with a word no other row has: the word is renamed, the
    // misspelling keeps its place. A word is never removed here: a misspelling moved to a word
    // another row has leaves its word with none (below).
    if (place >= 0) row.heard.splice(place, 1);
    next = rename(next, row, word);
    const renamed = find(next, word) ?? row;
    if (heard) join(renamed, heard, place >= 0 && renamed === row ? place : undefined);
    return next;
  }
  // A misspelling moving to another word: it leaves this one and joins (or starts) that one.
  row.heard.splice(place, 1);
  return add(next, word, heard);
}
