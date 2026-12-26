<script lang="ts">
  // The page of one meeting (specs/1293-meetings, R-21, R-31 to R-38, R-42, R-54, R-55): recording,
  // then what was done with it, the notes and the text. Everything a meeting holds is what people
  // said, so it is only ever drawn as text, never as HTML.
  import { onDestroy, onMount } from 'svelte';
  import { commands, on, type MeetingLine, type MeetingPage, type NotesButton } from '../lib/ipc';
  import LiveText from '../lib/pieces/LiveText.svelte';
  import MeetingItem from '../lib/pieces/MeetingItem.svelte';
  import MeetingQuotes from '../lib/pieces/MeetingQuotes.svelte';
  import { Button, Card, Sheet, Switch } from '../lib/ui';
  import { clock, dayLabel, duration, timeFormat } from '../lib/format';
  import { sheet } from './settings.svelte';

  let { id }: { id: string } = $props();

  const WHO: Record<string, string> = { me: 'Me', them: 'Others', room: 'Room' };
  // What a press came to, when it did not run.
  const ENDS: Record<string, string> = {
    already_running: 'It is already running.',
    other_button: 'Your settings changed, so nothing was sent. Look at who would read it now.',
    nothing_to_read: 'There is nothing to read.',
    no_recognizer: 'The recognizer for this language is not on this Mac yet.',
    kept_notes: 'The new notes left out as much or more, so the ones you had stay.',
    not_changed: 'The language could not be changed now.',
  };
  const LANGUAGES: Record<string, string> = { es: 'Spanish', en: 'English' };
  const NO_SERVER = 'Only a server on this Mac may read this meeting, and none is chosen for the notes. Choose one in Settings.';
  const NO_OTHER = 'To use another service here, choose it in Settings, for Voice commands or as the Language model.';
  const NO_OTHER_HERE = 'Only a server on this Mac may read this meeting, and no other one is chosen.';
  const CHANGED = 'The notes changed since this page showed them, so nothing was done.';

  let view = $state.raw<MeetingPage | null>(null);
  let failed = $state('');
  let notice = $state('');
  let notesOn = $state(false);
  let now = $state(Date.now());
  // The step this page started and waits for: no other press until it ends.
  let busy = $state<'' | 'read' | 'notes'>('');
  // The same, until the store answers after the press: from then on it says where the steps are.
  let pressed = $state<'' | 'read' | 'notes'>('');
  let stopping = $state(false);
  // Live text, only after a press for this meeting.
  let liveFor = $state('');
  // The question on screen: a plain delete, or the one after Stop and delete.
  let asking = $state<'' | 'delete' | 'stopped'>('');
  // An answer to it is on its way.
  let answering = false;
  // One action on a line at a time, so a double click accepts once.
  let acting = $state(false);
  let removed = $state<{ id: number; text: string }[]>([]);
  let shownTurn = $state<number | null>(null);
  let keepButton = $state<HTMLButtonElement>();

  const recording = $derived(view?.state === 'recording');
  const closed = $derived(!!view && !recording && view.state !== 'cut');
  const read = $derived(view?.steps.find((s) => s.step === 'read'));
  const notes = $derived(view?.steps.find((s) => s.step === 'notes'));
  const reading = $derived(pressed === 'read' || read?.state === 'running');
  const making = $derived(pressed === 'notes' || notes?.state === 'running');
  const ofKind = (kind: string) => view?.lines.filter((l) => l.kind === kind) ?? [];
  const summary = $derived(ofKind('summary'));
  const decisions = $derived(ofKind('decision'));
  const open = $derived(ofKind('open'));
  const mine = $derived(open.filter((l) => l.mine));
  const others = $derived(open.filter((l) => !l.mine));
  const here = (turn: number) => view?.turns.some((t) => t.id === turn);
  const lastRemoved = $derived(removed.at(-1));
  const otherLanguage = $derived(view?.language === 'es' ? 'en' : 'es');

  // The last try heard the sound to its end and found no words, and the text shown is of one before.
  const noWords = $derived(read?.state === 'failed' && !!view?.tried_in && view.turns.length > 0);
  const readProblem = $derived.by(() => {
    if (!view || reading || read?.state === 'done' || read?.state === 'empty') return '';
    const kept = view.never_read && view.has_sound ? ' Its sound is kept until you delete the meeting.' : '';
    if (noWords) return `Read in ${LANGUAGES[view.tried_in]}, the sound gave no words. The text of before stays.`;
    if (read?.state === 'failed') return `The sound could not be read.${kept}`;
    if (view.not_read) return `The recognizer on this Mac was not ready, so the sound has not been read.${kept}`;
    return view.turns.length ? `The sound has not been read in ${LANGUAGES[view.language]} yet.` : 'The sound has not been read yet.';
  });

  const whose = (side: string) => (side === 'me' ? 'Your side' : side === 'them' ? "The others' side" : 'The room');

  // What the try that failed found, one sentence each. It speaks of the sound and never of the
  // text, which may be there from a reading before.
  const tried = $derived.by(() => {
    if (!view || !readProblem) return [];
    // `readProblem` has said it already when there was never a text.
    const kept = !view.has_sound || view.never_read ? '' : ' Its sound is kept.';
    return view.tried.flatMap(({ side, had }) => {
      if (had === 'sound_no_words') return [`${whose(side)} has sound, but no words were found in it.${kept}`];
      return had === 'no_file' ? [`${whose(side)} has no sound file, or an empty one.`] : [];
    });
  });

  // What the text does not have, one sentence each. A side that was only silent needs none.
  const missing = $derived.by(() => {
    if (!view || !closed) return [];
    const { sides, gaps, has_sound } = view;
    const ofSides = sides.flatMap(({ side, had }) => {
      if (had === 'sound_no_words') return [`${whose(side)} had sound, but no words were found in it.${has_sound ? ' Its sound is kept.' : ''}`];
      if (had !== 'no_file') return [];
      const other = has_sound && sides.some((s) => s.side !== side && s.had !== 'no_file');
      const kept = side === 'me' ? " The others' sound is kept." : ' Your sound is kept.';
      return [`${whose(side)} is missing from the text, because its sound file is not there.${other ? kept : ''}`];
    });
    const ofGaps = gaps.map((g) => `${whose(g.side)} was not recorded from ${clock(g.from_ms)} to ${clock(g.to_ms)}.`);
    // Two gaps in the same second read the same: said once, since the sentence is also the key.
    return [...ofSides, ...ofGaps].filter((s, i, all) => all.indexOf(s) === i);
  });

  let latest = 0;
  // The last answer asked the question again, and an update waits until this page is left.
  let again = false;
  async function load() {
    const asked = ++latest;
    const meeting = id;
    try {
      const answer = await commands.meetingsPage(meeting);
      if (left && answer.asks_again) return void goOn(meeting);
      if (asked !== latest) return;
      again = answer.asks_again;
      view = answer;
      pressed = '';
      notesOn = answer.notes_by_themselves;
      failed = '';
      // Left open by the last run (R-21). After an answer that failed, its notice shows first.
      if (answer.asks_again && !asking && !answering && !stopping && !busy && !notice) asking = 'stopped';
    } catch (e) {
      if (asked !== latest) return;
      // Gone, perhaps: its words do not stay on screen.
      view = null;
      failed = String(e);
    }
  }

  const listening = on('home://refresh', (target) => {
    if (target === 'meetings') load();
  });
  let left = false;
  onDestroy(() => {
    left = true;
    void listening.then((stop) => stop());
    // Leaving the question of Stop and delete deletes nothing: the steps go on as after Keep.
    // One asked again stays open. While an answer is on its way, `load` says it after that.
    if (asking === 'stopped' || (again && !answering)) void goOn();
  });
  onMount(() => void load());

  $effect(() => {
    if (!recording) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  // ---- While it records ----
  async function stop(thenAsk: boolean) {
    if (stopping) return;
    // Kept here: once the page is left, `id` is gone, and the steps would wait for good.
    const meeting = id;
    stopping = true;
    notice = '';
    try {
      // The recording is closed before the question shows (R-21).
      await commands.meetingsStop(meeting, thenAsk);
    } catch (e) {
      notice = String(e);
    }
    // Also after an error: a recorder that was late may still close it, and its steps wait for this.
    if (thenAsk && left) return void goOn(meeting);
    if (thenAsk) asking = 'stopped';
    stopping = false;
    await load();
  }

  async function switchNotes(value: boolean) {
    notesOn = value;
    notice = '';
    try {
      if (!(await commands.meetingsSwitchNotes(id, value))) notice = 'This could not be changed.';
    } catch (e) {
      notice = String(e);
    }
    await load();
  }

  // ---- Deleting ----
  async function remove() {
    answering = true;
    asking = '';
    notice = '';
    try {
      if (await commands.meetingsDelete(id)) {
        if (location.hash === `#meetings/${id}`) location.hash = 'meetings';
        return;
      }
    } catch (e) {
      notice = String(e);
    }
    // Still recorded, or it failed: the page stays, and says so.
    await load();
    answering = false;
  }

  // The question opens on Keep, so a stray Enter deletes nothing.
  $effect(() => {
    if (asking) keepButton?.focus();
  });

  // "Keep", Esc or a click outside the question. It also takes back a Delete that is not done.
  async function keep() {
    answering = true;
    asking = '';
    notice = '';
    await commands.meetingsKeep(id).catch((e) => (notice = String(e)));
    await load();
    answering = false;
  }

  const goOn = (meeting = id) => commands.meetingsGoOn(meeting).catch((e) => (notice = String(e)));

  // ---- The steps ----
  async function run(step: 'read' | 'notes', press: () => Promise<string>) {
    if (busy) return;
    busy = pressed = step;
    latest++; // An answer asked for before the press says nothing of it.
    notice = '';
    try {
      notice = ENDS[await press()] ?? '';
    } catch (e) {
      notice = String(e);
    }
    busy = pressed = '';
    await load();
  }
  const readAgain = () => run('read', () => commands.meetingsReadAgain(id));
  const changeLanguage = (to: string) => run('read', () => commands.meetingsChangeLanguage(id, to));
  // The press sends what the button named, for the meeting of this page.
  const makeNotes = (named: NotesButton) => run('notes', () => commands.meetingsMakeNotes(id, named));

  function pressLabel(button: NotesButton): string {
    const failed = notes?.state === 'failed' || notes?.state === 'too_long';
    if (notes?.state === 'failed' && notes.service === button.provider) return `Try again with ${button.name}`;
    // After a failure there may be no notes yet, whatever the text was then.
    const what = (notes?.older && !failed) || notes?.state === 'unmended' ? 'Make the notes again' : 'Make notes';
    return `${what} with ${button.name}`;
  }

  // ---- The lines of the notes ----
  /** Whether it was done; `null` when it could not be tried, or failed. */
  async function act(action: () => Promise<boolean>): Promise<boolean | null> {
    if (acting) return null;
    acting = true;
    notice = '';
    let done: boolean | null = null;
    try {
      done = await action();
      if (!done) notice = CHANGED;
    } catch (e) {
      notice = String(e);
    }
    await load();
    acting = false;
    return done;
  }

  async function take(line: MeetingLine) {
    if (await act(() => commands.meetingsRemove(line.id))) removed = [...removed, { id: line.id, text: line.text }];
  }

  async function undo() {
    if (!lastRemoved || acting) return;
    const { id: item } = lastRemoved;
    // After a failure it stays on offer. `false` says that there is nothing to put back.
    if ((await act(() => commands.meetingsPutBack(item))) === null) return;
    removed = removed.filter((r) => r.id !== item);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'z' || !e.metaKey || e.shiftKey || !lastRemoved || asking || sheet.open) return;
    if (e.target instanceof Element && e.target.closest('input, textarea')) return;
    e.preventDefault();
    undo();
  }

  function showTurn(turn: number) {
    shownTurn = turn;
    const row = document.getElementById(`turn-${turn}`);
    row?.scrollIntoView({ block: 'center' });
    row?.focus({ preventScroll: true });
  }

  // One of a reading before this one leads nowhere.
  const leads = (turn: number) => (here(turn) ? () => showTurn(turn) : undefined);
</script>

<svelte:window {onkeydown} />

{#snippet item(line: MeetingLine)}
  <li class="line" data-item={line.id}>
    <MeetingItem
      {line}
      {acting}
      {leads}
      accept={(title) => act(() => commands.meetingsAccept(id, line.id, title))}
      remove={() => take(line)}
      makeMine={() => act(() => commands.meetingsMakeMine(line.id))}
    />
  </li>
{/snippet}

<section id="page-meeting" aria-label={view?.title ?? 'Meeting'}>
  <button type="button" class="link back" onclick={() => (location.hash = 'meetings')}>‹ Meetings</button>
  {#if !view}
    {#if failed}
      <p class="error" role="alert">{failed}</p>
    {:else}
      <p class="empty">Opening the meeting…</p>
    {/if}
  {:else}
    <header>
      <div class="name">
        <h1>{view.title}</h1>
        <p class="lead">
          {dayLabel(view.started_ms)}, {timeFormat.format(new Date(view.started_ms))}{view.lasted ? ` · ${duration(view.lasted)}` : ''}
        </p>
      </div>
      {#if !recording}<Button onclick={() => (asking = 'delete')}>Delete…</Button>{/if}
    </header>

    {#if notice}<p class="notice" id="notice" role="status">{notice}</p>{/if}

    {#if recording}
      <Card>
        <div class="block" id="recording">
          <div class="now">
            <span class="dot" aria-hidden="true"></span>
            <strong>Recording</strong>
            <span class="clock">{clock(now - view.started_ms)}</span>
            <span class="gap"></span>
            {#if !view.to_delete}
              <Button variant="primary" disabled={stopping} onclick={() => stop(false)}>Stop</Button>
              <Button disabled={stopping} onclick={() => stop(true)}>Stop and delete</Button>
            {:else if !view.not_deleted}
              <Button onclick={keep}>Keep</Button>
            {/if}
          </div>
          {#if view.sign}<p class="facts">{view.sign}</p>{/if}
          {#if !view.to_delete}
            <label class="now">
              <span class="gap">Make the notes when it ends</span>
              <Switch bind:checked={() => notesOn, (value) => switchNotes(value ?? false)} disabled={!notesOn && view.switch_blocked !== ''} />
            </label>
          {/if}
          {#if view.not_deleted}
            <!-- Said below, with Delete and Keep. -->
          {:else if view.to_delete}
            <p role="status">This meeting will be deleted when the recording has stopped.</p>
          {:else if view.switch_blocked === 'no_server'}
            <p class="facts">{NO_SERVER}</p>
          {:else if view.switch_blocked === 'press'}
            <p class="facts">With your settings nobody reads the text by itself. You can press Make notes here after the call.</p>
          {/if}
          {#if !view.to_delete}
            <div>
              <Button onclick={() => (liveFor = liveFor === id ? '' : id)}>{liveFor === id ? 'Hide live text' : 'Show live text'}</Button>
            </div>
            {#if liveFor === id && !stopping}
              {#key id}<LiveText {id} who={WHO} />{/key}
            {/if}
          {/if}
        </div>
      </Card>
    {:else if view.state === 'cut'}
      <p class="notice">HyperMe closed before this recording ended.</p>
    {/if}
    {#if view.not_deleted}
      <div class="now" id="not-deleted">
        <p class="gap" role="status">This meeting could not be deleted yet.</p>
        <Button onclick={remove}>Delete</Button>
        <Button onclick={keep}>Keep</Button>
      </div>
    {/if}

    {#if closed}
      <div id="steps">
        {#if view.worthless}
          <div class="now" id="worthless">
            <p class="gap">{view.worthless === 'no_words' ? 'No words were found in this meeting.' : 'This meeting lasted under 20 seconds.'} You may not want to keep it.</p>
            <Button onclick={() => (asking = 'delete')}>Delete…</Button>
          </div>
        {/if}
        {#if reading}
          <p role="status">Reading the sound on this Mac…</p>
        {:else if readProblem}
          <div class="now" id="not-read">
            <p class="gap">{readProblem}</p>
            {#if !view.sound_gone}<Button disabled={busy !== ''} onclick={readAgain}>{noWords ? `Read it in ${LANGUAGES[view.language]} again` : read?.state === 'failed' ? 'Try again' : 'Read it now'}</Button>{/if}
          </div>
        {/if}
        {#each tried as sentence (sentence)}<p class="missing">{sentence}</p>{/each}
        {#if !reading && !view.sound_gone}
          <div class="now" id="language">
            <p class="gap facts">Language: {LANGUAGES[view.language]}</p>
            <Button size="small" disabled={busy !== ''} onclick={() => changeLanguage(otherLanguage)}>Read it in {LANGUAGES[otherLanguage]}</Button>
          </div>
        {/if}
        <!-- Above the notes: they were made without what is missing. -->
        {#each missing as sentence (sentence)}<p class="missing">{sentence}</p>{/each}
        {#if view.sound_left}
          <p class="facts">The sound of this meeting could not be deleted yet. HyperMe tries again every day. Its text and notes stay.</p>
        {:else if view.sound_gone}
          <p class="facts">The sound of this meeting is gone. Its text and notes stay.</p>
        {/if}

        {#if making}
          <p role="status">Making the notes…</p>
        {:else}
          {#if notes?.state === 'failed'}
            <p>Notes failed.</p>
          {:else if notes?.state === 'waiting' && view.notes_by_themselves && !view.button.length && !view.no_server && read?.state !== 'failed'}
            <p>The notes are made when the text is ready.</p>
          {:else if notes?.state === 'empty' && !notes.left_out && !view.worthless}
            <p>Nothing decided or left open was found.</p>
          {/if}
          {#if notes?.left_out}
            {@const lines = notes.left_out === 1 ? '1 line' : `${notes.left_out} lines`}
            {#if notes.state === 'unmended'}
              <p>Left out of the notes: {lines} that HyperMe could not match to the text. It could not get {notes.by} to correct the quotes.</p>
            {:else if notes.state === 'done' || notes.state === 'empty'}
              <p class="facts">Left out of the notes, because the text does not hold them: {lines}.</p>
            {:else}
              <!-- Of the notes made before: why is not known any more. -->
              <p class="facts">Left out of the notes: {lines}.</p>
            {/if}
          {/if}
          {#if !reading}
            {#if notes?.state === 'too_long'}
              <p>This call is more than {notes.by} takes in one request. Its text is kept.</p>
              {#if !view.button.length && !view.no_server}<p class="facts">{view.only_here ? NO_OTHER_HERE : NO_OTHER}</p>{/if}
            {/if}
            {#each view.button as button, n (button.provider + button.endpoint + button.model)}
              <Card>
                <div class="block make-notes">
                  <p>
                    {button.on_this_mac
                      ? `${button.name} (${button.model}), a server on this Mac, reads the text of this meeting.`
                      : `The text of this meeting, other people's words included, goes to ${button.name} (${button.model}).`}
                    {#if button.card_named}If you sent the others the message about transcribing, it named {button.card_named}.{/if}
                  </p>
                  <div><Button variant={n === 0 ? 'primary' : undefined} disabled={busy !== ''} onclick={() => makeNotes(button)}>{pressLabel(button)}</Button></div>
                </div>
              </Card>
            {/each}
            {#if view.no_server}<p id="no-server">{NO_SERVER}</p>{/if}
          {/if}
        {/if}
      </div>

      {#if summary.length}
        <h2>Summary</h2>
        <ul id="summary">
          {#each summary as line (line.id)}
            <li class="line"><p class="said">{line.text}</p><MeetingQuotes {line} {leads} /></li>
          {/each}
        </ul>
      {/if}
      {#if decisions.length}
        <h2>Decisions</h2>
        <ul id="decisions">
          {#each decisions as line (line.id)}
            <li class="line" data-item={line.id}>
              <p class="said">{line.text}</p>
              <MeetingQuotes {line} {leads} />
              <div class="actions"><Button size="small" variant="borderless" disabled={acting} onclick={() => take(line)}>Remove</Button></div>
            </li>
          {/each}
        </ul>
      {/if}
      {#if mine.length}
        <h2>Your open items</h2>
        <ul id="mine">
          {#each mine as line (line.id)}{@render item(line)}{/each}
        </ul>
      {/if}
      {#if others.length}
        <h2>Other open items</h2>
        <ul id="others">
          {#each others as line (line.id)}{@render item(line)}{/each}
        </ul>
      {/if}
      {#if lastRemoved}
        <p class="notice" id="removed" role="status">
          Removed: <q>{lastRemoved.text}</q>
          <button type="button" class="link" onclick={undo}>Undo ⌘Z</button>
        </p>
      {/if}
      {#if view.lines.length && notes?.by}<p class="facts">Notes by {notes.by}. Check them against the text.</p>{/if}

      {#if view.turns.length}
        <h2>Text</h2>
        <ol id="turns">
          {#each view.turns as t (t.id)}
            <li id={`turn-${t.id}`} tabindex="-1" class:shown={shownTurn === t.id}>
              <span class="clock">{clock(t.at)}</span>
              <span class="who">{WHO[t.side]}</span>
              <span class="words">{t.words}</span>
            </li>
          {/each}
        </ol>
      {/if}
    {/if}
  {/if}
</section>

<Sheet bind:open={() => asking !== '', (open) => !open && keep()} label="Delete meeting" size="alert">
  <h3>Delete this meeting?</h3>
  <p class="question">
    {asking === 'stopped' && !notice ? 'The recording has stopped. ' : ''}Its sound, text and notes are deleted, and this cannot be undone. To-dos you accepted stay.
  </p>
  <div class="answers">
    <Button bind:ref={keepButton} onclick={keep}>Keep</Button>
    <Button onclick={remove}>Delete meeting</Button>
  </div>
</Sheet>

<style>
  p, ul, ol, h3 { margin: 0; }
  .link { border: 0; background: none; color: var(--color-accent-text); font: inherit; padding: 0; cursor: pointer; }
  .back { margin-bottom: var(--space-3); }
  .name { min-width: 0; }
  h1, .said, .words, q { user-select: text; -webkit-user-select: text; overflow-wrap: anywhere; }
  h2 { margin: var(--space-6) 0 var(--space-2); }
  .notice { padding: var(--space-2) 0; color: var(--color-label-secondary); }
  .facts { color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .missing { color: var(--color-orange-text); }
  .block { display: flex; flex-direction: column; gap: var(--space-3); padding: var(--space-4); }
  .now { display: flex; align-items: center; gap: var(--space-3); }
  .gap { flex: 1; min-width: 0; }
  .dot { flex: none; width: 10px; height: 10px; border-radius: var(--radius-capsule); background: var(--color-recording); }
  .clock { flex: none; color: var(--color-label-secondary); font-variant-numeric: tabular-nums; }
  #steps { display: flex; flex-direction: column; gap: var(--space-2); }
  ul, ol { list-style: none; padding: 0; }
  .line { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-1); padding: var(--space-2) 0; }
  .line + :global(.line) { border-top: var(--border-width) solid var(--color-separator); }
  .actions, .answers { display: flex; gap: var(--space-2); }
  #turns li { display: grid; grid-template-columns: 60px 60px 1fr; gap: var(--space-2); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); outline: none; }
  #turns li.shown { background: var(--color-accent-selected); }
  .who { color: var(--color-label-secondary); }
  h3 { font-size: var(--text-body); }
  .question { margin: var(--space-2) 0 var(--space-4); }
  .answers { justify-content: flex-end; }
  .answers > :global(.button:last-child) { color: var(--color-red-text); }
</style>
