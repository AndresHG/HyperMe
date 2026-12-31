<script lang="ts">
  // History (R-10 to R-19): every dictation, newest first, in pages as you scroll; search with
  // the matches marked; the keys and the ⌘K menu for the selected row. While history is off it
  // lists only the dictations still waiting for a retry.
  import { onDestroy, tick } from 'svelte';
  import { commands, on, type HomeInfo, type Item } from '../lib/ipc';
  import { Button, Menu, Sheet, type MenuItem } from '../lib/ui';
  import { queryWords } from '../lib/format';
  import HistoryDetails from './HistoryDetails.svelte';
  import HistoryList from './HistoryList.svelte';
  import Icon from './Icon.svelte';
  import { changed, closeWindow, draft } from './draft.svelte';
  import { HELD, player, stop as stopAudio } from './player.svelte';
  import { forget, say, stateOf } from './rows.svelte';
  import { closeSettings, openSettings, sheet } from './settings.svelte';

  const PAGE = 50;

  // `at`: the dictation to select and scroll to once it is listed (`#history/41`, spec 1049 R-12).
  let { info, scroller, at = null }: { info: HomeInfo; scroller: HTMLElement; at?: number | null } = $props();
  // Read once: the page is drawn afresh for each `#history/<id>` (Home's `openAt`).
  // svelte-ignore state_referenced_locally
  let seek = at;

  let items = $state<Item[]>([]);
  let query = $state('');
  let words = $state<string[]>([]);
  let more = $state('');
  let selected = $state<number | null>(null);
  let list = $state<HistoryList>();
  let search = $state<HTMLInputElement>();
  let menu = $state({ open: false, x: 0, y: 0 });
  // The dictation whose details sheet is open.
  let details = $state<number | null>(null);
  // Spec 267, R-6: the dictation waiting for the one-time agreement to keep ground truth.
  let agreeFor = $state<number | null>(null);
  let keepButton = $state<HTMLButtonElement>();
  $effect(() => {
    if (agreeFor !== null) keepButton?.focus();
  });
  // Spec 267, AC-12 (owner, 7 December 2026): an empty correction asks "Save as no text?" first.
  let noTextFor = $state<number | null>(null);
  let noTextButton = $state<HTMLButtonElement>();
  $effect(() => {
    if (noTextFor !== null) noTextButton?.focus();
  });
  // #370, AC-4: closing the details with an edited correction asks first.
  let keepEditingButton = $state<HTMLButtonElement>();
  // #375, AC-2: Save is the quit question's default button.
  let saveQuitButton = $state<HTMLButtonElement>();
  let detailsView = $state<HistoryDetails>();
  $effect(() => {
    if (asking === 'quit') saveQuitButton?.focus();
    else if (asking !== null) keepEditingButton?.focus();
  });
  // A correction kept while History was away opens again on its dictation (#370).
  let kept = $state<Item | null>(null);
  // #375: the kept dictation could not be read. Not a deletion: the correction stays, and a
  // waiting quit still asks, without the details behind it.
  let readFailed = $state(false);
  const opening = draft.id;
  if (opening !== null) {
    details = opening;
    // A dictation deleted meanwhile takes its correction with it: nothing is left open (a waiting
    // quit then ends at once, draft.svelte.ts).
    const gone = () => {
      if (itemOf(opening)) return;
      if (stateOf(opening).mode?.kind === 'correct') stateOf(opening).mode = null;
      if (draft.id === opening) draft.id = null;
      if (details === opening) details = null;
      draft.closing = false;
    };
    commands
      .homeItem(opening)
      .then((item) => (item ? (kept = item) : gone()))
      .catch(() => (readFailed = true));
  }
  let before: [number, number] | null = null;
  let done = false;
  let loading = false;
  let token = 0;

  const itemOf = (id: number) => items.find((i) => i.id === id);
  const has = (id: number, action: string) => (itemOf(id)?.actions ?? []).some((a) => a.id === action);
  const selectedItem = $derived(selected === null ? undefined : itemOf(selected));
  const detailsItem = $derived(details === null ? undefined : (itemOf(details) ?? (kept?.id === details ? kept : undefined)));
  // Copy is on the row itself, so the ⋯ menu leaves it out (⌘C still copies).
  const menuItems = $derived<MenuItem[]>(
    (selectedItem?.actions ?? []).filter((a) => a.id !== 'copy').map((a) => ({ id: a.id, label: a.label, key: a.key, danger: a.id === 'delete' })),
  );

  function reset() {
    before = null;
    done = false;
    token += 1;
    selected = null;
    words = queryWords(query);
    items = [];
    more = '';
    loadMore();
  }

  /** Lists the page read from `before` on after the rows there are. */
  async function add(page: Item[]) {
    items = [...items, ...page];
    const last = page[page.length - 1];
    if (last) before = [last.started_ms, last.id];
    done = page.length < PAGE;
    if (items.length === 0) {
      more = !info.history ? 'No dictation is waiting for a retry.' : query.trim() ? 'Nothing matches.' : 'No dictations yet.';
    } else {
      more = done ? '' : 'Scroll for more';
    }
    // Spec 1049 R-12: the dictation asked for, selected and scrolled to once its page is in.
    if (seek !== null && itemOf(seek)) {
      const id = seek;
      seek = null;
      await tick();
      select(id);
    }
  }

  async function loadMore() {
    if (loading || done) return;
    loading = true;
    const mine = token;
    try {
      const page = !info.history
        ? await commands.homeFailed(before, PAGE)
        : query.trim()
          ? await commands.homeSearch(query, before, PAGE)
          : await commands.homePage(before, PAGE);
      if (mine !== token) return;
      await add(page);
    } catch (error) {
      if (mine === token) more = String(error);
    } finally {
      loading = false;
      // The list was started again during this read, which kept it from reading: its first page is
      // still to come (#1455).
      if (mine !== token && before === null) loadMore();
    }
  }

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function searched() {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(reset, 120);
  }

  // ---- Selection and actions (R-13 to R-18) ----
  async function select(id: number | null, scroll = true) {
    if (selected === id) return;
    menu.open = false;
    if (selected !== null) stateOf(selected).mode = null;
    selected = id;
    if (id === null) return;
    if (scroll) list?.reveal(id);
    await tick();
    list?.row(id)?.focus();
  }

  function move(step: number) {
    if (items.length === 0) return;
    const at = selected === null ? -1 : items.findIndex((i) => i.id === selected);
    const next = at === -1 ? (step > 0 ? 0 : items.length - 1) : Math.max(0, Math.min(items.length - 1, at + step));
    const item = items[next];
    if (item) select(item.id);
    if (step > 0 && next >= items.length - 5) loadMore();
  }

  function openMenu() {
    if (selected === null || !selectedItem) return;
    const box = list?.row(selected)?.box() ?? { right: window.innerWidth - 40, top: 100 };
    const n = selectedItem.actions.length;
    menu = { open: true, x: Math.max(12, box.right - 220), y: Math.min(window.innerHeight - 40 * n - 12, box.top + 30) };
  }

  async function run(id: number, action: string) {
    if (!has(id, action)) return;
    const state = stateOf(id);
    // A step that happens on the row closes the details sheet first; Correct happens in it.
    if (details !== null && ['fix', 'delete'].includes(action)) {
      details = null;
      await select(id);
    }
    try {
      if (action === 'details') details = id;
      if (action === 'undo-edit') {
        await commands.homeUndoEdit(id);
        const item = await commands.homeItem(id);
        if (item) replace(item);
        say(id, 'Back to what was heard. Press ↵ to paste it again');
      }
      if (action === 'save-audio') {
        if (await commands.homeSaveAudio(id)) say(id, 'Audio saved');
      }
      if (action === 'copy') {
        await commands.homeCopy(id);
        say(id, 'Copied');
      }
      // Spec 151, R-28: the selection a voice edit replaced.
      if (action === 'copy-original') {
        await commands.homeCopyOriginal(id);
        say(id, 'Original copied');
      }
      if (action === 'paste') {
        const outcome = await commands.homePaste(id);
        say(id, outcome.pasted ? 'Pasted' : outcome.notice);
      }
      if (action === 'retry') {
        await commands.homeRetry(id);
        state.working = true;
      }
      if (action === 'fix') {
        state.mode = { kind: 'fix-select' };
        offerFix(id);
      }
      // #370: Correct edits the text in the details sheet, beside the audio bar.
      if (action === 'correct') {
        const text = itemOf(id)?.text ?? '';
        state.mode = { kind: 'correct', text, from: text };
        say(id, null);
        draft.id = id;
        details = id;
      }
      if (action === 'delete-sample') {
        await commands.homeDeleteSample(id);
        const item = await commands.homeItem(id);
        if (item) replace(item);
        say(id, 'Removed from ground truth');
      }
      if (action === 'delete') state.mode = { kind: 'confirm-delete' };
    } catch (error) {
      say(id, String(error), true);
    }
  }

  async function confirmDelete(id: number) {
    try {
      await commands.homeDelete(id);
      const at = items.findIndex((i) => i.id === id);
      const next = items[at + 1] ?? items[at - 1] ?? null;
      selected = null;
      forget(id);
      stopAudio();
      items = items.filter((i) => i.id !== id);
      // A delete fires no scroll: the next page comes before the rows left stop filling the window.
      if (items.length < PAGE) loadMore();
      if (next) select(next.id);
    } catch (error) {
      stateOf(id).mode = null;
      say(id, String(error), true);
    }
  }

  function replace(item: Item) {
    items = items.map((i) => (i.id === item.id ? item : i));
  }

  // Fix a word (R-17): a selection inside the selected row's text starts it, once asked for.
  function offerFix(id: number) {
    const item = itemOf(id);
    const state = stateOf(id);
    if (!info.dictionary || !item || !has(id, 'fix')) return;
    if (!state.mode || (state.mode.kind !== 'fix-select' && state.mode.kind !== 'fix-type')) return;
    const chosen = String(window.getSelection() || '').trim();
    if (!chosen || !(item.text || '').includes(chosen)) return;
    state.mode = { kind: 'fix-type', heard: chosen, wanted: '' };
  }

  async function sendFix(id: number, confirmed: boolean) {
    const state = stateOf(id);
    const mode = state.mode;
    if (!mode || (mode.kind !== 'fix-type' && mode.kind !== 'fix-confirm')) return;
    try {
      const outcome = await commands.homeFixWord(id, mode.heard, mode.wanted, confirmed);
      if (outcome.outcome === 'needs_confirm') {
        state.mode = { kind: 'fix-confirm', heard: mode.heard, wanted: mode.wanted };
        return;
      }
      state.mode = null;
      const item = await commands.homeItem(id);
      if (item) replace(item);
      say(id, 'Fixed. Press ↵ to paste it again');
    } catch (error) {
      state.mode = null;
      say(id, String(error), true);
    }
  }

  // Correct (spec 267, R-4 to R-7): the whole text as it should have been, kept with the audio as
  // ground truth for benchmarks. The first save explains what is kept, once, in a modal (R-6).
  // An empty box asks first (AC-12); `noText` is its yes. An agreed send already passed it.
  async function sendCorrect(id: number, agreed: boolean, noText = false) {
    const state = stateOf(id);
    const mode = state.mode;
    agreeFor = null;
    noTextFor = null;
    if (mode?.kind !== 'correct' || draft.saving) return;
    if (!agreed && !noText && mode.text.trim() === '') {
      noTextFor = id;
      return;
    }
    draft.saving = true;
    try {
      const outcome = await commands.homeCorrect(id, mode.text, agreed);
      if (outcome.outcome === 'needs_agreement') {
        agreeFor = id;
        return;
      }
      // #375, AC-3: saved from the quit question, HyperMe now quits.
      // A quit that came again during this save ends here too, once.
      if (quitAfterSave) {
        draft.quitting = null;
        void commands.homeQuit();
      }
      quitAfterSave = false;
      state.mode = null;
      draft.id = null;
      details = null;
      stopAudio();
      const item = await commands.homeItem(id);
      if (item) replace(item);
      // An empty correction: only background voices were heard (owner, 30 November 2026).
      say(
        id,
        outcome.text === ''
          ? 'Saved as ground truth: nothing should have been typed'
          : outcome.changed
            ? 'Saved as ground truth. Press ↵ to paste it again'
            : 'Saved as ground truth',
      );
      await select(id);
      list?.row(id)?.focus();
    } catch (error) {
      quitAfterSave = false;
      // home_correct says what the user can act on, or a plain message with the detail in the
      // log (spec 267, GT-5: the page never says "sample").
      say(id, String(error), true);
    } finally {
      draft.saving = false;
    }
  }

  // #370: a changed correction is only ever dropped by Discard or replaced by a save. Every way
  // out of it comes here: Cancel and Esc in the editor end the edit and keep the sheet; Done, Esc
  // and a click outside close the sheet; closing the window closes it. Unchanged, it just goes;
  // changed, it asks first, and Discard then does what was asked.
  // #375: quitting HyperMe asks too, with Save beside Discard.
  type Exit = 'edit' | 'sheet' | 'window' | 'quit';
  let asking = $state<Exit | null>(null);
  // Save in the quit question: the save, with its own questions, ends in the quit; a cancel or a
  // failure on the way keeps HyperMe running (AC-3).
  let quitAfterSave = false;
  // The question's words: a restart (Settings' Restart, an installed update) or a quit (AC-7).
  let restarting = $state(false);

  function leave(exit: Exit) {
    if (asking !== null || agreeFor !== null || noTextFor !== null) return;
    if (exit !== 'window' && details === null) return;
    if (changed()) {
      asking = exit;
      return;
    }
    finish(exit);
  }

  async function finish(exit: Exit) {
    if (draft.id !== null && stateOf(draft.id).mode?.kind === 'correct') stateOf(draft.id).mode = null;
    draft.id = null;
    if (exit === 'window') return closeWindow();
    if (exit === 'quit') return void commands.homeQuit();
    if (exit === 'edit') {
      await tick();
      detailsView?.focusAfterEdit();
      return;
    }
    // A correction never outlives its sheet.
    if (details !== null && stateOf(details).mode?.kind === 'correct') stateOf(details).mode = null;
    details = null;
    stopAudio();
  }

  async function keepEditing() {
    asking = null;
    draft.closing = false;
    draft.quitting = null;
    quitAfterSave = false;
    await tick();
    detailsView?.focusEditor();
  }

  function discard() {
    // A close of the window that came while this question was open is honoured too.
    const exit = asking === 'quit' ? 'quit' : draft.closing ? 'window' : asking;
    asking = null;
    draft.closing = false;
    draft.quitting = null;
    if (exit) finish(exit);
  }

  function saveAndQuit() {
    asking = null;
    // A save (⌘↵) already on its way, even from History before it closed: the quit keeps waiting,
    // and ends when that save lands (draft.svelte.ts) or asks again if it fails (AC-3, AC-10).
    if (draft.saving) return;
    draft.quitting = null;
    // A save (⌘↵) that finished meanwhile left nothing to save: HyperMe ends now.
    if (!changed() || draft.id === null) return void commands.homeQuit();
    quitAfterSave = true;
    sendCorrect(draft.id, false);
  }

  // Quit with a changed correction (draft.svelte.ts, #375, AC-2): its question replaces any other.
  // From another section it waits for the details to show, so it opens on top of them.
  $effect(() => {
    // A quit that ended with nothing to save (draft.svelte.ts) takes its question with it.
    if (!draft.quitting) {
      if (asking === 'quit') asking = null;
      return;
    }
    // A second quit or restart while the question is open: the words follow what Rust will do.
    restarting = draft.quitting === 'restart';
    // A save on its way asks nothing: it ends the quit when it lands, and only a failed save asks
    // (AC-3, AC-10). The question never reopens over a Save already pressed.
    if (draft.saving || asking === 'quit') return;
    if (detailsItem === undefined && !(readFailed && draft.id === opening)) return;
    agreeFor = null;
    noTextFor = null;
    closeSettings();
    asking = 'quit';
  });

  // The window asked to close with a changed correction (draft.svelte.ts): ask here, on top. The
  // one-time agreement steps aside (nothing written, as Not now) and Settings closes, so the
  // question is the only one showing. From another section it waits for the details to show, so
  // it opens, and is drawn, over them (#374, AC-2).
  $effect(() => {
    if (!draft.closing || details === null || asking !== null) return;
    if (detailsItem === undefined && !(readFailed && draft.id === opening)) return;
    agreeFor = null;
    noTextFor = null;
    closeSettings();
    asking = 'window';
  });

  // ---- Keys (R-13) ----
  function onkeydown(e: KeyboardEvent) {
    // A modal has its own keys: Esc closes it, ↵ presses its focused button. Settings is one
    // too: ↵ on its Close button once pasted the selected dictation (#662).
    if (agreeFor !== null || details !== null || sheet.open) return;
    keys(e);
    typeToSearch(e);
  }

  function keys(e: KeyboardEvent) {
    const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement;
    const inSearch = e.target === search;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (typing && !inSearch) return;
      e.preventDefault();
      if (typing) (e.target as HTMLInputElement).blur();
      move(e.key === 'ArrowDown' ? 1 : -1);
      return;
    }
    if (selected === null || (typing && !inSearch)) return;
    const id = selected;
    const mode = stateOf(id).mode;
    if (e.key === 'Escape') {
      e.preventDefault();
      if (mode) stateOf(id).mode = null;
      else select(null);
      return;
    }
    if (e.key === ' ' && !typing && !mode) {
      e.preventDefault();
      run(id, 'details');
      return;
    }
    if (e.key === 'Enter' && !typing) {
      e.preventDefault();
      if (mode?.kind === 'confirm-delete') confirmDelete(id);
      else if (mode?.kind === 'fix-confirm') sendFix(id, true);
      else if (!mode) run(id, 'paste');
      return;
    }
    if (!e.metaKey || e.altKey || e.ctrlKey || typing) return;
    if (e.key === 'c' && String(window.getSelection() || '') === '') {
      e.preventDefault();
      run(id, 'copy');
    } else if (e.key === 'r') {
      e.preventDefault();
      run(id, 'retry');
    } else if (e.key === 'f') {
      e.preventDefault();
      run(id, 'fix');
    } else if (e.key === 'e') {
      e.preventDefault();
      run(id, 'correct');
    } else if (e.key === 's') {
      e.preventDefault();
      run(id, 'save-audio');
    } else if (e.key === 'Backspace') {
      e.preventDefault();
      run(id, 'delete');
    } else if (e.key === 'k') {
      e.preventDefault();
      openMenu();
    }
  }

  // Typing anywhere in History goes to the search field. It is not focused on entry: a focused
  // field kept about 20 MB of graphics memory alive (AC-2).
  function typeToSearch(e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.key.length !== 1 || !info.history) return;
    if (selected !== null && stateOf(selected).mode) return;
    search?.focus();
  }

  // Pages load as the end of the list comes near, checked at most once a frame (#1191).
  $effect(() => {
    let frame = 0;
    const onScroll = () => {
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (scroller.scrollTop + scroller.clientHeight > scroller.scrollHeight - 600) loadMore();
      });
    };
    scroller.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      cancelAnimationFrame(frame);
      scroller.removeEventListener('scroll', onScroll);
    };
  });

  // A dictation made while Home is open goes on top of the list (AC-15).
  async function showNew() {
    const mine = token;
    const had = items.length > 0;
    try {
      const page = info.history ? await commands.homePage(null, PAGE) : await commands.homeFailed(null, PAGE);
      if (query.trim()) return;
      if (items.length === 0) {
        // Nothing is listed: this is the first page (#1347). It is newer than one still being
        // read, whose answer is then dropped, unless it is empty itself; a list started again
        // since has its own.
        if (mine !== token) return;
        // The last row was deleted during the read, which may still have it: read again.
        if (had) return await showNew();
        if (page.length) token += 1;
        await add(page);
        return;
      }
      const newest = items[0]?.started_ms ?? -Infinity;
      const fresh = page.filter((i) => !itemOf(i.id) && i.started_ms >= newest);
      if (fresh.length) items = [...fresh, ...items];
    } catch {
      // The next open shows them.
    }
  }

  // A retry that ends brings the item's new text (R-16); its row state follows in Home.
  const stops = [
    on('home://changed', () => showNew()),
    on('home://retry', async ({ id, state }) => {
      if (state !== 'done') return;
      const item = await commands.homeItem(id);
      if (item) replace(item);
    }),
  ];
  onDestroy(() => {
    // Leaving History (⌘1, a link, Rust opening another section) keeps a changed correction for
    // when History opens again; an unchanged one ends here, so its row is not left in a step.
    if (!changed() && draft.id !== null) {
      if (stateOf(draft.id).mode?.kind === 'correct') stateOf(draft.id).mode = null;
      draft.id = null;
    }
    clearTimeout(searchTimer);
    stopAudio();
    stops.forEach((s) => s.then((off) => off()));
  });

  reset();
