// The Dictionary page's rows (spec 93, #369): one row per word, its misspellings beside it, in
// the stored order. Every change returns the new entries ({written, heard[]}) for
// `dictionary_save`; none changes the entries it is given.
import type { DictionaryEntry } from '../lib/ipc';

// The matcher compares lower case without accents (ñ stays), so the page groups words the same.
export const key = (s: string) =>
  s.trim().toLowerCase().replace(/[áàéèíìóòúùü]/g, (c) => 'aaeeiioouuu'['áàéèíìóòúùü'.indexOf(c)] ?? c);

/** A word on the page, and one of its misspellings, or -1 for the word itself. */
export interface Target {
  word: number;
  heard: number;
}

const copy = (entries: DictionaryEntry[]) => entries.map((e) => ({ written: e.written, heard: [...e.heard] }));

function join(entry: DictionaryEntry, heard: string, at = entry.heard.length) {
  if (heard && !entry.heard.some((h) => key(h) === key(heard))) entry.heard.splice(at, 0, heard);
}

/** One row per word: entries whose words have the same `key` become one, where the first was. */
export function group(entries: DictionaryEntry[]): DictionaryEntry[] {
  const rows: DictionaryEntry[] = [];
  for (const e of entries) {
    let row = rows.find((r) => key(r.written) === key(e.written));
    if (!row) {
      row = { written: e.written, heard: [] };
      rows.push(row);
    }
    for (const h of e.heard) join(row, h);
  }
  return rows;
}

/** Adds `word`, or `heard` → `word`. A word already there keeps its row and spelling (AC-4). */
export function add(entries: DictionaryEntry[], word: string, heard: string, at?: number): DictionaryEntry[] {
  const next = copy(entries);
  const row = next.find((r) => key(r.written) === key(word));
  if (row) join(row, heard, at);
  else next.unshift({ written: word, heard: heard ? [heard] : [] });
  return next;
}

/** Takes one misspelling out; the word stays, with none left if it was the last. */
export function removeHeard(entries: DictionaryEntry[], t: Target): DictionaryEntry[] {
  const next = copy(entries);
  next[t.word]?.heard.splice(t.heard, 1);
  return next;
}

export const removeWord = (entries: DictionaryEntry[], word: number) => copy(entries).filter((_, i) => i !== word);

/** Saves an edit of `t` as `heard` → `word` (`heard` empty for a word alone). */
export function replace(entries: DictionaryEntry[], t: Target, word: string, heard: string): DictionaryEntry[] {
  const was = entries[t.word];
  if (!was) return add(entries, word, heard);
  if (t.heard >= 0) {
    // A misspelling: in its place when it stays with its word, else it joins the other word.
    return add(removeHeard(entries, t), word, heard, key(was.written) === key(word) ? t.heard : undefined);
  }
  // The word itself: renamed with its misspellings; a name another row has joins that row.
  let next = copy(entries);
  const other = next.find((r, i) => i !== t.word && key(r.written) === key(word));
  if (other) {
    for (const h of was.heard) join(other, h);
    next = next.filter((_, i) => i !== t.word);
  } else {
    next[t.word] = { written: word, heard: [...was.heard] };
  }
  return heard ? add(next, word, heard) : next;
}
