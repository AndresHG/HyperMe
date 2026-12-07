<script lang="ts">
  // The quick sheet (spec 391, R-14 to R-28, R-44; docs/ux/quick-sheet-0-2.svg): the date and
  // Open in HyperMe, four tabs with their counts, and each tab's rows, drawn with Home's own
  // pieces (D-7) and dark in both appearances (R-15). Its data comes from the reads Home's pages
  // already make, with a limit, and nothing leaves the Mac (R-28). The panel never takes focus:
  // its keys come from Rust's card-keys tap as `sheet-key` events (R-25). The ask box (slice 4,
  // R-23, R-24) is the one thing that takes the keyboard: when clicked, or at once when the
  // shortcut opened the sheet (`ask`); Esc in it gives the keyboard back.
  import { onDestroy, onMount } from 'svelte';
  import { dayFormat } from '../../lib/format';
  import {
    commands,
    on,
    type ChatThread,
    type ChatTurn,
    type BoxPhase,
    type CloseOfferView,
    type Item,
    type SheetTab,
    type SheetToday,
    type TaskAction,
    type WaitingView,
  } from '../../lib/ipc';
  import Turn from '../../lib/pieces/ChatTurn.svelte';
  import DictationText from '../../lib/pieces/DictationText.svelte';
  import MeetingLine from '../../lib/pieces/MeetingLine.svelte';
  import TaskRow from '../../lib/pieces/TaskRow.svelte';
  import WaitingRow from '../../lib/pieces/WaitingRow.svelte';

  let { keys, ask = false, onclose }: { keys: string | null; ask?: boolean; onclose: () => void } = $props();

  /** Today's lines read at most: more than any sheet shows. */
  const TODAY_LIMIT = 20;
  /** The last ten dictations (R-21). */
  const DICTATIONS = 10;
  const TABS: { id: SheetTab; label: string }[] = [
    { id: 'today', label: 'Today' },
    { id: 'waiting', label: 'Waiting' },
    { id: 'chat', label: 'Chat' },
    { id: 'dictations', label: 'Dictations' },
  ];

  /** A tab's data: not read yet, read, or failed (design.md, failure modes). */
  type Load<T> = { state: 'none' } | { state: 'ready'; value: T } | { state: 'failed' };
  const none = { state: 'none' } as const;

  let ready = $state(false);
  let tab = $state<SheetTab>('today');
  let empty = $state<string[]>([]);
  let today = $state<Load<SheetToday>>(none);
  let waiting = $state<WaitingView[]>([]);
  let chat = $state<Load<{ thread: ChatThread | null; turns: ChatTurn[] }>>(none);
  let dictations = $state<Load<Item[]>>(none);
  let selected = $state(-1);
  // Tasks marked done while this sheet is open, newest last: ⌘Z takes back the newest (R-18).
  let undo: number[] = [];
  // A task action on its way: ↵ again meanwhile does nothing, so a fast double ↵ never acts
  // twice (review of PR 425).
  let busy = false;
  let note = $state('');
  // The last note that is news, not a failure: any other note is an error, shown in red (D-17).
  let calm = $state('');
  const failed = $derived(note !== '' && note !== calm);
  const say = (text: string) => {
    calm = text;
    note = text;
  };
  // "Close … in GitHub too?" after Done on a mirrored issue, asked in the note line (owner,
  // 4 December 2026, R-18): ↵ or Yes closes it there; any other key, a tab switch or closing the
  // sheet leaves the offer unanswered and the issue open. Never answered No for the owner.
  let offer = $state<CloseOfferView | null>(null);
  // ↵ answers the offer only once it has been on screen this long, and never when a key came
  // while Done was running: that offer is click-only (review of PR 446). A ↵ too early is
  // swallowed, never taken as Done on the next row.
  const OFFER_ARM_MS = 400;
  let offerAt = 0;
  let offerKeys = $state(false);
  let keyedWhileActing = false;

  // The ask box (R-23, R-24). `boxed`: it has the cursor, so the panel is key and no sheet key
  // acts. `fresh`: New was pressed on the Chat tab, so the next question starts a thread.
  const ASK_PLACEHOLDER = 'Ask Hyper or give a command';
  let askField = $state<HTMLInputElement | null>(null);
  let draft = $state('');
  let askStatus = $state('');
  // Where the box's dictation is (`sheet_panel::BoxPhase`): listening, its microphone shows the
  // recording colour (R-16); writing, its words are not in the box yet; working, a question or
  // command spoken into it still runs.
  let phase = $state<BoxPhase>('idle');
  const listening = $derived(phase === 'listening');
  const working = $derived(phase === 'writing' || phase === 'working');
  let boxed = $state(false);
  let fresh = $state(false);
  let sending = false;
  // The question on its way and its answer so far, shown as the Chat tab's last turn until the
  // thread is read again.
  let pending = $state<{ question: string; answer: string | null; thread: number | null } | null>(null);
  let pointerDown = false;
  let escaping = false;

  const date = dayFormat.format(new Date());
  const held = $derived(keys === 'held');
  const hint = $derived(keys === 'click' ? 'Click to choose' : keys === 'unavailable' ? 'Keys need Accessibility · click' : '');
  // The note line has something to say, so it takes room above the box (D-17, 3A).
  const speaking = $derived(Boolean(offer || note || hint));
  let noteLine = $state<HTMLElement | null>(null);
  // When the line takes room the rows' area shrinks: the selected row stays in view.
  $effect(() => {
    if (speaking && selected >= 0) {
      requestAnimationFrame(() => noteLine?.closest('#sheet')?.querySelector('.content .sel')?.scrollIntoView({ block: 'nearest' }));
    }
  });
  const lines = $derived(today.state === 'ready' ? today.value.page.lines : []);
  const items = $derived(dictations.state === 'ready' ? dictations.value : []);
  const counts = $derived<Record<SheetTab, number>>({
    today: today.state === 'ready' ? today.value.count : 0,
    waiting: waiting.length,
    chat: 0,
    dictations: 0,
  });
  /** How many rows ↑ and ↓ move through on the tab shown. */
  const rows = $derived(tab === 'today' ? lines.length : tab === 'waiting' ? waiting.length : tab === 'dictations' ? items.length : 0);
  const emptyLine = (t: SheetTab) => empty[TABS.findIndex((x) => x.id === t)] ?? '';

  async function readToday() {
    try {
      today = { state: 'ready', value: await commands.sheetToday(TODAY_LIMIT) };
    } catch {
      today = { state: 'failed' };
    }
  }

  async function readChat() {
    try {
      const [thread] = await commands.chatThreads(null, 1);
      chat = { state: 'ready', value: { thread: thread ?? null, turns: thread ? await commands.chatTurns(thread.id) : [] } };
    } catch {
      chat = { state: 'failed' };
    }
  }

  async function readDictations() {
    try {
      dictations = { state: 'ready', value: await commands.homePage(null, DICTATIONS) };
    } catch {
      dictations = { state: 'failed' };
    }
  }

  /** Reads the tab's data again as it is shown (R-28). */
  function read(t: SheetTab) {
    if (t === 'today') return readToday();
    if (t === 'waiting') return commands.homeWaiting().then((w) => (waiting = w)).catch(() => {});
    if (t === 'chat') return readChat();
    return readDictations();
  }

  function show(t: SheetTab) {
    offer = null;
    tab = t;
    selected = -1;
    read(t);
  }

  async function act(id: number, action: TaskAction, value: string | null = null) {
    if (busy) return;
    busy = true;
    offer = null;
    keyedWhileActing = false;
    try {
      const asked = await commands.tasksAct(id, action, value);
      if (action === 'done') {
        undo.push(id);
        offer = asked;
        offerAt = performance.now();
        offerKeys = !keyedWhileActing;
        say(asked ? '' : 'Done · ⌘Z to undo');
      }
    } catch (e) {
      note = String(e);
    }
    await readToday();
    selected = Math.min(selected, lines.length - 1);
    busy = false;
  }

  /** Yes to the offer: the issue is closed in GitHub, through the command Home's Today uses. */
  async function closeAtSource(asked: CloseOfferView) {
    offer = null;
    await commands.tasksCloseAtSource(asked.task, true).then(say, (e) => (note = String(e)));
  }

  async function undoDone() {
    const id = undo.at(-1);
    if (id === undefined || busy) return;
    busy = true;
    try {
      await commands.tasksAct(id, 'undone', null);
      // Taken off the list only once it is undone, so a failed ⌘Z can be tried again.
      undo.pop();
      note = '';
    } catch (e) {
      note = String(e);
    }
    await readToday();
    busy = false;
  }

  function review(item: WaitingView) {
    commands.sheetReview(item.review).catch((e) => (note = String(e)));
  }

  async function copy(item: Item) {
    await commands.homeCopy(item.id).then(() => say('Copied')).catch((e) => (note = String(e)));
  }

  async function paste(item: Item) {
    try {
      const outcome = await commands.homePaste(item.id);
      say(outcome.notice ?? (outcome.pasted ? 'Pasted' : 'Copied'));
    } catch (e) {
      note = String(e);
    }
  }

  /** Open in HyperMe ⌘↑ (R-27): Home at the same place, then the sheet closes. */
  async function popOut(t: SheetTab = tab, thread: number | null = null) {
    await commands.sheetPopOut(t, thread).catch(() => {});
    onclose();
  }

  /** ↵: the selected row's main action; ⌘↵: its second (R-25). */
  function main(second: boolean) {
    const line = lines[selected];
    const wait = waiting[selected];
    const item = items[selected];
    if (tab === 'today' && line && !second) act(line.id, 'done');
    else if (tab === 'waiting' && wait && !second) review(wait);
    else if (tab === 'dictations' && item) (second ? paste : copy)(item);
  }

  function key(k: string) {
    // While the box has the cursor no sheet key acts (AC-10); Rust lets them go as well.
    if (boxed) return;
    commands.sheetTouched();
    if (busy) keyedWhileActing = true;
    // While the offer is asked, an armed ↵ answers it and an early one is swallowed; any other
    // key leaves it unanswered and does its own job.
    if (offer) {
      if (k === 'enter') {
        if (offerKeys && performance.now() - offerAt >= OFFER_ARM_MS) closeAtSource(offer);
        return;
      }
      offer = null;
    }
    if (k === 'up') selected = rows ? Math.max(0, selected - 1) : -1;
    else if (k === 'down') selected = rows ? Math.min(rows - 1, selected + 1) : -1;
    // While the box's dictation runs, ↵ and ⌘↵ never act on the selected row; ↵ while it
    // listens ends it, as in the box (R-23).
    else if ((k === 'enter' || k === 'cmd-enter') && dictating()) {
      if (k === 'enter' && listening) dictate();
    }
    else if (k === 'enter' || k === 'cmd-enter') main(k === 'cmd-enter');
    else if (k === 'undo') undoDone();
    else if (k === 'pop-out') popOut(tab, tab === 'chat' && chat.state === 'ready' ? (chat.value.thread?.id ?? null) : null);
    else if (k === 'escape') {
      // Esc cancels a dictation into the box first, rather than the close ending it, which
      // would keep its words on the clipboard; the close waits, so the engine gets Esc before
      // the close's key-up (review of the microphone).
      if (listening) commands.sheetAskDictate(true).catch(() => {}).finally(onclose);
      else onclose();
    }
    else if (k.startsWith('tab-')) {
      const t = TABS[Number(k.slice(4)) - 1];
      if (t) show(t.id);
    }
  }

  /** The thread a question continues: the one the Chat tab shows, unless New was pressed. */
  function continuing(): number | null {
    if (tab !== 'chat' || fresh || chat.state !== 'ready') return null;
    return chat.value.thread?.id ?? null;
  }

  /** ↵ in the box (R-23): through the router as if said after the name. A question shows on the
   * Chat tab and streams there; a command's card takes the sheet's place (Rust). */
  async function send() {
    const text = draft.trim();
    if (!text || sending) return;
    sending = true;
    note = '';
    const thread = continuing();
    const from = tab;
    try {
      // Shown at once on the Chat tab, in case it is a question; a command replaces the sheet.
      const asked = commands.sheetAsk(thread, text);
      draft = '';
      pending = { question: text, answer: null, thread };
      if (tab !== 'chat') show('chat');
      const outcome = await asked;
      if (outcome.kind === 'thread') {
        fresh = false;
        await readChat();
      }
      pending = null;
    } catch (e) {
      // Nothing was asked: the words stay to try again, the tab it was asked from comes back,
      // and the note says why.
      pending = null;
      draft = text;
      if (from !== tab) show(from);
      note = String(e);
    }
    sending = false;
  }

  /** The box was pressed: it takes the cursor, and Rust makes the panel key (R-24). */
  function takeCursor() {
    boxed = true;
    commands.sheetAskFocus().catch((e) => (note = String(e)));
  }

  /** The box let go of the cursor (Esc, or a press elsewhere on the sheet): the keyboard goes
   * back to the app in front once the press is over, so the press itself still lands here. */
  function letGo() {
    // Only Esc tells Rust the last key was the box's own (its keys then come back held).
    const escape = escaping;
    escaping = false;
    if (!boxed) return;
    boxed = false;
    const release = () => commands.sheetAskRelease(escape).catch(() => {});
    if (pointerDown) window.addEventListener('pointerup', release, { once: true });
    else release();
  }

  /** A click on the box's microphone (R-16, R-23): Rust starts the box's dictation, the box
   * taking the cursor, or ends the one it started, as releasing the key would. Its words arrive
   * as `ask-text` and are sent only on ↵. */
  // `inFlight`: a click on its way; a fast double click is one click, so Rust never sees two
  // starts. `awaitingPhase`: a dictation it started has had no `ask-phase` yet (every start ends
  // in one, idle at the latest), so a ↵ before it listens sends nothing. `phases` counts the
  // phases, so one that came before the click's answer counts.
  let inFlight = false;
  let awaitingPhase = false;
  let phases = 0;
  /** The box's dictation runs or is about to: ↵ neither sends the box nor acts on a row. */
  function dictating() {
    return listening || working || inFlight || awaitingPhase;
  }
  async function dictate() {
    touched();
    if (inFlight) return;
    inFlight = true;
    const seen = phases;
    try {
      if (await commands.sheetAskDictate(false)) {
        awaitingPhase = phases === seen;
        boxed = true;
        askField?.focus();
      }
    } catch (e) {
      // Refused: Rust gave back only a cursor it took itself, so the box stays as it was.
      note = String(e);
    }
    inFlight = false;
  }

  function askKeys(e: KeyboardEvent) {
    touched();
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      // A held ↵ repeats: only its first press counts, so the press that ended a dictation
      // never sends its words once they land (review of PR 551).
      if (e.repeat) return;
      // ↵ while the box's dictation listens ends it, as a second click on the microphone would,
      // and sends nothing; its words land in the box and wait for another ↵. While a click is
      // on its way, the words are being written or a question spoken into the box runs, ↵ waits
      // rather than sending the box without them (R-23; owner, 5 December 2026, "Stop, words
      // in box").
      if (listening) dictate();
      else if (!dictating()) send();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      // Esc cancels a dictation into the box (Rust does nothing when none runs), then lets go.
      commands.sheetAskDictate(true).catch(() => {});
      escaping = true;
      askField?.blur();
    }
  }

  // Opened by the shortcut, once Rust says the box has the cursor (the panel is key): the cursor
  // goes in the box (R-6). Only once per sheet.
  let asked = false;
  $effect(() => {
    if (ask && ready && !asked) {
      asked = true;
      boxed = true;
      requestAnimationFrame(() => askField?.focus());
    }
  });

  // A move or press on the sheet keeps it open for two more quiet minutes (R-26); at most one
  // touch a second reaches Rust.
  let touchedAt = 0;
  function touched() {
    const now = Date.now();
    if (now - touchedAt < 1000) return;
    touchedAt = now;
    commands.sheetTouched();
  }

  onMount(() => {
    const off = on('sheet-key', key);
    // A dictation while the box has the cursor: its words, and how it goes (R-23).
    const offText = on('ask-text', (text) => (draft = draft.trim() ? `${draft.trimEnd()} ${text}` : text));
    // The status is the box's placeholder; with words already in the box, it shows after them
    // in the field (D-17, 3A).
    const offStatus = on('ask-status', (status) => (askStatus = status));
    const offPhase = on('ask-phase', (next) => {
      phase = next;
      phases += 1;
      awaitingPhase = false;
    });
    // An answer streaming for the question asked from the box (R-23): only for its own thread
    // when it continues one, so an answer asked from Home never lands here.
    const offProgress = on('chat://progress', ([thread, text]) => {
      // A new thread takes the id of its first progress, and only that thread streams here.
      if (pending && (pending.thread === null || pending.thread === thread)) pending = { ...pending, thread, answer: text };
    });
    const down = () => (pointerDown = true);
    const up = () => (pointerDown = false);
    window.addEventListener('pointerdown', down, true);
    window.addEventListener('pointerup', up, true);
    // The panel stopped being key some other way (⌘Tab to another app): the box lets go too, so
    // the next dictation is pasted where the user now is (review of PR 461).
    const away = () => askField?.blur();
    window.addEventListener('blur', away);
    commands
      .sheetOpen(TODAY_LIMIT)
      .then((opened) => {
        empty = opened.empty;
        waiting = opened.waiting;
        today = opened.today ? { state: 'ready', value: opened.today } : { state: 'failed' };
        tab = opened.tab;
        ready = true;
        // The sheet's first frame with content, for the live check (R-32); Rust writes a mark
        // only while measuring.
        requestAnimationFrame(() => requestAnimationFrame(() => commands.pillDrawn('sheet')));
        if (tab === 'chat' || tab === 'dictations') read(tab);

      })
      // Refused or unreadable: nothing to show.
      .catch(() => onclose());
    return () => {
      for (const o of [off, offText, offStatus, offPhase, offProgress]) o.then((u) => u());
      window.removeEventListener('pointerdown', down, true);
      window.removeEventListener('pointerup', up, true);
      window.removeEventListener('blur', away);
    };
  });

  // However it closes, Rust keeps the tab it closed on (R-14).
  onDestroy(() => {
    if (ready) commands.sheetClosed(tab).catch(() => {});
  });
