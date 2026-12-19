<script lang="ts">
  // The Dictionary page (spec 93, R-10 to R-13, R-15 to R-19), in Home only, in Wispr Flow's
  // layout (V0.1 redesign, owner, 27 November 2026). One add row, always open: type the word and
  // press Add or ↵; the "Correct a misspelling" switch turns it into misspelling → word, and Edit
  // loads a word or a misspelling into it. The whole list is saved on each change through
  // `dictionary_save`. One row per word, its misspellings beside it: what fits on one line, then
  // +N, which shows the rest (#369). A misspelling's actions are in a menu on it.
  // Learning: a Suggested block on top while fixes wait, a "learned" mark with Undo in place of
  // Remove, and the "Learn from my edits" switch at the bottom.
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { commands, type DictionaryEntry, type DictionaryView } from '../lib/ipc';
  import { Button, Menu, Switch, type MenuItem } from '../lib/ui';
  import { add, group, key, removeHeard, removeWord, replace, type Target } from './dictionary';
  import Icon from './Icon.svelte';

  let { say }: { say: (message: string) => void } = $props();

  let rows = $state<DictionaryEntry[]>([]);
  let view = $state<DictionaryView | null>(null);
  let learning = $state(true);
  let editing = $state<Target | null>(null);
  let misspelling = $state(false);
  let wrong = $state('');
  let right = $state('');
  let hint = $state('');
  let submitLabel = $state('Add');
  let search = $state('');
  let typed = $state('');
  let confirmedCommon = '';
  // Suggestions warned about once as common words (R-17): the next Add goes ahead.
  const warned = new SvelteSet<string>();
  let wrongInput = $state<HTMLInputElement>();
  let rightInput = $state<HTMLInputElement>();
  let file = $state<HTMLInputElement>();
  // Rows showing all their misspellings, by word; and how many fit on one line in the others,
  // with where +N goes.
  const opened = new SvelteSet<string>();
  let fits = $state<Record<string, { n: number; left: number }>>({});
  let menuOpen = $state(false);
  let menuAt = $state({ x: 0, y: 0, above: 0 });
  let menuFor = $state<Target | null>(null);

  const learned = $derived(view?.learned ?? []);
  const isLearned = (word: string, heard: string) =>
    learned.some((l) => key(l.written) === key(word) && key(l.heard) === key(heard));
  const q = $derived(key(search || typed));
  const shown = $derived(rows.filter((r) => !q || key(r.written + ' ' + r.heard.join(' ')).includes(q)));
  const menuItems = $derived<MenuItem[]>(
    menuFor?.heard && isLearned(menuFor.word, menuFor.heard)
      ? [{ id: 'edit', label: 'Edit' }, { id: 'undo', label: 'Undo' }]
      : [{ id: 'edit', label: 'Edit' }, { id: 'remove', label: 'Remove', danger: true }],
  );

  // What fits on one line of a row's misspellings (AC-2): the rest are hidden, not removed from
  // the layout, so each keeps its width to measure; +N sits after the last one shown. `heard` is
  // read so that a change to the misspellings measures again.
  function fit(word: string, heard: string[]) {
    void heard.length;
    return (node: HTMLElement) => {
      const measure = () => {
        const items = [...node.querySelectorAll<HTMLElement>(':scope > .dict-item')];
        const more = node.querySelector<HTMLElement>(':scope > .dict-more');
        const end = (i: number) => (items[i]?.offsetLeft ?? 0) + (items[i]?.offsetWidth ?? 0);
        let n = items.length;
        if (n && end(n - 1) > node.clientWidth) {
          const room = node.clientWidth - (more ? more.offsetWidth + parseFloat(getComputedStyle(more).marginLeft) : 0);
          n = 0;
          while (n < items.length && end(n) <= room) n++;
        }
        const left = n ? end(n - 1) : 0;
        if (fits[word]?.n !== n || fits[word]?.left !== left) fits[word] = { n, left };
      };
      untrack(measure);
      const watch = new ResizeObserver(measure);
      watch.observe(node);
      return () => watch.disconnect();
    };
  }

  async function focusField() {
    await tick();
    (misspelling ? wrongInput : rightInput)?.focus();
  }

  function open(t: Target | null) {
    editing = t;
    confirmedCommon = '';
    const heard = t?.heard ?? '';
    misspelling = !!heard;
    wrong = heard;
    right = t?.word ?? '';
    hint = '';
    typed = '';
    submitLabel = t ? 'Save' : 'Add';
    focusField();
  }
  const close = () => open(null);

  function show(v: DictionaryView) {
    view = v;
    learning = v.learning !== false;
    rows = group(v.entries);
    if (v.error) say(v.error);
  }

  // Each change is applied to the list as it is stored now, not as the page last showed it, so
  // a word learned or fixed from History while the page is open is never saved away; and the
  // changes run one after another, so a quick second one starts from the first one's result.
  // Suggestions and imports wait in the same line. The store refuses a save when its list is no
  // longer the one read (#373), as when learning saves in between; the change is then applied
  // again to a fresh read.
  let pending: Promise<boolean> = Promise.resolve(true);
  function inTurn(step: () => Promise<DictionaryView>) {
    pending = pending.then(async () => {
      try {
        show(await step());
        say('');
        return true;
      } catch (e) {
        say(e instanceof Error ? e.message : String(e));
        return false;
      }
    });
    return pending;
  }
  const save = (change: (entries: DictionaryEntry[]) => DictionaryEntry[]) =>
    inTurn(async () => {
      let stored: DictionaryView | undefined;
      for (let tries = 0; tries < 3; tries++) {
        stored = await commands.dictionaryView();
        if (stored.error) throw new Error(stored.error);
        const saved = await commands.dictionarySave(stored.entries, change(group(stored.entries)));
        if (saved) return saved;
      }
      // The rows show the store as last read, without the change.
      if (stored) show(stored);
      throw new Error('The dictionary changed meanwhile. Try again.');
    });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const word = right.trim();
    const heard = misspelling ? wrong.trim() : '';
    if (misspelling && !heard) return wrongInput?.focus();
    if (!word) return rightInput?.focus();
    if (heard.includes(',')) {
      hint = 'One misspelling at a time: add each on its own.';
      return;
    }
    // R-17: a common misspelling would be replaced everywhere, so it needs a second press.
    if (heard && confirmedCommon !== key(heard) && (await commands.dictionaryIsCommon(heard))) {
      confirmedCommon = key(heard);
      hint = `“${heard}” is a common word. HyperMe will replace it everywhere.`;
      submitLabel = 'Add anyway';
      return;
    }
    // AC-4: a misspelling of a word already listed joins that word's row.
    const t = editing;
    // A new edit opened while this one saved stays open.
    if ((await save((entries) => (t ? replace(entries, t, word, heard) : add(entries, word, heard)))) && editing === t) close();
  }

  // Removing a misspelling keeps its word. R-18, R-19: undoing a learned one removes it, and it is
  // never learned again; undoing the last learned misspelling of a learned word removes the word.
  function removeMisspelling(word: string, heard: string) {
    const undo = isLearned(word, heard) && isLearned(word, '');
    save((entries) => {
      const next = removeHeard(entries, word, heard);
      const left = next.find((e) => key(e.written) === key(word));
      return undo && left && !left.heard.length ? removeWord(next, word) : next;
    });
  }

  function showMenu(e: MouseEvent, t: Target) {
    const at = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menuFor = t;
    menuAt = { x: at.left, y: at.bottom + 4, above: at.top };
    menuOpen = true;
  }

  function picked(id: string) {
    if (!menuFor) return;
    if (id === 'edit') open(menuFor);
    else if (menuFor.heard) removeMisspelling(menuFor.word, menuFor.heard);
  }

  async function suggestion(s: DictionaryView['suggestions'][number], add: boolean) {
    const id = key(s.written) + '|' + key(s.heard);
    if (add && !warned.has(id) && (await commands.dictionaryIsCommon(s.heard))) {
      warned.add(id);
      say(`“${s.heard}” is a common word. HyperMe will replace it everywhere.`);
      return;
    }
    inTurn(() => commands.dictionarySuggestion(s.written, s.heard, add));
  }

  async function setLearning(on: boolean) {
    try {
      learning = await commands.dictionaryLearning(on);
      say('');
    } catch (e) {
      say(String(e));
    }
  }

  async function importFile() {
    const chosen = file?.files?.[0];
    if (file) file.value = '';
    if (!chosen) return;
    const text = await chosen.text();
    inTurn(() => commands.dictionaryImport(chosen.name, text));
  }

  async function exportAs(format: 'csv' | 'text') {
    try {
      await commands.dictionaryExport(format);
      say('');
    } catch (e) {
      say(String(e));
    }
  }

  commands
    .dictionaryView()
    .then(show)
    .catch((e) => say(String(e)));
