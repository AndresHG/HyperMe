<script lang="ts">
  // Knowledge (specs/12-knowledge-base/learned.md, R-105 to R-122; docs/ux/learned-page.html): what
  // waits for the user's yes, and what Hyper learned, newest first by day. What a row asks and what a
  // click does are decided in Rust. After each click the list is read again; a click that can be taken
  // back leaves its row where it was, with Undo, until the page is left (R-120).
  import { onMount, tick } from 'svelte';
  import {
    commands, on,
    type ClickDid, type FactAct, type FactSide, type FactSource, type KnowledgeView, type LearnedFact, type RowAnswer, type WaitingFact,
  } from '../lib/ipc';
  import { Button, Sheet } from '../lib/ui';
  import { dayLabel, dayOf, groupByDay, timeFormat } from '../lib/format';
  import ForgetSheet from './ForgetSheet.svelte';
  import Icon from './Icon.svelte';
  import { openSettings } from './settings.svelte';

  /** `changed`: something was kept or taken back, so Home's count is read again. */
  let { changed }: { changed: () => void } = $props();

  const PAGE = 50;
  const SHOWN = 3;
  const KINDS: Record<string, string> = { person: 'A person', company: 'A company', project: 'A project' };
  const SOURCES: Record<string, string> = { chat: 'Chat', mail: 'Mail', meeting: 'Meeting', task: 'Deep task' };
  const ENDS: Record<ClickDid['what'], string> = {
    done: '',
    not_yet: 'Kept, not on its page yet',
    asks_more: '',
    known: 'That page says it already',
    wrong: 'You called this wrong before, so it was not kept',
    owes_nothing: 'A project cannot owe something. Choose a person or a company.',
    changed: 'It changed meanwhile',
    chat_gone: 'Its chat was deleted',
    no_history: 'History cannot be read, so nothing was kept',
    off: 'Learning from this source is off, so nothing was kept',
  };

  type Item = { key: string; row: WaitingFact; two?: undefined } | { key: string; two: [FactSide, FactSide]; row?: undefined };
  // Nothing was done: an earlier click on the same row can still be taken back.
  const NOTHING: ClickDid['what'][] = ['owes_nothing', 'changed', 'no_history', 'off'];
  /** What a click did. With `item` it was on a waiting row, and shows there, at `at`, after the row has
   *  left the list; without, on a learned one. `late`: kept, and not on its page yet. `query`: the
   *  search it was made in. */
  type Note = { text: string; undo: number | null; item?: Item; at: number; late?: boolean; query: string };

  let view = $state<KnowledgeView | null>(null);
  let query = $state('');
  let limit = $state(PAGE);
  let all = $state(false);
  let error = $state('');
  let kept = $state('');
  // What a click did when its row is no longer there to say it.
  let top = $state('');
  let busy = $state(false);
  let notes = $state<Record<string, Note>>({});
  let openId = $state<string | null>(null);
  // The row, or the name in the open fact, whose page is being looked for; and the words for it.
  // The fact whose card of Forget is open.
  let forgetting = $state<string | null>(null);
  // Only the facts that are gone from their pages (R-145).
  let review = $state(false);
  // Where the row of the last click was among the learned ones, for the keyboard when it goes away.
  let place = 0;
  let picking = $state<string | null>(null);
  let pick = $state('');
  let loads = 0;

  const waiting = $derived<Item[]>([
    ...(view?.waiting ?? []).map((row) => ({ key: row.seen.fact, row })),
    ...(view?.disagree ?? []).map((two) => ({ key: twoKey(two), two })),
  ]);
  // With the rows that a click took away, where they were. A search shows what it finds, and those
  // that were answered in it.
  const items = $derived.by(() => {
    const list = [...waiting];
    const now = query.trim();
    const gone = Object.values(notes).filter((n) => n.item && (!now || n.query === now) && !waiting.some((i) => i.key === n.item?.key));
    for (const note of gone.sort((a, b) => a.at - b.at)) list.splice(note.at, 0, note.item!);
    return list;
  });
  const onScreen = $derived(all || query.trim() ? items : items.slice(0, SHOWN));
  // R-118: a row that also ends another, or does not agree with one, is never in Keep all.
  const together = $derived(
    onScreen.flatMap((i) => (i.row?.asks.what === 'shown' && !i.row.seen.ends && !i.row.seen.against && waiting.some((w) => w.key === i.key) ? [i.row.seen] : [])),
  );
  const days = $derived(groupByDay(view?.learned ?? [], (f) => f.at_ms));
  const open = $derived(view?.learned.find((f) => f.seen.fact === openId) ?? null);
  const found = $derived(pick.trim() ? (view?.pages ?? []).filter((p) => p.name.toLowerCase().includes(pick.trim().toLowerCase())).slice(0, 5) : []);

  function twoKey([a, b]: [FactSide, FactSide]) {
    return `${a.seen.fact} ${b.seen.fact}`;
  }

  async function load() {
    const mine = ++loads;
    try {
      const read = await commands.knowledgeView(query, limit, review);
      if (mine !== loads) return;
      if (review && !read.gone) {
        review = false;
        return await load();
      }
      view = read;
      error = '';
      // What was kept and is on its page now shows below, with its own Undo.
      for (const [key, note] of Object.entries(notes)) {
        const there = read.learned.some((f) => f.seen.fact === key);
        if (note.late && there) {
          if (note.undo === null) delete notes[key];
          else notes[key] = { ...note, text: 'Kept', late: false };
        }
        // One that can still be taken back waits for its row: it may only be further down, or not
        // in this search.
        if (!note.item && !there && note.undo === null) {
          top = [top, note.text].filter(Boolean).join('. ');
          delete notes[key];
        }
      }
      // The open fact went away: it was taken back, or its page changed.
      if (openId && !read.learned.some((f) => f.seen.fact === openId)) openId = null;
    } catch (e) {
      if (mine === loads) error = String(e);
    }
  }

  /** Runs a click, reads the list again and says on the row what was done. */
  async function click(key: string, waits: boolean, done: string, act: () => Promise<ClickDid>, more = done, stays = (pages: string[]) => `It may still stand on: ${pages.join(', ')}`) {
    if (busy) return;
    keepPlace(key);
    busy = true;
    kept = top = '';
    const at = items.findIndex((i) => i.key === key);
    const item = waits ? items[at] : undefined;
    const before = notes[key] && !notes[key].item === !waits ? notes[key].undo : null;
    try {
      const did = await act();
      const left = did.left.length ? stays(did.left) : '';
      const said = did.what === 'done' ? (left.startsWith('Not put back') ? '' : done) : did.what === 'asks_more' ? more : ENDS[did.what];
      const text = [said, left].filter(Boolean).join('. ');
      // What was simply done, and cannot be taken back here, shows below as learned.
      if (did.what === 'done' && did.undo === null && !left) delete notes[key];
      else notes[key] = { text, undo: did.undo ?? (NOTHING.includes(did.what) ? before : null), item, at: Math.max(at, 0), late: did.what === 'not_yet', query: query.trim() };
      picking = null;
      await load();
      changed();
    } catch (e) {
      error = String(e);
    }
    busy = false;
    await focusRow(key);
  }

  /** The button that was pressed is gone: the keyboard goes on from its row, and never from another
   *  button of it, which a held Enter would press. A sheet keeps its own. */
  async function focusRow(key: string) {
    await tick();
    if (open || document.activeElement !== document.body) return;
    const row = (fact: string) => document.querySelector<HTMLElement>(`[data-key="${CSS.escape(fact)}"]`);
    // Gone from the list: the next one of it, and after the last the way back to all.
    const next = view?.learned[place]?.seen.fact;
    const all = document.querySelector<HTMLElement>('#knowledge-all-facts');
    (row(key) ?? (next ? row(next) : null) ?? all)?.focus();
  }

  function keepPlace(key: string) {
    const at = view?.learned.findIndex((f) => f.seen.fact === key) ?? -1;
    if (at >= 0) place = at;
  }

  const answer = (row: WaitingFact, done: string, say: RowAnswer, more?: string) =>
    click(row.seen.fact, true, done, () => commands.knowledgeAnswer(row.seen, say), more);
  const act = (fact: LearnedFact, done: string, what: FactAct) => click(fact.seen.fact, false, done, () => commands.knowledgeAct(fact.seen, what));
  const putBack = (fact: LearnedFact) =>
    click(fact.seen.fact, false, 'Put back', () => commands.knowledgeAct(fact.seen, { act: 'put_back', private: fact.private }), undefined, (pages) =>
      pages.includes(fact.page) ? `Not put back: the page of ${fact.page} cannot be written. Press Put back again when it can.` : `It may not be on: ${pages.join(', ')}`);
  const isGone = (fact: LearnedFact) => fact.state === 'deleted' || fact.state === 'no_page';

  /** What is true of a fact that is gone from the files, in its row and when it is open. */
  function whereItIs(fact: LearnedFact): string {
    if (fact.state === 'no_page') return 'Its page is not in the folder. HyperMe’s log still has the words.';
    // As HyperMe last saw the line, and said in both cases.
    const mark = `If you put it back, it will ${fact.private ? '' : 'not '}be marked private.`;
    if (!fact.still_on.length) return `Not on its page any more. HyperMe’s log still has the words. ${mark}`;
    const says = (pages: string[], one: string, more: string) => (pages.length ? [`${pages.join(', ')} ${pages.length === 1 ? one : more}.`] : []);
    const on = (otherwise: boolean) => fact.still_on.filter((s) => s.otherwise === otherwise).map((s) => s.page);
    return [
      `Not on the page of ${fact.page} any more.`,
      ...says(on(true), 'still says it in other words', 'still say it in other words'),
      ...says(on(false), 'still has it', 'still have it'),
      'HyperMe’s log has the words.',
      mark,
    ].join(' ');
  }

  async function show(gone: boolean) {
    review = gone;
    limit = PAGE;
    place = 0;
    await load();
    await tick();
    // The button that was pressed is not there any more.
    document.querySelector<HTMLElement>(review ? '#knowledge-all-facts' : '#knowledge-review')?.focus();
  }

  function forget(key: string) {
    keepPlace(key);
    forgetting = last = key;
  }
  // The card of Forget has closed: the keyboard goes back to the list.
  let last: string | null = null;
  $effect(() => {
    if (forgetting !== null || last === null) return;
    const key = last;
    last = null;
    focusRow(key);
  });

  const choose = (two: [FactSide, FactSide], right: 0 | 1, both: boolean) =>
    click(twoKey(two), true, both ? 'Kept both' : `“${two[right].seen.words}” is right`, () => commands.knowledgeChoose(two[right].seen, two[right === 0 ? 1 : 0].seen, both));

  async function takeBack(key: string) {
    const note = notes[key];
    if (busy || !note || note.undo === null) return;
    busy = true;
    top = '';
    try {
      const did = await commands.knowledgeTakeBack(note.undo);
      // Not taken back everywhere, or not now: it can be pressed again (R-111).
      if (did.left.length) notes[key] = { ...note, late: false, text: `Not taken back everywhere. It may still stand on: ${did.left.join(', ')}` };
      else if (did.what === 'done') delete notes[key];
      else if (did.what === 'no_history') notes[key] = { ...note, late: false, text: 'History cannot be read, so it was not taken back' };
      else notes[key] = { ...note, late: false, undo: null, text: ENDS[did.what] || note.text };
      await load();
      changed();
    } catch (e) {
      error = String(e);
    }
    busy = false;
    await focusRow(key);
  }

  async function keepAll() {
    if (busy) return;
    busy = true;
    const asked = together.length;
    try {
      const got = await commands.knowledgeKeepAll(together);
      kept = got === asked ? `Kept ${got}` : `Kept ${got} of ${asked}. The others changed meanwhile.`;
      await load();
      changed();
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }

  function startPicking(key: string) {
    picking = picking === key ? null : key;
    pick = '';
  }

  const from = (source: FactSource) => (source.kind === 'meeting' && source.title ? source.title : (SOURCES[source.kind] ?? source.title));

  /** Who said one of two that do not agree, and when. */
  function whence({ source, told, dates }: FactSide): string {
    const who = source ? from(source) : told ? 'You told Hyper' : 'Written in its file';
    const day = source?.day ?? dates;
    return day && /^\d{4}-\d{2}-\d{2}$/.test(day) ? `${who}, ${dayOf(day)}` : who;
  }

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function searched() {
    clearTimeout(searchTimer);
    limit = PAGE;
    searchTimer = setTimeout(load, 120);
  }

  onMount(() => {
    load();
    // Something was learned or remembered while the page is open: its place and its search stay.
    const stop = on('home://refresh', (target) => {
      if (target === 'knowledge') load();
    });
    return () => {
      clearTimeout(searchTimer);
      stop.then((unlisten) => unlisten());
      commands.knowledgeLeft().catch(() => {});
    };
  });
</script>

{#snippet picker(choose: (page: { id: string; name: string }) => void)}
  <span class="pick">
    <!-- The user just asked for this field. -->
    <!-- svelte-ignore a11y_autofocus -->
    <input class="ui-field" bind:value={pick} autofocus placeholder="A name" aria-label="Whose page" autocomplete="off" />
    {#each found as page (page.id)}
      <Button size="small" disabled={busy} onclick={() => choose(page)}>{page.name}</Button>
    {:else}
      {#if pick.trim()}<span class="meta">No page has that name</span>{/if}
    {/each}
  </span>
{/snippet}

{#snippet note(key: string)}
  {@const said = notes[key]}
  {#if said}
    <span class="note" role="status">
      <span>{said.text}</span>
      {#if said.undo !== null}<Button size="small" disabled={busy} onclick={() => takeBack(key)}>Undo</Button>{/if}
    </span>
  {/if}
{/snippet}

<section id="page-knowledge" aria-labelledby="knowledge-title">
  <header>
    <div>
      <h1 id="knowledge-title">Knowledge</h1>
      <p class="lead">What Hyper has learned, and where it came from.</p>
    </div>
    <label class="search">
      <Icon name="search" size={14} stroke={1.5} />
      <input bind:value={query} oninput={searched} type="search" placeholder="Search knowledge" aria-label="Search knowledge" autocomplete="off" />
    </label>
  </header>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if top}<p class="lead line" role="status">{top}</p>{/if}
  {#if view}
    {#if view.closed}
      <p class="closed" id="knowledge-closed" role="alert"><span>{view.closed}</span><Button size="small" onclick={() => commands.knowledgeReveal().catch((e) => (error = String(e)))}>Show in Finder</Button></p>
    {/if}
    {#if view.unread}
      <p class="lead line">{view.unread === 1 ? 'One page or fact cannot be read' : `${view.unread} pages or facts cannot be read`}</p>
    {/if}
    {#each view.missing as name (name)}
      <p class="lead line">The page of {name} is not in the folder; its facts are not used</p>
    {/each}

    {#each view.not_gone as one (`${one.fact} ${one.page}`)}
      <p class="closed line" role="alert">
        <span>Not all was forgotten: {one.page ? `the page of ${one.page}` : 'HyperMe’s own log'} still has it</span>
        {#if one.again}<Button size="small" onclick={() => (forgetting = one.fact)}>Look again</Button>
        {:else if one.page}<Button size="small" onclick={() => commands.knowledgeReveal().catch((e) => (error = String(e)))}>Show in Finder</Button>{/if}
      </p>
    {/each}

    {#each view.no_text as name (name)}
      <p class="closed line" role="alert">
        <span>The page of {name} cannot be read, so Hyper cannot tell if lines were deleted.</span>
        <Button size="small" onclick={() => commands.knowledgeReveal().catch((e) => (error = String(e)))}>Show in Finder</Button>
      </p>
    {/each}
    {#if view.gone}
      <p class="lead line top" id="knowledge-gone" role="status">
        {#if review}
          <span>Showing {view.gone} {view.gone === 1 ? 'fact' : 'facts'} gone from your pages</span>
          <Button size="small" id="knowledge-all-facts" onclick={() => show(false)}>Show all facts</Button>
        {:else}
          <span>{view.gone === 1 ? '1 fact is gone from your pages, but HyperMe’s log still has its words.' : `${view.gone} facts are gone from your pages, but HyperMe’s log still has their words.`}</span>
          <Button size="small" id="knowledge-review" onclick={() => show(true)}>Review</Button>
        {/if}
      </p>
    {/if}

    {#if !review && (items.length || kept)}
      <div class="head">
        <h2>Waiting for you</h2>
        <span class="meta" role="status">{kept}</span>
        {#if together.length >= SHOWN}<Button size="small" disabled={busy} onclick={keepAll}>Keep all {together.length}</Button>{/if}
      </div>
    {/if}
    {#if !review && items.length}
      <div class="card" id="knowledge-waiting">
        {#each onScreen as item (item.key)}
          {@const still = waiting.some((w) => w.key === item.key)}
          <div class="row top" data-key={item.key} tabindex="-1">
            {#if item.row}
              {@const row = item.row}
              {@const asks = row.asks}
              <span class="what">
                <span class="fact">{row.seen.words}{#if row.private}<span class="tag">Private</span>{/if}</span>
                <span class="meta">{row.page ? `For ${row.page} · ` : ''}{from(row.source)}, {dayOf(row.source.day)} · <q>{row.said}</q></span>
                {#if still}
                  {#if row.private}<span class="meta">Private: not used in drafts or summaries.</span>{/if}
                  {#if row.seen.ends}<span class="meta">Replaces: <span class="other">{row.seen.ends}</span></span>{/if}
                  {#if row.seen.against}<span class="meta">Does not agree with: <span class="other">{row.seen.against}</span></span>{/if}
                  <span class="asks">
                    {#if asks.what === 'who_is'}
                      <span>Who is {asks.name}?</span>
                      {#each asks.kinds as kind (kind)}
                        <Button size="small" disabled={busy} onclick={() => answer(row, `Kept, on a new page of ${asks.name}`, { say: 'is', kind }, `${asks.name} has a page now`)}>{KINDS[kind]}</Button>
                      {/each}
                    {:else if asks.what === 'whose'}
                      <span>{asks.title}</span>
                      {#each asks.pages as page (page.id)}
                        <Button size="small" disabled={busy} onclick={() => answer(row, `Kept, on the page of ${page.name}`, { say: 'of', page: page.id }, `For ${page.name}`)}>{page.name}</Button>
                      {/each}
                      <Button size="small" aria-expanded={picking === item.key} onclick={() => startPicking(item.key)}>Someone else…</Button>
                    {:else if asks.what === 'private'}
                      <Button size="small" disabled={busy} onclick={() => answer(row, 'Kept as private', { say: 'keep' })}>Keep as private</Button>
                    {:else if asks.what === 'not_yet'}
                      <span>Kept, not on its page yet</span>
                      <Button size="small" disabled={busy} onclick={() => answer(row, 'Kept', { say: 'keep' })}>Try again</Button>
                    {:else}
                      {#if asks.what === 'of_you'}<span>Somebody says this of you</span>{/if}
                      <Button size="small" disabled={busy} onclick={() => answer(row, 'Kept', { say: 'keep' })}>Keep</Button>
                    {/if}
                  </span>
                  {#if picking === item.key}
                    {@render picker((page) => answer(row, `Kept, on the page of ${page.name}`, { say: 'of', page: page.id }, `For ${page.name}`))}
                  {/if}
                {/if}
                {@render note(item.key)}
              </span>
              {#if still}<Button size="small" variant="borderless" disabled={busy} onclick={() => answer(row, 'Discarded', { say: 'discard' })}>Discard</Button>{/if}
            {:else}
              {@const two = item.two}
              <span class="what">
                <span class="fact">These two about {two[0].page} do not agree. Which is right?</span>
                {#each two as side, n (side.seen.fact)}
                  <span class="side">
                    <span class="what">
                      <span>{side.seen.words}</span>
                      <span class="meta">{whence(side)}{#if side.said}&nbsp;· <q>{side.said}</q>{/if}</span>
                    </span>
                    {#if still}<Button size="small" disabled={busy} aria-label="This is right: {side.seen.words}" onclick={() => choose(two, n as 0 | 1, false)}>This is right</Button>{/if}
                  </span>
                {/each}
                {#if still}<span class="asks"><Button size="small" disabled={busy} onclick={() => choose(two, 0, true)}>Keep both</Button></span>{/if}
                {@render note(item.key)}
              </span>
            {/if}
          </div>
        {/each}
        {#if onScreen.length < items.length}
          <div class="row"><Button size="small" variant="borderless" onclick={() => (all = true)}>Show all {items.length}</Button></div>
        {/if}
      </div>
    {/if}

    {#each days as day (day.label)}
      <h2>{day.label}</h2>
      <div class="card">
        {#each day.items as fact (fact.seen.fact)}
          <div
            class="row press" class:top={isGone(fact)} data-key={fact.seen.fact} role="button" tabindex="0"
            onclick={() => (openId = fact.seen.fact)}
            onkeydown={(e) => {
              if (e.target !== e.currentTarget || (e.key !== 'Enter' && e.key !== ' ')) return;
              e.preventDefault();
              openId = fact.seen.fact;
            }}
          >
            <span class="time">{timeFormat.format(fact.at_ms)}</span>
            <span class="what">
              <span class="fact">{#if fact.state === 'current' || fact.state === 'no_page'}{fact.seen.words}{:else}<s>{fact.seen.words}</s>{/if}{#if fact.private}<span class="tag">Private</span>{/if}</span>
              <span class="meta"><b>{fact.page}</b> · {fact.source ? from(fact.source) : 'you told Hyper'}</span>
              {#if isGone(fact)}
                <span class="where">{whereItIs(fact)}</span>
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
                <span class="asks" onclick={(e) => e.stopPropagation()}>
                  {#if fact.state === 'deleted'}<Button size="small" disabled={busy} aria-label="Put back: {fact.seen.words}" onclick={() => putBack(fact)}>Put back</Button>{/if}
                  <span class="red"><Button size="small" disabled={busy} aria-label="Forget: {fact.seen.words}" onclick={() => forget(fact.seen.fact)}>Forget…</Button></span>
                </span>
              {/if}
              <!-- A press on what the note offers is not a press on the row. -->
              {#if notes[fact.seen.fact] && !notes[fact.seen.fact]?.item}
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
                <span onclick={(e) => e.stopPropagation()}>{@render note(fact.seen.fact)}</span>
              {/if}
            </span>
            {#if fact.state === 'current'}
              {#if !(notes[fact.seen.fact]?.undo && !notes[fact.seen.fact]?.item)}<Button size="small" disabled={busy} onclick={(e: MouseEvent) => { e.stopPropagation(); act(fact, 'Taken back', { act: 'undo' }); }}>Undo</Button>{/if}
            {:else if !isGone(fact)}
              <span class="tag">{fact.state === 'wrong' ? 'Wrong' : 'Replaced'}</span>
            {/if}
          </div>
        {/each}
      </div>
    {/each}
    {#if view.more}<p class="line"><Button onclick={() => { limit += PAGE; load(); }}>Show more</Button></p>{/if}
    {#if !view.closed && !items.length && !view.learned.length}
      <p class="empty">{query.trim() ? 'Nothing Hyper knows has those words.' : 'Nothing yet. Say “Hyper, remember that Alex prefers calls” and it shows here.'}</p>
      {#if !query.trim() && !view.learns}
        <p class="empty off">
          Hyper can also learn from what you ask in Chat. It is off. <a class="ui-link" href="#settings" onclick={(e) => { e.preventDefault(); openSettings('knowledge'); }}>Open Settings</a>
        </p>
      {/if}
    {/if}
  {/if}
</section>

<Sheet open={open !== null} label="What Hyper knows" size="medium" onclose={() => { openId = null; picking = null; }}>
  {#if open}
    {@const fact = open}
    <div class="details" id="knowledge-fact">
      <h2>{isGone(fact) ? 'Hyper knew' : 'Hyper knows'}</h2>
      <p class="words">{#if fact.state === 'current' || fact.state === 'no_page'}{fact.seen.words}{:else}<s>{fact.seen.words}</s>{/if}</p>
      {#if isGone(fact)}
        <p class="meta">Was on the page of {fact.page}</p>
        <p>{whereItIs(fact)}</p>
      {:else}
        <p class="meta">On the page of {fact.page} · {fact.state}</p>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {@render note(fact.seen.fact)}
      <h2>Where it comes from</h2>
      <p><q>{fact.said}</q></p>
      <p class="meta">
        {fact.source ? `${fact.source.kind === 'chat' ? 'You, in Chat' : from(fact.source)}, ${dayOf(fact.source.day)}` : `You told Hyper, ${dayLabel(fact.at_ms).replace(/^(Today|Yesterday)$/, (day) => day.toLowerCase())} at ${timeFormat.format(fact.at_ms)}`}{#if fact.chat}&nbsp;· <a href="#chat/{fact.chat}">Open the chat</a>{/if}
      </p>
      {#if fact.replaced}
        <h2>It replaced</h2>
        <p><s>{fact.replaced}</s></p>
      {/if}
      {#if fact.names.length}
        <h2>Names in it</h2>
        {#each fact.names as name, n (n)}
          {@const key = `name ${n}`}
          <p class="name to">
            <span>{name.page ? `${name.said} → ${name.page.name}` : name.said}{#if name.why}<span class="meta">{` · ${name.why}`}</span>{/if}</span>
            {#if fact.state === 'current'}
              {#if name.page}
                <Button size="small" variant="borderless" disabled={busy} onclick={() => act(fact, `${name.said} leads nowhere now`, { act: 'link', said: name.said, was: name.page!.id, to: null })}>Not this one</Button>
              {:else}
                <Button size="small" variant="borderless" aria-expanded={picking === key} onclick={() => startPicking(key)}>Say who</Button>
              {/if}
            {/if}
          </p>
          {#if picking === key}
            {@render picker((page) => act(fact, `${name.said} is ${page.name}`, { act: 'link', said: name.said, was: null, to: page.id }))}
          {/if}
        {/each}
      {/if}
      {#if fact.private || fact.stays_out}
        <h2>Private</h2>
        {#if fact.private}
          <p class="name"><span>Not used in drafts or summaries.</span>{#if fact.state === 'current'}<Button size="small" variant="borderless" disabled={busy} onclick={() => act(fact, 'No longer private', { act: 'not_private' })}>Not private</Button>{/if}</p>
        {:else}
          <p>Not marked private, but its words are about something private, so it is still not used in drafts or summaries.</p>
        {/if}
      {/if}
      {#if fact.state === 'current'}
        <h2>If it is not right</h2>
        <div class="acts">
          <Button disabled={busy} onclick={() => act(fact, 'Taken back', { act: 'undo' })}>Undo</Button>
          <span class="meta">{`Takes it back.${fact.replaced ? ` “${fact.replaced}” is current again.` : ''}`}</span>
          <Button disabled={busy} onclick={() => { act(fact, 'Crossed out', { act: 'wrong' }); openId = null; }}>Wrong</Button>
          <span class="meta">{`Crosses it out. These words are not learned again about ${fact.page}.${fact.replaced ? ` “${fact.replaced}” does not come back; Undo does that.` : ''}`}</span>
        </div>
      {/if}
      {#if isGone(fact)}
        <h2>What you can do</h2>
        <div class="acts">
          {#if fact.state === 'deleted'}
            <Button disabled={busy} onclick={() => putBack(fact)}>Put back</Button>
            <span class="meta">Writes the line on the page of {fact.page} again.</span>
          {/if}
          <span class="red"><Button disabled={busy} onclick={() => forget(fact.seen.fact)}>Forget…</Button></span>
          <span class="meta">Erases it wherever HyperMe keeps it. First shows you what goes.</span>
        </div>
      {/if}
      <div class="foot">
        {#if !isGone(fact)}<span class="forget red"><Button disabled={busy} onclick={() => forget(fact.seen.fact)}>Forget…</Button></span>{/if}
        <Button onclick={() => (openId = null)}>Done</Button>
      </div>
    </div>
  {/if}
</Sheet>

<ForgetSheet
  bind:fact={forgetting}
  onforgotten={() => {
    // Nothing brings it back: no click made before can be taken back any more (R-130).
    notes = {};
    load();
    changed();
  }}
/>

<style>
  header { align-items: flex-start; }
  .search { display: flex; align-items: center; gap: var(--space-2); width: 220px; flex: none; padding: var(--space-2) var(--space-3); border: 1px solid var(--color-separator); border-radius: var(--radius-control); background: var(--color-content-bg); color: var(--color-label-secondary); }
  .search:focus-within { border-color: var(--color-accent); box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 22%, transparent); }
  .search input { border: 0; outline: none; background: transparent; color: var(--color-label); font: inherit; flex: 1; min-width: 0; }
  h2 { margin: var(--space-5) 0 var(--space-2); }
  .head { display: flex; align-items: center; gap: var(--space-2); min-height: var(--control-height-small); margin: var(--space-5) 0 var(--space-2); }
  .head h2 { flex: 1; margin: 0; }
  .line { margin: 0 0 var(--space-2); }
  .line.top { display: flex; align-items: center; gap: var(--space-2); }
  .where { font-size: var(--text-subheadline); line-height: var(--leading-subheadline); }
  .closed { display: flex; align-items: center; gap: var(--space-3); margin: 0 0 var(--space-3); }
  .card { border: 1px solid var(--color-separator); border-radius: var(--radius-card); background: var(--color-content-bg); }
  .row { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3); border-bottom: 1px solid var(--color-separator); }
  .row:last-child { border-bottom: 0; }
  .row.top { align-items: flex-start; }
  .row.press:hover { background: var(--color-hover); }
  .row.press:active { background: var(--color-pressed); }
  .time { color: var(--color-label-secondary); font-size: var(--text-subheadline); flex: none; width: 36px; }
  .what { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: var(--space-1); overflow-wrap: anywhere; }
  .fact { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); }
  .meta { color: var(--color-label-secondary); font-size: var(--text-subheadline); line-height: var(--leading-subheadline); }
  .meta b { font-weight: var(--weight-medium); color: var(--color-label); }
  .meta a { color: var(--color-accent-text); }
  .off { padding-top: 0; }
  q { color: var(--color-label); quotes: '“' '”'; -webkit-user-select: text; user-select: text; }
  .other { color: var(--color-label); }
  s { color: var(--color-label-secondary); }
  .asks, .pick, .note { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-1); margin-top: var(--space-1); }
  .asks > span, .note > span { margin-right: var(--space-1); }
  .note { color: var(--color-label-secondary); }
  .side { display: flex; align-items: center; gap: var(--space-3); margin-top: var(--space-1); }
  .details h2:first-child { margin-top: 0; }
  .details p { margin: 0 0 var(--space-1); }
  .words { font-size: var(--text-title3); line-height: var(--leading-title3); -webkit-user-select: text; user-select: text; }
  .name { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); }
  .name.to { justify-content: flex-start; }
  .name.to :global(button) { color: var(--color-accent-text); }
  .acts { display: grid; grid-template-columns: 96px 1fr; gap: var(--space-2) var(--space-3); align-items: center; }
  .acts > .red { display: grid; }
  .forget { margin-right: auto; }
  .red > :global(.button:not(:disabled)) { color: var(--color-red-text); }
  .foot { display: flex; justify-content: flex-end; margin-top: var(--space-4); }
</style>
