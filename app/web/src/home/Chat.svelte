<script lang="ts">
  // Chat (spec 271, R-8 to R-13, R-18, R-20; layout as amended 5 December 2026, L-1 to L-6;
  // docs/ux/chat-page-redesign.html): spoken and typed questions as short threads. The open
  // thread takes the page in one readable column, its answers as plain text with links (never
  // HTML), with the field for a follow-up pinned under it, which also takes a dictation (hold fn
  // while it has focus: the words go in the field). The list of chats is not a second column
  // beside Home's sidebar: it opens from the Chats button, newest first by day, with search.
  import { onMount, tick } from 'svelte';
  import { commands, on, type ChatInfo, type ChatThread, type ChatTurn } from '../lib/ipc';
  import { Button, Menu, type MenuItem } from '../lib/ui';
  import { groupByDay, timeFormat } from '../lib/format';
  import Turn from '../lib/pieces/ChatTurn.svelte';
  import Icon from './Icon.svelte';
  import { openSettings } from './settings.svelte';

  // The thread to open first (spec 391, R-29): an answer card's own, else the newest.
  // `dictationKey`: the user's dictation key, named as on the bubble's label (issue 516).
  let { thread = null, dictationKey }: { thread?: number | null; dictationKey: string } = $props();
  const MAX_TURNS = 20;
  // A draft's line in a mail thread (spec 381 R-24): not an answer, so not regenerated (R-23a).
  const DRAFT_LINES = ['Draft saved in Gmail', 'Draft dropped'];
  let info = $state<ChatInfo | null>(null);
  let threads = $state<ChatThread[]>([]);
  // The newest chats with no search, for New question: a search in the list never filters them.
  let recent = $state<ChatThread[]>([]);
  // The thread an answer card opened from past the newest 200 (issue 400): kept at the list's
  // end while it is open, the list itself never longer than one page.
  let older: ChatThread | null = null;
  let query = $state('');
  let open = $state<number | null>(null);
  let turns = $state<ChatTurn[]>([]);
  let draft = $state('');
  // The answer streaming from this page, and the thread it belongs to (null until a new
  // question's thread is known): shown only in that thread (review of PR 348). `from` is where it
  // was asked, so a new question keeps its place while its thread becomes known (review of PR 511).
  let asking = $state<{ from: number | null; thread: number | null; question: string; text: string } | null>(null);
  let announce = $state('');
  let loads = 0;
  let error = $state('');
  let confirmDelete = $state(false);
  let models = $state<MenuItem[]>([]);
  let menuOpen = $state(false);
  let menuAt = $state({ x: 0, y: 0, above: 0 });
  let field = $state<HTMLTextAreaElement>();
  let scroller = $state<HTMLElement>();
  // The list of chats (L-2): a popover under the Chats button, with the row the arrows are on.
  let listOpen = $state(false);
  let listAt = $state(0);
  let listButton = $state<HTMLButtonElement>();
  let listBox = $state<HTMLElement>();
  let searchField = $state<HTMLInputElement>();
  // The thread actions (L-1): Delete sits in a small menu, never as a bare button.
  let moreOpen = $state(false);
  let moreAt = $state({ x: 0, y: 0, above: 0 });
  const moreItems: MenuItem[] = [{ id: 'delete', label: 'Delete chat…', danger: true }];
  // New question with nothing asked yet: the page offers the recent chats (L-4).
  const RECENT = 5;

  const days = $derived(groupByDay(threads, (t) => t.updated_ms));
  // The recent chats by day, like the Chats list: the name and the time (owner, 6 December 2026).
  const recentDays = $derived(groupByDay(recent.slice(0, RECENT), (t) => t.updated_ms));
  const full = $derived(turns.length >= MAX_TURNS);
  const landing = $derived(open === null && !(asking && asking.from === null));
  // A mail thread (spec 381 R-22, R-27): its title names the sender and subject, and its turns
  // show as plain text with no live link.
  // Taken from the open thread's own turns, never the list, which a search may leave it out of.
  const mail = $derived(turns.some((t) => t.mail));
  // The agent's thread (spec 922 R-22, R-30): plain text too, and it stays on the agent's model.
  const agent = $derived(turns.some((t) => t.agent));

  // The newest load, so ↵ in the list can wait for a search already sent (review of PR 511).
  let loading: Promise<void> = Promise.resolve();
  function load() {
    loading = run();
    return loading;
  }
  async function run() {
    // A slower earlier search never overwrites a newer one.
    const mine = ++loads;
    const words = query.trim();
    try {
      const found = words ? await commands.chatSearch(query, null, 200) : await commands.chatThreads(null, 200);
      if (mine === loads) {
        threads = found;
        if (!words) {
          recent = found;
          withOlder(found);
        }
      }
      error = '';
    } catch (e) {
      if (mine === loads) error = String(e);
    }
  }

  /** Adds the older thread an answer card opened to a list of the newest, once, while open. */
  function withOlder(found: ChatThread[]) {
    const row = older;
    if (!row) return;
    // A follow-up made it one of the newest: an ordinary row from now on.
    if (found.some((t) => t.id === row.id)) older = null;
    else {
      threads = [...found, row];
      recent = [...recent.filter((t) => t.id !== row.id), row];
    }
  }

  /** Opens the thread an answer card names, the list kept at its newest 200 (issue 400). */
  async function openFirst(id: number | null) {
    if (id !== null && !threads.some((t) => t.id === id)) {
      older = await commands.chatThread(id).catch(() => null);
      if (older) withOlder(threads);
    }
    await show(threads.some((t) => t.id === id) ? id : (threads[0]?.id ?? null));
  }

  async function show(id: number | null) {
    // Letting go of a thread: with Keep chats off it goes (R-20).
    if (open !== null && open !== id) await commands.chatClose(open).catch(() => {});
    // The older thread stays listed only while it is the one open: going to another drops its
    // row at once, so the list is the newest 200 again (review of PR 771).
    if (older && older.id !== id) {
      const gone = older.id;
      older = null;
      threads = threads.filter((t) => t.id !== gone);
      recent = recent.filter((t) => t.id !== gone);
    }
    open = id;
    confirmDelete = false;
    turns = id === null ? [] : await commands.chatTurns(id).catch(() => []);
    field?.focus();
    await toEnd();
  }

  /** The newest turn in view, as in every chat (L-3). */
  async function toEnd() {
    await tick();
    if (scroller) scroller.scrollTop = scroller.scrollHeight;
  }

  /** Whether the view is at (or near) its end, so a streaming answer may follow it. */
  function nearEnd() {
    return !scroller || scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 48;
  }

  /** The field grows with what is typed, up to six lines, then scrolls (L-5). */
  function grow() {
    if (!field) return;
    const style = getComputedStyle(field);
    const line = parseFloat(style.lineHeight);
    const box = parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
    field.style.height = 'auto';
    field.style.height = `${Math.min(field.scrollHeight, 6 * line + box)}px`;
  }

  async function openList() {
    listOpen = true;
    listAt = Math.max(0, threads.findIndex((t) => t.id === open));
    await tick();
    searchField?.focus();
  }

  function closeList(refocus = true) {
    if (!listOpen) return;
    listOpen = false;
    // The page shows every chat again once the list closes.
    if (query) {
      query = '';
      load();
    }
    if (refocus) listButton?.focus();
  }

  function pick(id: number) {
    closeList(false);
    show(id);
  }

  async function listKeys(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeList();
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const n = threads.length;
      if (n) listAt = (listAt + (e.key === 'ArrowDown' ? 1 : n - 1)) % n;
      listBox?.querySelector<HTMLElement>(`#chat-option-${listAt}`)?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      // A search still waiting to run, or sent and not answered, finishes first, so ↵ opens a
      // row of what was typed.
      if (searchTimer !== undefined) {
        clearTimeout(searchTimer);
        searchTimer = undefined;
        await load();
      } else {
        await loading;
      }
      const t = threads[listAt];
      if (t) pick(t.id);
    }
  }

  function outside(e: MouseEvent) {
    const target = e.target as Node;
    if (listOpen && !listBox?.contains(target) && !listButton?.contains(target)) closeList(false);
  }

  // Focus leaving the list (Tab, a click elsewhere) closes it, so Esc never meets a list left open.
  function focusLeft(e: FocusEvent) {
    const to = e.relatedTarget as Node | null;
    if (to && (listBox?.contains(to) || listButton?.contains(to))) return;
    closeList(false);
  }

  // A click inside the list keeps the focus in its search field (rows and day labels take none).
  function keepFocus(e: MouseEvent) {
    if (e.target !== searchField) e.preventDefault();
  }

  function showMore(e: MouseEvent) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    moreAt = { x: rect.left, y: rect.bottom + 4, above: rect.top };
    moreOpen = true;
  }

  async function send() {
    const question = draft.trim();
    if (!question || asking || full) return;
    draft = '';
    await tick();
    grow();
    const from = open;
    asking = { from, thread: from, question, text: '' };
    announce = '';
    try {
      const id = await commands.chatAsk(from, question);
      // A mail summary typed here may show its card (a choice, no match) instead of an answer
      // (issue 644): nothing to announce then.
      announce = id === null ? '' : 'Answer ready';
      await load();
      // Back to the thread only if the user is still there.
      if (open === from) await show(id);
    } catch (e) {
      error = String(e);
      draft = question;
      await tick();
      grow();
    } finally {
      asking = null;
    }
  }

  async function regenerate(model: string | null) {
    if (open === null || asking) return;
    const last = turns.at(-1);
    const from = open;
    asking = { from, thread: from, question: last?.question ?? '', text: '' };
    announce = '';
    try {
      const id = await commands.chatRegenerate(from, model);
      announce = 'Answer ready';
      await load();
      if (open === from) await show(id);
    } catch (e) {
      error = String(e);
      await show(open);
    } finally {
      asking = null;
    }
  }

  async function switchModel(e: MouseEvent) {
    if (!info) return;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menuAt = { x: rect.left, y: rect.bottom + 4, above: rect.top };
    // A mail thread asks the email model, Chat the chat model (spec 560, R-26).
    const provider = mail ? info.email_provider : info.provider;
    const current = mail ? info.email_model : info.model;
    const menu = await commands.modelsList(provider).catch(() => null);
    models = (menu?.models ?? []).map((m) => ({ id: m, label: m === current ? `${m} (default)` : m }));
    menuOpen = models.length > 0;
  }

  async function remove() {
    if (open === null) return;
    await commands.chatCancel().catch(() => {});
    await commands.chatDelete(open).catch((e) => (error = String(e)));
    older = null;
    open = null;
    confirmDelete = false;
    await load();
    await show(threads[0]?.id ?? null);
  }

  function openLink(href: string) {
    commands.chatOpenLink(href, open).catch((why) => (error = String(why)));
  }

  /** The page of something the agent's answer used (spec 922, R-21). */
  function openUsed(turn: number, at: number) {
    if (open !== null) commands.chatOpenUsed(open, turn, at).catch((why) => (error = String(why)));
  }

  function fieldKeys(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
    }
  }

  function pageKeys(e: KeyboardEvent) {
    if (e.metaKey && e.key.toLowerCase() === 'n') {
      e.preventDefault();
      closeList(false);
      show(null);
    }
  }

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function searched() {
    listAt = 0;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      searchTimer = undefined;
      load();
    }, 120);
  }

  // A streaming answer stays in view while it grows, unless the user scrolled up to read.
  let following = true;
  $effect.pre(() => {
    if (asking?.text !== undefined) following = nearEnd();
  });
  $effect(() => {
    if (asking?.text !== undefined && following) toEnd();
  });

  onMount(() => {
    commands.chatInfo().then((i) => (info = i)).catch(() => {});
    // An answer card's thread (spec 391, R-29), read by its id when it is past the newest 200
    // (issue 400) and added to the list's end, so it shows selected there; one already deleted
    // opens the newest, as before.
    load().then(() => openFirst(thread));
    // An answer opened here from its card while it streamed has finished: read it again.
    const offDone = on('home://refresh', (target) => {
      if (open !== null && target === `chat/${open}` && !asking) {
        load();
        commands.chatTurns(open).then((t) => (turns = t)).catch(() => {});
      }
    });
    const off = on('chat://progress', ([thread, text]) => {
      if (!asking) return;
      if (asking.thread === null) asking = { ...asking, thread };
      else if (asking.thread !== thread) return;
      asking = { ...asking, text };
    });
    return () => {
      off.then((u) => u());
      offDone.then((u) => u());
      clearTimeout(searchTimer);
      // Leaving the page stops its answer and lets go of its thread (review of PR 348).
      if (asking) commands.chatCancel().catch(() => {});
      if (open !== null) commands.chatClose(open).catch(() => {});
    };
  });