</script>

<svelte:window {onkeydown} />

<section id="page-history" aria-labelledby="history-title">
  <header>
    <div>
      <h1 id="history-title">History</h1>
      <p class="lead">Everything you dictated, newest first.</p>
    </div>
    {#if info.history}
      <label class="search" id="search-box">
        <Icon name="search" size={14} stroke={1.5} />
        <input
          id="search"
          bind:this={search}
          bind:value={query}
          oninput={searched}
          type="search"
          placeholder="Search dictations"
          aria-label="Search dictations"
          autocomplete="off"
        />
      </label>
    {/if}
  </header>
  {#if !info.history}
    <div class="off" id="off">
      History is off · <a href="#privacy" id="off-link" onclick={(e) => (e.preventDefault(), openSettings('privacy'))}>Settings → Privacy</a>. Only
      dictations waiting for a retry are listed.
    </div>
  {/if}
  {#if player.held}<p class="held" id="held" role="status">{HELD}</p>{/if}
  <HistoryList
    bind:this={list}
    {items}
    {words}
    {selected}
    {scroller}
    onselect={(id) => select(id, false)}
    ondetails={(id) => run(id, 'details')}
    onrun={run}
    onmenu={openMenu}
    onfixtext={offerFix}
    onsendfix={(id) => sendFix(id, false)}
  />
  <div class="more" id="more">{more}</div>
</section>

<Sheet bind:open={() => detailsItem !== undefined, (open) => !open && leave('sheet')} label="Dictation details" size="medium">
  {#if detailsItem}
    <HistoryDetails
      bind:this={detailsView}
      item={detailsItem}
      onrun={(action) => details !== null && run(details, action)}
      onclose={() => leave('sheet')}
      oncancel={() => leave('edit')}
      onsave={() => details !== null && sendCorrect(details, false)}
    />
  {/if}
</Sheet>

<Sheet bind:open={() => agreeFor !== null, (open) => !open && ((agreeFor = null), keepEditing())} label="Keep ground truth" size="alert">
  <div class="agree" id="agree">
    <h2>Keep this as ground truth?</h2>
    <p>
      HyperMe keeps this dictation's audio, what was heard and your corrected text on this Mac, so future speech models and prompts can be measured
      against it. It stays until you delete it, even after History deletes the dictation, and goes nowhere unless you run a benchmark with your own
      providers.
    </p>
    <div class="buttons">
      <Button onclick={() => ((agreeFor = null), keepEditing())}>Not now</Button>
      <Button variant="primary" bind:ref={keepButton} onclick={() => agreeFor !== null && sendCorrect(agreeFor, true)}>Keep ground truth</Button>
    </div>
  </div>
</Sheet>

<Sheet bind:open={() => noTextFor !== null, (open) => !open && ((noTextFor = null), keepEditing())} label="Save as no text" size="alert">
  <div class="agree" id="no-text">
    <h2>Save as no text?</h2>
    <p>The box is empty: this dictation is kept as ground truth with no text, meaning nothing should have been typed.</p>
    <div class="buttons">
      <Button onclick={() => ((noTextFor = null), keepEditing())}>Cancel</Button>
      <Button variant="primary" bind:ref={noTextButton} onclick={() => noTextFor !== null && sendCorrect(noTextFor, false, true)}>Save as no text</Button>
    </div>
  </div>
</Sheet>

<Sheet bind:open={() => asking !== null, (open) => !open && keepEditing()} label={asking === 'quit' ? (restarting ? 'Save before restarting' : 'Save before quitting') : 'Discard correction'} size="alert">
  {#if asking === 'quit'}
    <div class="agree" id="quit">
      <h2>Save your correction before {restarting ? 'restarting' : 'quitting'}?</h2>
      <p>The text you changed is not saved as ground truth yet.</p>
      <div class="buttons">
        <Button onclick={keepEditing}>Cancel</Button>
        <Button onclick={discard}>Discard</Button>
        <Button variant="primary" bind:ref={saveQuitButton} onclick={saveAndQuit}>Save</Button>
      </div>
    </div>
  {:else}
    <div class="agree" id="discard">
      <h2>Discard your correction?</h2>
      <p>The text you changed is not saved as ground truth.</p>
      <div class="buttons">
        <Button onclick={discard}>Discard</Button>
        <Button variant="primary" bind:ref={keepEditingButton} onclick={keepEditing}>Keep editing</Button>
      </div>
    </div>
  {/if}
</Sheet>

<Menu
  bind:open={menu.open}
  x={menu.x}
  y={menu.y}
  items={menuItems}
  onpick={(action) => {
    if (selected !== null) run(selected, action);
  }}
/>

<style>
  .search { display: flex; align-items: center; gap: var(--space-2); width: 240px; flex: none; padding: var(--space-2) var(--space-3); border: 1px solid var(--color-separator); border-radius: var(--radius-control); background: var(--color-content-bg); color: var(--color-label-secondary); }
  .search:focus-within { border-color: var(--color-accent); box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 22%, transparent); }
  .search input { border: 0; outline: none; background: transparent; color: var(--color-label); font: inherit; flex: 1; min-width: 0; }
  .more { color: var(--color-label-secondary); font-size: var(--text-callout); padding: var(--space-3) 0; text-align: center; }
  .held { margin: 0 0 var(--space-3); color: var(--color-label-secondary); font-size: var(--text-callout); }
  .off { padding: var(--space-3) var(--space-3); border: 1px solid var(--color-separator); border-radius: var(--radius-sheet); background: var(--color-card-bg); margin-bottom: var(--space-3); color: var(--color-label-secondary); }
  .agree h2 { font-size: var(--text-title3); font-weight: 600; text-transform: none; letter-spacing: normal; color: var(--color-label); margin: 0 0 var(--space-2); }
  .agree p { margin: 0; color: var(--color-label-secondary); line-height: 1.45; }
  .agree .buttons { display: flex; justify-content: flex-end; gap: var(--space-2); margin-top: var(--space-4); }
  .off a { color: var(--color-accent-text); text-decoration: none; }
</style>