</script>

{#if ready}
  <!-- Pointer moves only keep the sheet open; nothing is chosen by them. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div id="sheet" class="scheme-dark" aria-label="Quick sheet" onpointermove={touched} onpointerdown={touched}>
    <header>
      <span class="date">{date}</span>
      <button class="pop" onclick={() => key('pop-out')}>Open in HyperMe{#if held}<kbd>⌘↑</kbd>{/if}</button>
    </header>
    <!-- The tabs drawn as Home's segmented control (D-17, 1A). -->
    <div class="tabs">
      <div class="segments" role="tablist">
        {#each TABS as t (t.id)}
          <button role="tab" class="tab" aria-selected={tab === t.id} onclick={() => show(t.id)}
            >{t.label}{#if counts[t.id]}<span class="count">{counts[t.id]}</span>{/if}</button
          >
        {/each}
      </div>
    </div>
    <!-- Every text on the date's edge (D-17, 2A): a row's own inset puts its text there, and the
         chat turns, which have none, keep the sheet's. -->
    <div class="content" class:chat={tab === 'chat'} role="tabpanel">
      {#if tab === 'today'}
        {#if today.state === 'failed'}
          <p class="unread">Could not load <button onclick={readToday}>Retry</button></p>
        {:else if today.state === 'ready'}
          {@const page = today.value.page}
          {#if page.meetings[0]}
            <MeetingLine meeting={page.meetings[0]} next onjoin={(link) => commands.tasksOpenMeeting(link).catch((e) => (note = String(e)))} />
          {/if}
          <div class="list">
            {#each page.lines as line, i (line.id)}
              <TaskRow {line} actions={['done']} selected={i === selected} act={(action, value) => act(line.id, action, value)} />
            {/each}
          </div>
          {#if !page.lines.length && !page.done_today}<p class="empty">{emptyLine('today')}</p>{/if}
          {#if page.done_today}<p class="done-line">{page.done_today} done</p>{/if}
        {/if}
      {:else if tab === 'waiting'}
        <div class="list">
          {#each waiting as item, i (i)}
            <WaitingRow {item} selected={i === selected} onreview={() => review(item)} />
          {:else}
            <p class="empty">{emptyLine('waiting')}</p>
          {/each}
        </div>
      {:else if tab === 'chat'}
        {#if chat.state === 'failed'}
          <p class="unread">Could not load <button onclick={readChat}>Retry</button></p>
        {:else if chat.state === 'ready'}
          {#if chat.value.thread && !fresh}
            {#each chat.value.turns as t (t.id)}
              <Turn
                question={t.question}
                answer={t.answer ?? null}
                failed={t.state === 'failed' ? (t.message ?? 'The answer failed') : null}
                pending={t.state === 'asking'}
                plain={t.mail}
                onlink={(href) => commands.chatOpenLink(href, chat.state === 'ready' ? (chat.value.thread?.id ?? null) : null).catch((e) => (note = String(e)))}
              />
            {/each}
          {/if}
          {#if pending}
            <Turn
              question={pending.question}
              answer={pending.answer}
              pending
              plain={chat.value.turns.some((t) => t.mail)}
              onlink={(href) => commands.chatOpenLink(href, chat.state === 'ready' ? (chat.value.thread?.id ?? null) : null).catch((e) => (note = String(e)))}
            />
          {/if}
          {#if chat.value.thread}
            <div class="chat-links">
              <button class="older" onclick={() => popOut('chat', null)}>Older chats in HyperMe</button>
              {#if !fresh && !pending}<button class="new" onclick={() => (fresh = true)}>New</button>{/if}
            </div>
          {:else if !pending}
            <p class="empty">{emptyLine('chat')}</p>
          {/if}
        {/if}
      {:else if dictations.state === 'failed'}
        <p class="unread">Could not load <button onclick={readDictations}>Retry</button></p>
      {:else if dictations.state === 'ready'}
        <div class="list">
          {#each dictations.value as item, i (item.id)}
            <!-- A click copies (R-21); ↵ does the same from the keys. -->
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <div class="dictation" class:sel={i === selected} onclick={(e) => !(e.target as Element).closest('button') && copy(item)}>
              <DictationText {item} line />
              {#if item.state === 'failed'}<button class="retry" onclick={() => commands.homeRetry(item.id).catch((e) => (note = String(e)))}>Retry</button>{/if}
            </div>
          {:else}
            <p class="empty">{emptyLine('dictations')}</p>
          {/each}
        </div>
      {/if}
    </div>
    <div class="bottom">
      <!-- The note line, above the box; it takes room only when it has something (D-17, 3A), but
           stays in the page so its live note is announced (review of PR 529). -->
      <footer bind:this={noteLine} class:quiet={!speaking}>
        {#if offer}
          <!-- The offer's question is the app's own words around the issue's name: plain text. -->
          <span class="note ask" aria-live="polite">{offer.question}</span>
          <button class="yes" onclick={() => offer && closeAtSource(offer)}>Yes{#if held && offerKeys}<kbd>↵</kbd>{/if}</button>
        {:else}
          <span class="note" class:error={failed} aria-live="polite">{note}</span>
        {/if}
        {#if hint}<span class="hint">{hint}</span>{/if}
      </footer>
      <!-- The ask box, on every tab (QS-1, R-23). It takes the keyboard only when pressed, or when
           the shortcut opened the sheet (R-24). A dictation's status shows after the words. -->
      <div class="ask-row">
        <div class="field">
          <input
            bind:this={askField}
            bind:value={draft}
            class="ask-box"
            type="text"
            placeholder={askStatus || ASK_PLACEHOLDER}
            aria-label="Ask Hyper"
            autocomplete="off"
            spellcheck="false"
            onpointerdown={takeCursor}
            onblur={letGo}
            onkeydown={askKeys}
          />
          <span class="status" aria-live="polite">{askStatus && draft.trim() ? askStatus : ''}</span>
          <!-- R-16: the microphone dictates into the box. A press keeps the cursor where it is, so
               a second click ends the dictation without the box letting go. Not in the Tab
               order: Tab would take the cursor out of the box; the hotkey is the keyboard's way. -->
          <button
            class="mic"
            class:live={listening}
            type="button"
            tabindex="-1"
            aria-label="Dictate"
            aria-pressed={listening}
            onpointerdown={(e) => e.preventDefault()}
            onmousedown={(e) => e.preventDefault()}
            onclick={dictate}
          >
            <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="5.5" y="1.5" width="5" height="8.5" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.5" /><path d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  /* Dark in both appearances (R-15), with the pill's card radius; Home's pieces inside take the
     dark values from the `scheme-dark` scope (tokens.css). macOS draws the panel's shadow. */
  #sheet {
    color-scheme: dark;
    width: 100%; height: 100%; display: flex; flex-direction: column; overflow: hidden;
    border-radius: var(--radius-sheet); background: var(--color-content-bg);
    box-shadow: inset 0 0 0 1px var(--color-separator); color: var(--color-label);
    font: var(--text-body) var(--font-system);
    /* It rises from the bubble with the one spring (R-15); the panel took its size first. */
    transform-origin: bottom center;
    animation: rise var(--duration) var(--easing);
  }
  @keyframes rise { from { transform: translateY(8px) scale(0.96); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) {
    /* Reduce motion: a short cross-fade instead of the spring. */
    #sheet { animation: fade 120ms linear; }
    @keyframes fade { from { opacity: 0; } }
  }
  header { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-4) 0; }
  .date { flex: 1; min-width: 0; font: var(--weight-semibold) var(--text-title3) var(--font-system); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  button { font: inherit; color: inherit; }
  .pop, .older { flex: none; border: 0; background: none; padding: 0; color: var(--color-accent-text); font-size: var(--text-callout); }
  kbd { font: inherit; opacity: 0.7; margin-left: var(--space-1); }
  /* D-17, 1A: Home's segmented control (lib/ui/Segmented.svelte) with the same tokens; it is a
     radio group, so its look is copied, not the component. No hover fill, as on macOS. The
     count is plain, in its label's colour. */
  .tabs { display: flex; padding: var(--space-3) var(--space-4); border-bottom: 1px solid var(--color-separator); }
  .segments { display: inline-flex; min-width: 0; padding: var(--segment-inset); gap: var(--segment-inset); border-radius: var(--radius-control); background: var(--color-fill); }
  .tab { display: flex; align-items: center; justify-content: center; gap: var(--space-1); height: calc(var(--control-height) - 2 * var(--segment-inset)); padding: 0 var(--space-3); border: 0; border-radius: var(--radius-small); background: none; color: var(--color-label-secondary); font-size: var(--text-body); white-space: nowrap; }
  .tab[aria-selected='true'] { background: var(--color-control-bg); box-shadow: var(--shadow-card); color: var(--color-label); font-weight: var(--weight-medium); }
  .tab:focus-visible { outline: var(--focus-ring-width) solid var(--color-focus-ring); }
  .count { font-size: var(--text-caption); }
  /* D-17, 2A: 8 pt here and a row's own 8 pt put every text 16 pt in, on the date's edge. */
  .content { flex: 1; min-height: 0; overflow-y: auto; padding: var(--space-2); }
  .content.chat { padding: var(--space-2) var(--space-4); }
  .content.chat .empty, .content.chat .unread { margin-inline: 0; }
  .list { display: flex; flex-direction: column; gap: var(--space-1); }
  .empty, .done-line { margin: var(--space-3) var(--space-2) 0; color: var(--color-label-secondary); }
  .unread { display: flex; align-items: center; gap: var(--space-2); margin: var(--space-3) var(--space-2) 0; color: var(--color-label-secondary); }
  .unread button, .retry { flex: none; font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); }
  .retry { align-self: center; color: var(--color-orange-text); }
  .dictation { display: grid; grid-template-columns: 44px minmax(0, 1fr) auto; column-gap: var(--space-3); align-items: start; padding: var(--space-2); border-radius: var(--radius-control); }
  .dictation:hover { background: var(--color-hover); }
  .dictation.sel { background: var(--color-accent-soft); }
  /* D-17, 3A and 4A: the note line sits above the box and shows only when it has something;
     an error is red on up to two lines, the hint readable. */
  .bottom { border-top: 1px solid var(--color-separator); }
  footer { display: flex; align-items: center; gap: var(--space-2); box-sizing: content-box; min-height: var(--control-height); padding: var(--space-1) var(--space-4); font-size: var(--text-subheadline); line-height: var(--leading-subheadline); color: var(--color-label-secondary); }
  .note { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .note.error { color: var(--color-red-text); white-space: normal; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .hint { flex: none; }
  .ask { color: var(--color-label); }
  .chat-links { display: flex; align-items: center; justify-content: space-between; margin-top: var(--space-3); }
  .new { flex: none; height: var(--control-height-small); padding: 0 var(--space-2); border: 1px solid var(--color-control-border); border-radius: var(--radius-control); background: var(--color-control-bg); color: var(--color-label); font-size: var(--text-callout); }
  .ask-row { padding: var(--space-2) var(--space-4); }
  footer.quiet { height: 0; min-height: 0; padding-block: 0; overflow: hidden; }
  footer:not(.quiet) + .ask-row { padding-top: 0; }
  /* A 28 pt field, as a macOS search field; the dictation's status sits after the words. */
  .field { display: flex; align-items: center; gap: var(--space-2); height: var(--control-height-large); padding: 0 var(--space-1) 0 var(--space-3); box-sizing: border-box; border: 1px solid var(--color-control-border); border-radius: var(--radius-control); background: var(--color-fill); }
  .field:focus-within { border-color: var(--color-accent); box-shadow: 0 0 0 var(--focus-ring-width) var(--color-focus-ring); }
  input.ask-box { flex: 1; min-width: 0; height: 100%; padding: 0; border: 0; background: none; color: var(--color-label); font: inherit; }
  input.ask-box:focus { outline: none; }
  input.ask-box::placeholder { color: var(--color-label-secondary); }
  .status { flex: none; color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  /* D-17, 3A: a 16 pt glyph in a 20 pt button, the recording colour while the box listens. */
  .mic { flex: none; display: grid; place-items: center; width: var(--control-height-small); height: var(--control-height-small); border: 0; border-radius: var(--radius-small); padding: 0; background: none; color: var(--color-label-secondary); }
  .mic svg { display: block; width: 16px; height: 16px; }
  .mic.live { color: var(--color-recording); }
  .mic:hover { background: var(--color-hover); }
  .mic:active { background: var(--color-pressed); }
  .mic:focus-visible { outline: var(--focus-ring-width) solid var(--color-focus-ring); }
  .yes { flex: none; font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-accent-soft); color: var(--color-accent-text); }
</style>