</script>

<svelte:window onkeydown={pageKeys} onmousedown={outside} />

<!-- A chat's row, in the Chats list and in New question's recent chats: its name and time. -->
{#snippet row(t: ChatThread)}
  <span class="q">{t.title ?? t.question}</span>
  <span class="time">{timeFormat.format(t.updated_ms)}</span>
{/snippet}

<section id="page-chat" aria-labelledby="chat-title">
  <header>
    <div>
      <h1 id="chat-title">Chat</h1>
      <p class="lead">Your questions to Hyper and their answers.</p>
    </div>
    <div class="tools">
      {#if open !== null}
        {#if confirmDelete}
          <span class="confirm" role="group" aria-label="Delete this chat?">
            <Button onclick={remove}>Delete chat</Button>
            <Button variant="borderless" onclick={() => (confirmDelete = false)}>Keep</Button>
          </span>
        {:else}
          <Button variant="borderless" onclick={showMore} aria-label="More actions for this chat" aria-haspopup="menu">
            <Icon name="more" size={16} />
          </Button>
        {/if}
      {/if}
      <span class="anchor">
        <Button
          bind:ref={listButton}
          id="chat-list-button"
          onclick={() => (listOpen ? closeList() : openList())}
          aria-haspopup="listbox"
          aria-expanded={listOpen}
          aria-controls={listOpen ? 'chat-options' : undefined}
        >Chats <Icon name="chevron" size={12} stroke={1.6} /></Button>
        {#if listOpen}
          <!-- The list of chats (L-2): a combobox (the search field) over a listbox of rows. -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="popover" bind:this={listBox} onkeydown={listKeys} onfocusout={focusLeft} onmousedown={keepFocus}>
            <label class="search" id="chat-search">
              <Icon name="search" size={14} stroke={1.5} />
              <input
                bind:this={searchField}
                bind:value={query}
                oninput={searched}
                type="search"
                placeholder="Search chats"
                aria-label="Search chats"
                autocomplete="off"
                role="combobox"
                aria-expanded="true"
                aria-controls="chat-options"
                aria-autocomplete="list"
                aria-activedescendant={threads.length ? `chat-option-${listAt}` : undefined}
              />
            </label>
            <div class="threads" id="chat-options" role="listbox" aria-label="Chats" tabindex="-1">
              {#each days as day (day.label)}
                <div role="group" aria-labelledby="chat-day-{day.label}">
                  <h2 id="chat-day-{day.label}">{day.label}</h2>
                  {#each day.items as t (t.id)}
                    {@const at = threads.indexOf(t)}
                    <!-- svelte-ignore a11y_click_events_have_key_events -->
                    <div
                      class="thread"
                      class:on={t.id === open}
                      class:at={at === listAt}
                      id="chat-option-{at}"
                      role="option"
                      aria-selected={at === listAt}
                      tabindex="-1"
                      onclick={() => pick(t.id)}
                    >
                      {@render row(t)}
                    </div>
                  {/each}
                </div>
              {:else}
                <p class="empty">{query.trim() ? 'No chat holds those words.' : 'No chats yet.'}</p>
              {/each}
            </div>
          </div>
        {/if}
      </span>
      <!-- One violet action per page: the send button (style coordinator, PR 511). -->
      <Button onclick={() => show(null)} disabled={landing} aria-label="New question (⌘N)">
        <Icon name="compose" size={14} stroke={1.4} /> New question
      </Button>
    </div>
  </header>
  {#if info && !info.keep_chats}
    <p class="note" id="chat-not-kept" role="status">
      Chats are not kept. <button class="link" onclick={() => openSettings('privacy')}>Change in Privacy</button>
    </p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="scroller" bind:this={scroller}>
    <div class="column">
      {#if landing}
        <div class="landing">
          <p class="prompt">Ask Hyper a question</p>
          <p class="lead">Type it below, or say "Hyper, …" anywhere and find it here.</p>
          {#if recent.length}
            <div class="recent">
              {#each recentDays as day (day.label)}
                <h2>{day.label}</h2>
                {#each day.items as t (t.id)}
                  <button class="thread" onclick={() => show(t.id)}>
                    {@render row(t)}
                  </button>
                {/each}
              {/each}
            </div>
            {#if recent.length > RECENT}
              <button class="link all" onclick={openList}>All chats…</button>
            {/if}
          {/if}
        </div>
      {/if}
      <div class="turns">
        {#each turns as t, i (t.id)}
          <Turn question={t.question} answer={t.answer ?? null} failed={t.state === 'failed' ? (t.message ?? 'The answer failed') : null} plain={mail || agent} used={t.used} onlink={openLink} onused={(at) => openUsed(t.id, at)}>
            {#snippet actions()}
              {#if t.answer}<Button size="small" variant="borderless" onclick={() => navigator.clipboard.writeText(t.answer ?? '')}>Copy</Button>{/if}
              {#if i === turns.length - 1 && !(mail && DRAFT_LINES.includes(t.answer ?? ''))}
                <Button size="small" variant="borderless" onclick={() => regenerate(null)}>Regenerate</Button>
                {#if !agent}<Button size="small" variant="borderless" onclick={switchModel}>Switch model…</Button>{/if}
              {/if}
            {/snippet}
          </Turn>
        {/each}
        {#if asking && (asking.thread === open || (asking.from === null && open === null))}
          <Turn pending question={asking.question} answer={asking.text} plain={mail || agent} onlink={openLink} />
        {/if}
      </div>
    </div>
  </div>
  <p class="sr" aria-live="polite">{announce}</p>
  <div class="ask">
    {#if full}
      <p class="note" role="status">Start a new question to keep going</p>
    {:else}
      <div class="composer">
        <textarea
          bind:this={field}
          bind:value={draft}
          onkeydown={fieldKeys}
          oninput={grow}
          rows="1"
          placeholder={open === null ? 'Ask a question' : 'Ask a follow-up'}
          aria-label={open === null ? 'Ask a question' : 'Ask a follow-up'}
        ></textarea>
        <Button variant="primary" onclick={send} disabled={!draft.trim() || !!asking} aria-label="Send">
          <Icon name="send" size={14} stroke={1.8} />
        </Button>
      </div>
      <p class="hint">↵ to send · ⇧↵ for a new line · hold {dictationKey} to dictate</p>
    {/if}
  </div>
  <Menu items={moreItems} bind:open={moreOpen} x={moreAt.x} y={moreAt.y} above={moreAt.above} label="Chat actions" onpick={() => (confirmDelete = true)} />
  <Menu items={models} bind:open={menuOpen} x={menuAt.x} y={menuAt.y} above={menuAt.above} label="Switch model" onpick={(id) => regenerate(id)} />
</section>

<style>
  /* One column for the conversation, centred and of a readable width (L-3); the page itself
     spans Home's whole content area, unlike the other sections' 860-point limit. */
  #page-chat { display: flex; flex-direction: column; height: 100%; max-width: none; }
  .tools { display: flex; align-items: center; gap: var(--space-2); flex: none; }
  .anchor { position: relative; }
  .confirm { display: flex; gap: var(--space-1); }
  .confirm > :global(.button:first-child) { color: var(--color-red-text); }
  .popover {
    position: absolute; top: calc(100% + var(--space-1)); right: 0; z-index: 20;
    width: 320px; max-height: min(420px, calc(100vh - 140px)); display: flex; flex-direction: column;
    background: var(--color-card-bg); border-radius: var(--radius-card); box-shadow: var(--shadow-popover);
    padding: var(--space-2); transform-origin: top right;
    animation: pop var(--duration) var(--easing);
  }
  @keyframes pop { from { opacity: 0; transform: scale(0.97); } }
  .search { display: flex; align-items: center; gap: var(--space-2); height: var(--control-height); padding: 0 var(--field-padding-x); border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-control); background: var(--color-control-bg); color: var(--color-label-secondary); flex: none; }
  .search:focus-within { border-color: var(--color-accent); box-shadow: 0 0 0 var(--focus-ring-width) var(--color-focus-ring); }
  .search input { border: 0; outline: none; background: transparent; color: var(--color-label); font: inherit; flex: 1; min-width: 0; }
  .threads { overflow-y: auto; margin-top: var(--space-1); outline: none; }
  h2 { font-size: var(--text-subheadline); margin: var(--space-3) 0 var(--space-1); padding: 0 var(--space-2); }
  .thread { display: flex; align-items: center; gap: var(--space-2); width: 100%; box-sizing: border-box; height: var(--row-height); text-align: left; border: 0; background: none; padding: 0 var(--space-2); border-radius: var(--radius-control); color: var(--color-label); font: inherit; font-size: var(--text-body); cursor: default; }
  .thread:hover, .thread.at { background: var(--color-hover); }
  .thread.on { background: var(--color-accent-selected); }
  .thread:focus-visible { outline: var(--focus-ring-width) solid var(--color-focus-ring); outline-offset: 0; }
  .thread .q { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .thread .time { flex: none; color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .popover .empty { padding: var(--space-3) var(--space-2); margin: 0; }
  .note { color: var(--color-label-secondary); margin: 0 0 var(--space-3); }
  .link { border: 0; background: none; color: var(--color-accent-text); font: inherit; padding: 0; cursor: pointer; }
  .scroller { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
  .column, .ask { width: 100%; max-width: 720px; margin-inline: auto; }
  .landing { padding: var(--space-8) 0 var(--space-4); }
  .prompt { font: var(--weight-semibold) var(--text-title2) var(--font-system); margin: 0 0 var(--space-1); }
  .recent { display: flex; flex-direction: column; margin-top: var(--space-6); border: var(--border-width) solid var(--color-separator); border-radius: var(--radius-card); padding: var(--space-1); }
  .all { margin-top: var(--space-2); }
  .ask { flex: none; padding-top: var(--space-3); }
  .ask .note { margin: 0; padding: var(--space-3); text-align: center; border: var(--border-width) solid var(--color-separator); border-radius: var(--radius-card); background: var(--color-card-bg); }
  .composer { display: flex; align-items: flex-end; gap: var(--space-2); padding: var(--space-2); border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-card); background: var(--color-card-bg); }
  .composer:focus-within { border-color: var(--color-accent); box-shadow: 0 0 0 var(--focus-ring-width) var(--color-focus-ring); }
  textarea { flex: 1; resize: none; user-select: text; -webkit-user-select: text; border: 0; outline: none; background: transparent; color: var(--color-label); font: inherit; line-height: var(--leading-body); padding: var(--space-1); margin: 0; }
  textarea:focus-visible { outline: none; }
  .hint { margin: var(--space-1) 0 0; text-align: center; color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .turns { user-select: text; -webkit-user-select: text; }
  @media (max-width: 830px) { header .lead { display: none; } }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); margin: 0; }
</style>