</script>

<div id="dict-root" class="dict">
  {#if view?.suggestions.length}
    <div class="dict-suggested">
      {#each view.suggestions as s (s.written + '|' + s.heard)}
        <div class="dict-suggestion">
          <div class="dict-what">
            You fixed <span class="dict-wrong-word">{s.heard}</span> to <span class="dict-word">{s.written}</span>
            {s.seen > 1 ? s.seen + ' times' : 'once'}{s.app ? ' in ' + s.app : ''}. Add it?
          </div>
          <span class="dict-actions">
            <button class="main" onclick={() => suggestion(s, true)}>{warned.has(key(s.written) + '|' + key(s.heard)) ? 'Add anyway' : 'Add'}</button>
            <button onclick={() => suggestion(s, false)}>Not now</button>
          </span>
        </div>
      {/each}
    </div>
  {/if}

  <!-- Esc anywhere in the add row leaves an edit. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <form class="dict-sheet" class:editing={!!editing} onsubmit={submit} onkeydown={(e) => e.key === 'Escape' && close()}>
    <div class="dict-fields">
      <input
        class="dict-wrong"
        class:hidden={!misspelling}
        bind:this={wrongInput}
        bind:value={wrong}
        type="text"
        maxlength="60"
        placeholder="Misspelling, as it comes out"
        aria-label="Misspelling"
        oninput={() => {
          if (confirmedCommon) {
            confirmedCommon = '';
            hint = '';
            submitLabel = editing ? 'Save' : 'Add';
          }
        }}
      />
      <span class="dict-arrow" class:hidden={!misspelling}>→</span>
      <!-- The list narrows as the word is typed, so a word already there shows before it is added. -->
      <input
        class="dict-right"
        bind:this={rightInput}
        bind:value={right}
        type="text"
        maxlength="60"
        placeholder={misspelling ? 'Correct spelling' : 'Word, as it should be written'}
        aria-label={misspelling ? 'Correct spelling' : 'Word'}
        oninput={() => {
          if (!editing && !misspelling) typed = right;
        }}
      />
      <button type="button" class:hidden={!editing} onclick={close}>Cancel</button>
      <button type="submit" class="main">{submitLabel}</button>
    </div>
    <label class="dict-switch"><Switch bind:checked={misspelling} onchange={focusField} /><span>Correct a misspelling</span></label>
    <p class="dict-hint">{hint}</p>
  </form>

  <input class="dict-search" bind:value={search} type="search" placeholder="Search your words" aria-label="Search your words" />

  {#if rows.length}
    <div class="dict-row dict-head"><span>Word</span><span>Often heard as</span><span></span></div>
  {/if}
  <div class="dict-rows">
    {#each shown as r (key(r.written))}
      {@const k = key(r.written)}
      {@const all = opened.has(k)}
      {@const n = all ? r.heard.length : (fits[k]?.n ?? r.heard.length)}
      <div class="dict-row" class:open={all}>
        <div class="dict-what">
          <span class="dict-word">{r.written}</span>
          {#if isLearned(r.written, '')}<span class="dict-learned">learned</span>{/if}
        </div>
        {#if !r.heard.length}
          <span class="dict-heard">—</span>
        {:else}
          <div class="dict-heard" class:all {@attach all ? undefined : fit(k, [...r.heard])}>
            {#each r.heard as h, j (j)}
              <span class="dict-item" class:cut={j >= n}>
                <Button
                  variant="borderless"
                  size="small"
                  aria-haspopup="menu"
                  aria-expanded={menuOpen && menuFor?.word === r.written && menuFor.heard === h}
                  onclick={(e) => showMenu(e, { word: r.written, heard: h })}>{h}</Button
                >
                {#if isLearned(r.written, h)}<span class="dict-learned">learned</span>{/if}
              </span>
            {/each}
            {#if all}
              <span class="dict-more">
                <Button variant="borderless" size="small" aria-expanded="true" aria-label="Less for {r.written}" onclick={() => opened.delete(k)}>Less</Button>
              </span>
            {:else}
              <span class="dict-more" class:cut={n >= r.heard.length} style:left="{fits[k]?.left ?? 0}px">
                <Button variant="borderless" size="small" aria-expanded="false" aria-label="+{r.heard.length - n} more misspellings of {r.written}" onclick={() => opened.add(k)}>+{r.heard.length - n}</Button>
              </span>
            {/if}
          </div>
        {/if}
        <span class="dict-actions">
          <Button variant="borderless" size="small" title="Edit" aria-label="Edit {r.written}" onclick={() => open({ word: r.written, heard: null })}><Icon name="pencil" size={13} stroke={1.5} /></Button>
          {#if !r.heard.length && isLearned(r.written, '')}
            <Button variant="borderless" size="small" aria-label="Undo {r.written}" onclick={() => save((entries) => removeWord(entries, r.written))}>Undo</Button>
          {:else}
            <Button variant="borderless" size="small" title="Remove" aria-label="Remove {r.written}" onclick={() => save((entries) => removeWord(entries, r.written))}><Icon name="trash" size={13} stroke={1.5} /></Button>
          {/if}
        </span>
      </div>
    {/each}
  </div>
  <Menu items={menuItems} bind:open={menuOpen} x={menuAt.x} y={menuAt.y} above={menuAt.above} label="Misspelling" onpick={picked} />
  {#if view && !rows.length}
    <p class="dict-empty">No words yet. Add names, products and jargon, or fix a word from a dictation on Home.</p>
  {/if}

  <!-- R-16: on by default; what it reads stays on the Mac (R-21). -->
  <label class="dict-switch dict-learn"><Switch bind:checked={learning} onchange={(e) => setLearning(e.currentTarget.checked)} /><span>Learn from my edits</span></label>
  <p class="dict-note">After a dictation, HyperMe notices when you fix a word. What it reads stays on your Mac.</p>

  <div class="dict-foot">
    <small class="dict-where">{view ? 'Saved on this Mac in ' + view.path : ''}</small>
    <span class="dict-tools">
      <button onclick={() => file?.click()}>Import…</button>
      <button class="dict-link" onclick={() => exportAs('csv')}>Export CSV</button>
      <button class="dict-link" onclick={() => exportAs('text')}>Export text</button>
    </span>
    <input bind:this={file} type="file" accept=".txt,.csv,text/plain,text/csv" hidden onchange={importFile} />
  </div>
</div>

<style>
  .dict .hidden { display: none !important; }
  .dict button { padding: var(--space-1) var(--space-3); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: transparent; color: inherit; font: inherit; cursor: default; }
  .dict button:hover { border-color: var(--color-accent); }
  .dict button.main { background: var(--color-accent); color: var(--color-on-accent); border-color: var(--color-accent); font-weight: 600; }
  .dict-sheet { border: 1px solid var(--color-separator); border-radius: var(--radius-sheet); padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-3); margin-top: var(--space-1); }
  .dict-sheet.editing { border-color: var(--color-accent); }
  .dict-switch { display: inline-flex; align-items: center; gap: var(--space-2); width: fit-content; color: var(--color-label-secondary); }
  .dict-fields { display: flex; align-items: center; gap: var(--space-2); }
  .dict-fields input { flex: 1; min-width: 0; padding: var(--space-2) var(--space-3); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: transparent; color: inherit; font: inherit; outline: none; }
  .dict-fields input:focus { border-color: var(--color-accent); }
  .dict-arrow { color: var(--color-label-secondary); }
  .dict-hint { margin: 0; color: var(--color-orange-text); font-size: var(--text-callout); }
  .dict-hint:empty { display: none; }
  .dict-search { width: 100%; margin: var(--space-4) 0 var(--space-2); padding: var(--space-2) var(--space-3); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: transparent; color: inherit; font: inherit; outline: none; }
  .dict-search:focus { border-color: var(--color-accent); }
  .dict-row { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 2fr) 72px; gap: var(--space-3); align-items: center; min-height: 42px; padding: 0 var(--space-3); border-bottom: 1px solid var(--color-separator); }
  .dict-row:hover { background: var(--color-hover); }
  .dict-head, .dict-head:hover { min-height: 30px; background: none; font-size: var(--text-subheadline); font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--color-label-secondary); }
  .dict-what { display: flex; align-items: center; gap: var(--space-2); min-width: 0; }
  .dict-word { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dict-heard { color: var(--color-label-secondary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* — lines up with the misspellings' text, inside their buttons. */
  span.dict-heard { padding-left: var(--control-padding-x); }
  div.dict-heard { position: relative; display: flex; align-items: center; }
  div.dict-heard.all { flex-wrap: wrap; overflow: visible; white-space: normal; padding: var(--space-2) 0; }
  .dict-row.open { align-items: start; }
  .dict-row.open .dict-what, .dict-row.open .dict-actions { min-height: 42px; }
  .dict-item { display: inline-flex; align-items: center; gap: var(--space-1); flex-shrink: 0; }
  .dict-item + .dict-item::before { content: '·'; color: var(--color-label-tertiary); }
  .dict-item.cut, .dict-more.cut { visibility: hidden; }
  div.dict-heard:not(.all) .dict-more { position: absolute; top: 50%; transform: translateY(-50%); margin-left: var(--space-1); }
  .dict-wrong-word { color: var(--color-label-secondary); text-decoration: line-through; }
  /* Shown on hover, and to the keyboard: hidden buttons could not take focus. */
  .dict-actions { display: flex; align-items: center; gap: var(--space-1); justify-content: flex-end; opacity: 0; }
  .dict-row:hover .dict-actions, .dict-row:focus-within .dict-actions { opacity: 1; }
  .dict-empty { color: var(--color-label-secondary); padding: var(--space-3) var(--space-3); }
  .dict-suggested { display: flex; flex-direction: column; gap: var(--space-2); margin-bottom: var(--space-3); }
  .dict-suggestion { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) var(--space-4); border-radius: var(--radius-sheet); background: var(--color-accent-soft); }
  .dict-suggestion .dict-what { flex: 1; flex-wrap: wrap; gap: var(--space-1); }
  .dict-suggestion .dict-actions { opacity: 1; }
  .dict-learned { color: var(--color-accent-text); background: var(--color-accent-soft); font-size: var(--text-subheadline); border-radius: var(--radius-capsule); padding: 0 var(--space-2); font-weight: 500; }
  .dict-learn { margin-top: var(--space-5); }
  .dict-note { margin: var(--space-1) 0 0 var(--space-8); color: var(--color-label-secondary); font-size: var(--text-callout); }
  .dict-foot { display: flex; justify-content: space-between; align-items: center; gap: var(--space-3); margin-top: var(--space-5); color: var(--color-label-secondary); }
  .dict-where { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dict-tools { display: flex; gap: var(--space-2); flex-shrink: 0; }
  .dict .dict-link { border: 0; color: var(--color-label-secondary); padding: var(--space-1) var(--space-2); }
  .dict .dict-link:hover { color: inherit; }
</style>
