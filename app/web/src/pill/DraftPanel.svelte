<script lang="ts">
  // The draft panel (spec 577, R-1, R-2; the style coordinator's answers of 7 December 2026,
  // section 8): a reply Draft and each of its states, drawn as the quick sheet (its frame,
  // `.sheet-frame` in pill.css, and the `scheme-dark` tokens), beside Hyper. A header with the
  // title and the account, the middle (the preview, the Edit form or a state's words), the marks
  // pinned under the text, the note line with the key hints, and a bottom bar of buttons that
  // always read as buttons, with or without keys. Moved from Card.svelte's draft markup.
  import { onMount } from 'svelte';
  import { commands, on, type Card } from '../lib/ipc';
  import Button from '../lib/ui/Button.svelte';
  import AskCard from './AskCard.svelte';
  import Marked from './Marked.svelte';
  import { moreBelow, type Below } from './more-below';
  import { pieces } from './pieces';

  type Command = Extract<Card, { kind: 'command' }>;
  // `keys`: `held` while the panel answers to its keys (R-10, R-12a), else click-only.
  let { card, keys = null }: { card: Command; keys?: string | null } = $props();
  const draft = $derived(card.draft ?? null);
  const editing = $derived(Boolean(draft?.editing));
  const working = $derived(card.working != null);
  // Spec 507: a deep draft's run. Its lines change while it lives, and its button stops it.
  const deep = $derived(card.working === 'deep');
  // Its agent asks something (R-23, R-24): the question card in the middle, with its own keys.
  const ask = $derived(card.ask ?? null);
  let answer = $state('');
  // Without one, none of the questions of this ask gets an answer.
  const noAnswer = $derived((ask?.question?.of ?? 1) > 1 ? 'Answer none' : 'No answer');
  // Something to send: the user's own words, or what is picked of several. Without it Enter sends nothing.
  const maySend = $derived(Boolean(answer.trim()) || Boolean(ask?.question?.options.some((option) => option.picked)));
  // Whether the reply, the lists under it and the marks go on below what shows.
  let fieldsBelow = $state<Below>('none');
  let textBelow = $state<Below>('none');
  let notesBelow = $state<Below>('none');
  let marksBelow = $state<Below>('none');
  const askHint = $derived.by(() => {
    if (!ask) return '';
    // Spec 507 R-65: before anything of the project's starts, Esc starts nothing.
    if (ask.servers) {
      const { may_allow: may, seen } = ask.servers;
      if (!ask.held) return [`Click to answer${!may ? '' : seen ? ', then A allows' : ', then scroll down for A'}`, keys === 'held' && 'esc Cancel'].filter(Boolean).join(' · ');
      return [may && (seen ? 'A Allow and start' : 'Scroll down for A'), '↵ Without them', 'esc Cancel'].filter(Boolean).join(' · ');
    }
    const no = ask.call ? 'Refuse' : noAnswer;
    // What the user does next to allow a call, before and after the click that gives the card the keyboard.
    const [then, now] = !ask.call?.may_allow ? ['', ''] : ask.call.cut ? [', then ⌘K shows all', '⌘K Show all'] : ask.call.seen ? [', then A allows once', 'Press A to allow once'] : [', then scroll to the end', 'Scroll to the end, then A allows once'];
    if (!ask.held) return [`Click to answer${then}`, keys === 'held' && `esc ${no}`].filter(Boolean).join(' · ');
    if (ask.call) return [now, '↵ or esc Refuse'].filter(Boolean).join(' · ');
    const options = ask.question?.options.length;
    return [options && `1–${options} ${ask.question?.several ? 'Choose' : 'Answer'}`, maySend && '↵ Send', `esc ${no}`].filter(Boolean).join(' · ');
  });

  // Spec 381 R-17, R-18 (owner, 4 December 2026): the Edit form. The panel takes focus only
  // while it is open; ⌘↵ applies and the Draft is built again, Esc leaves it as it was.
  let editTo = $state('');
  let editSubject = $state('');
  let editText = $state('');
  let editError = $state('');
  let editFor = -1;
  let toInput = $state<HTMLInputElement>();
  let subjectInput = $state<HTMLInputElement>();
  let textInput = $state<HTMLTextAreaElement>();
  let editForm = $state<HTMLElement>();
  // Whether the form holds the keyboard (R-11): a field of it has the cursor in the key panel.
  let formFocused = $state(false);
  // Whether the page has the focus: a field with the cursor in a page without it holds no keys.
  let pageFocused = $state(document.hasFocus());
  // The serial whose Draft this panel has shown without its form: Edit was clicked on it.
  let previewFor = -1;
  // R-8c: the restored form waits for a click before the panel puts the cursor in it.
  let waitClick = false;
  // Issue 561: a dictation started while the form had the keyboard puts its words at the cursor
  // of the field that has it (replacing a selection), or at the end of Text when none does. While
  // its words are on their way, Esc cancels the dictation (in Rust) and leaves the form alone, and
  // ⌘↵ waits, as the ask box does (spec 391, R-23).
  let dictating = $state(false);
  function insertDictated(text: string) {
    const fields = [toInput, subjectInput, textInput];
    const focused = fields.find((f) => f && f === document.activeElement);
    const field = focused ?? textInput;
    if (!field) return;
    const start = focused ? (field.selectionStart ?? field.value.length) : field.value.length;
    const end = focused ? (field.selectionEnd ?? start) : start;
    const before = field.value.slice(0, start);
    const spaced = before && !/\s$/.test(before) ? ` ${text}` : text;
    field.setRangeText(spaced, start, end, 'end');
    // `bind:value` follows the field's input event, and so does `typed` below.
    field.dispatchEvent(new Event('input', { bubbles: true }));
    field.focus();
  }
  // Issue 561, Q-3; spec 577 "Typed": each change in the form goes to Rust, so a card that takes
  // the panel parks the Draft with these edits, and the Draft holds no keys from then on (R-12).
  // Only a change counts: opening the form is not typing in it. Local only.
  function typed() {
    if (editFor !== -1) commands.cardDraftTyped(editFor, editTo, editSubject, editText);
  }
  onMount(() => {
    const offText = on('edit-text', (text) => {
      if (editFor !== -1) insertDictated(text);
    });
    const offPhase = on('ask-phase', (phase) => (dictating = phase !== 'idle'));
    return () => {
      offText.then((off) => off());
      offPhase.then((off) => off());
    };
  });
  $effect(() => {
    const d = draft;
    if (!d?.editing) {
      if (d) previewFor = card.serial;
      editFor = -1;
      formFocused = false;
      return;
    }
    if (editFor === card.serial) return;
    editFor = card.serial;
    // A Draft parked comes back with the form as typed (issue 561).
    editTo = d.form?.to ?? d.to;
    editSubject = d.form?.subject ?? d.subject;
    editText = d.form?.text ?? d.text;
    editError = '';
    // R-8c: a parked Draft that comes back with its form open does not take the keyboard; the
    // form takes it again only after a click. Edit clicked on this panel does (R-9).
    waitClick = d.restored && previewFor !== card.serial;
    if (!waitClick) queueMicrotask(() => (d.to ? textInput : toInput)?.focus());
  });
  // The form shows before Rust has made the panel key, so its first focus may not take; once
  // the panel is key the cursor goes back into the form, unless a field of it already has it
  // (live check of PR 470).
  function panelKey() {
    if (editFor === -1 || waitClick || !editForm || editForm.contains(document.activeElement)) return;
    (editTo ? textInput : toInput)?.focus();
  }
  async function applyEdit(serial: number) {
    try {
      await commands.cardDraftApply(serial, editTo, editSubject, editText);
    } catch (e) {
      editError = String(e);
    }
  }
  function editKey(e: KeyboardEvent, serial: number) {
    if (dictating && (e.key === 'Escape' || (e.key === 'Enter' && e.metaKey))) {
      e.preventDefault();
    } else if (e.key === 'Enter' && e.metaKey) {
      e.preventDefault();
      applyEdit(serial);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      commands.cardDraftEditCancel(serial);
    }
  }
  // Answer 2: the keys' hint sits in the note line, never in a button, and fades by opacity only
  // when the keys go, so nothing moves. Answer 3: the form's hint shows while it holds the
  // keyboard. Without Accessibility the keys cannot be held, and the line says so (as Card.svelte).
  const unavailable = $derived(!editing && keys === 'unavailable');
  // Spec 922, slice 7, decision 7: on a draft Hyper prepared, whose keys may never be held, the line says so.
  const clicks = $derived(!editing && !!draft?.ready && card.whole && keys === 'click');
  const hint = $derived(
    ask
      ? askHint
      : editing
      ? '⌘↵ Apply · esc Cancel'
      : unavailable
        ? 'Keys need Accessibility · click'
      : clicks
        ? 'Click to confirm'
        : draft
        ? [draft.ready && '↵ Save', card.second && `⌘↵ ${card.second}`, '⌘K More', 'esc Drop'].filter(Boolean).join(' · ')
        : [card.chosen && `1–${card.options.length} Project`, card.main && `↵ ${card.main}`, card.more && `⌘K ${card.more}`, deep ? 'esc Stop' : 'esc Close'].filter(Boolean).join(' · '),
  );
  const hintShown = $derived(ask ? true : editing ? formFocused && pageFocused : keys === 'held' || unavailable || clicks);
  // Once the hint has shown for this card, its line keeps its height after it fades.
  let hintSeen = $state(false);
  let seenFor = -1;
  $effect(() => {
    if (seenFor !== card.serial) {
      seenFor = card.serial;
      hintSeen = false;
    }
    if (hintShown) hintSeen = true;
  });
  // Answer 9: the note line takes no height while it has no note and no hint.
  const speaking = $derived(Boolean(card.note) || hintShown || hintSeen);
  const marked = $derived(Boolean(draft && !editing && (draft.marks.length || draft.warnings.length)));
</script>

<!-- Under a text that does not fit: it goes on. The line keeps its place at the end, so nothing moves. -->
{#snippet more(below: Below)}
  {#if below !== 'none'}<div class="below" class:reached={below === 'end'} aria-hidden="true">↓ More below</div>{/if}
{/snippet}

<!-- Review of PR 568: the form lets go of the keyboard when another app takes it, so a dictation
     goes there; a click back into the form asks for it again. -->
<svelte:window
  onfocus={() => {
    pageFocused = true;
    panelKey();
  }}
  onblur={() => {
    pageFocused = false;
    formFocused = false;
    if (editFor !== -1) commands.cardDraftBlur(editFor);
  }}
/>

<div id="draft-panel" class="sheet-frame scheme-dark" role="dialog" aria-label={ask ? card.title : 'Draft'}>
  <!-- Answer 1: the title where the sheet has its date, the account under it; no close button. -->
  <header>
    <h1 class="title" class:quiet={working && !ask} title={card.title}>{card.title}</h1>
    {#if draft}<div class="account">{draft.account}</div>{/if}
  </header>
  {#if ask}
    <AskCard {ask} lines={card.lines} bind:text={answer} />
  {:else if editing && draft}
    {@const serial = card.serial}
    <!-- Answer 3: To and Subject at 28 pt, the text takes the rest and scrolls inside itself, one
         error line always reserved, so the form never jumps. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="middle edit-form"
      bind:this={editForm}
      onkeydown={(e) => editKey(e, serial)}
      oninput={typed}
      onfocusin={() => {
        formFocused = true;
        pageFocused = document.hasFocus();
      }}
      onfocusout={(e) => (formFocused = Boolean(editForm?.contains(e.relatedTarget as Node | null)))}
      onpointerdown={() => {
        waitClick = false;
        if (!document.hasFocus()) commands.cardDraftEdit(serial);
      }}
    >
      <label class="edit-row"><span class="label">To</span><input class="field" bind:this={toInput} bind:value={editTo} aria-label="To" placeholder="name@example.com" /></label>
      <label class="edit-row"><span class="label">Subject</span><input class="field" bind:this={subjectInput} bind:value={editSubject} aria-label="Subject" /></label>
      <textarea class="field" bind:this={textInput} bind:value={editText} aria-label="Text"></textarea>
      <div class="error">{editError}</div>
    </div>
  {:else if draft}
    <!-- Spec 381 R-18, R-19: the Draft as ↵ saves it, its blanks marked. Answer 2: To and
         Subject, then the text, which takes the height left and scrolls in place. -->
    <div class="middle">
      <div class="fields" use:moreBelow={(below) => (fieldsBelow = below)}>
        <div class="field-line"><span class="label">To</span>{#if draft.to}<span class="value">{draft.to}</span>{:else}<span class="value empty">empty</span>{/if}</div>
        <!-- Spec 922 R-33: whom Hyper chose, under the address it is about. -->
        {#each draft.guesses as guess, i (i)}<div class="field-line"><span class="label"></span><span class="value guess">{guess}</span></div>{/each}
        <div class="field-line"><span class="label">Subject</span><span class="value">{draft.subject}</span></div>
      </div>
      {@render more(fieldsBelow)}
      <div class="draft-text" use:moreBelow={(below) => (textBelow = below)}>{#each pieces(draft.text, draft.blanks) as piece, i (i)}{#if piece.found}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}</div>
      {@render more(textBelow)}
      {#if draft.more}
        <!-- ⌘K's action (R-18): Open the thread in Gmail. -->
        <div class="more-actions">
          <Button onclick={() => commands.cardDraftOpenThread(card.serial)}>Open in Gmail</Button>
        </div>
        {#if draft.notes.length}
          <!-- Spec 507 R-32: a deep draft's lists, as plain text: never a link. -->
          <div class="notes-room">
            <div class="notes" use:moreBelow={(below) => (notesBelow = below)}>
              {#each draft.notes as list, i (i)}
                <h2>{list.title}</h2>
                {#each list.lines as line, j (j)}
                  <div class="listed"><Marked {line} /></div>
                {/each}
              {/each}
            </div>
          </div>
          {@render more(notesBelow)}
        {/if}
      {/if}
    </div>
    {#if marked}
      <!-- Answer 8: every link, address or number not in your words, with where it came from,
           pinned between the text and the note line, so scrolling never hides it. -->
      <div class="marks" class:goes-on={marksBelow !== 'none'} use:moreBelow={(below) => (marksBelow = below)}>
        {#each draft.marks as mark, i (i)}<div class="mark"><span class="marked">{mark.text}</span> · {mark.words}</div>{/each}
        {#each draft.warnings as warning, i (i)}<div class="mark warning">{warning}</div>{/each}
      </div>
      {@render more(marksBelow)}
    {/if}
  {:else}
    <!-- Answer 4: a state's words at the top of the middle, on the 16 pt edge, in its tone. -->
    <div class="middle state {card.tone}" class:quiet={working} class:run={deep}>
      {#each card.lines as line, i (i)}<div class="state-line">{line}</div>{/each}
      {#if card.chosen}
        <!-- Spec 507 R-4a: the project a deep draft runs in. A click or its digit only chooses. -->
        <div class="choices" role="radiogroup" aria-label="Project">
          {#each card.options as option, i (i)}
            <button class="choice" role="radio" title={option} aria-checked={i + 1 === card.chosen} onclick={() => commands.cardCommandPick(card.serial, i + 1)}>
              <span class="digit">{i + 1}</span><span class="name">{option}</span><span class="check" aria-hidden="true">{i + 1 === card.chosen ? '✓' : ''}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
  <!-- Answer 9: the note line (spec 577 R-5's line, read out) left, the keys' hint right. -->
  <footer class:silent={!speaking}>
    <span class="note" role="status">{card.note ?? ''}</span>
    <span class="hint" class:shown={hintShown} class:away={card.note && !hintShown && !hintSeen} aria-hidden={!hintShown}>{hint}</span>
  </footer>
  <!-- Answer 2: Save first, Edit and More, Drop alone at the right edge. -->
  <div class="bar">
    {#if ask}
      <!-- Spec 507 R-24: no button allows a call, only `A`. Stop is the run's. -->
      {#if ask.servers}
        <Button variant="primary" onclick={() => commands.deepAskPress(ask.id, { kind: 'refuse' })}>Start without them</Button>
      {:else if ask.call}
        <Button variant="primary" onclick={() => commands.deepAskPress(ask.id, { kind: 'refuse' })}>Refuse</Button>
        {#if ask.call.cut}<Button onclick={() => commands.deepAskPress(ask.id, { kind: 'more' })}>{ask.call.may_allow ? 'Show all' : 'Show more'}</Button>{/if}
      {:else}
        <Button variant="primary" disabled={!maySend} onclick={() => commands.deepAskPress(ask.id, { kind: 'send', text: answer })}>Send</Button>
        <Button onclick={() => commands.deepAskPress(ask.id, { kind: 'refuse' })}>{noAnswer}</Button>
      {/if}
      <span class="end"><Button onclick={() => commands.cardDraftClose(card.serial)}>{ask.servers ? 'Cancel' : 'Stop'}</Button></span>
    {:else if editing}
      <Button variant="primary" onclick={() => applyEdit(card.serial)}>Apply</Button>
      <Button onclick={() => commands.cardDraftEditCancel(card.serial)}>Cancel</Button>
    {:else if draft}
      <Button variant="primary" disabled={!draft.ready} onclick={() => commands.cardCommandMain(card.serial)}>{card.main}</Button>
      <Button onclick={() => commands.cardDraftEdit(card.serial)}>Edit</Button>
      {#if card.second}<Button onclick={() => commands.cardCommandSecond(card.serial)}>{card.second}</Button>{/if}
      <Button onclick={() => commands.cardCommandMore(card.serial)}>More</Button>
      <span class="end"><Button onclick={() => commands.cardDraftDrop(card.serial)}>Drop</Button></span>
    {:else}
      {#if working && !deep}
        <!-- Answer 4: while writing or saving, the bar is there, disabled. -->
        <Button variant="primary" disabled>Save</Button>
        <Button disabled>Edit</Button>
        <Button disabled>More</Button>
      {:else if card.main}
        <Button variant={card.tone === 'quiet' ? 'default' : 'primary'} onclick={() => commands.cardCommandMain(card.serial)}>{card.main}</Button>
      {/if}
      {#if card.more}<Button onclick={() => commands.cardCommandMore(card.serial)}>{card.more}</Button>{/if}
      <span class="end"><Button onclick={() => commands.cardDraftClose(card.serial)}>{deep ? 'Stop' : 'Close'}</Button></span>
    {/if}
  </div>
</div>

<style>
  /* Answer 1: the sheet's date row. */
  header { padding: var(--space-3) var(--space-4) var(--space-2); border-bottom: var(--border-width) solid var(--color-separator); }
  h1 { margin: 0; font: var(--weight-semibold) var(--text-title3) var(--font-system); line-height: var(--leading-title3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  h1.quiet { color: var(--color-label-secondary); }
  .account { font-size: var(--text-subheadline); line-height: var(--leading-line); color: var(--color-label-secondary); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .middle { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  /* Answer 2: 20 pt lines with today's 56 pt label column, on the 16 pt edge. A long To or Subject
     wraps and is never cut (spec 922, AC-26); past seven lines the block scrolls and says so. */
  .fields { flex: none; max-height: calc(7 * var(--leading-line) + var(--space-2)); box-sizing: border-box; overflow-y: auto; padding: var(--space-2) var(--space-4) 0; }
  .fields:has(~ .notes-room) { max-height: calc(3 * var(--leading-line) + var(--space-2)); }
  .field-line { display: flex; gap: var(--space-2); line-height: var(--leading-line); }
  .label { flex: none; width: calc(var(--space-8) + var(--space-6)); font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .value { flex: 1; min-width: 0; overflow-wrap: anywhere; color: var(--color-label); }
  .value.empty, .value.guess { color: var(--color-orange-text); }
  .draft-text { flex: 1; min-height: 0; overflow-y: auto; padding: var(--space-2) var(--space-4); line-height: var(--leading-line); white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
  .draft-text mark { background: var(--color-accent-soft); color: var(--color-accent-text); border-radius: var(--radius-small); padding: 0 var(--space-1); }
  .more-actions { display: flex; gap: var(--space-2); padding: 0 var(--space-4) var(--space-2); }
  /* Spec 507 R-32: the lists take at most ten lines, then scroll by themselves. The reply, which is
     what is saved, keeps four lines whatever they hold. */
  .draft-text { min-height: calc(4 * var(--leading-line) + var(--space-2)); padding-bottom: 0; margin-bottom: var(--space-2); }
  .notes-room { flex: 0 1 auto; display: flex; flex-direction: column; min-height: calc(2 * var(--leading-line)); max-height: calc(10 * var(--leading-line)); }
  /* Nothing under the lists: the space a sign would leave. */
  .notes-room:last-child { margin-bottom: var(--space-2); }
  /* Whole lines of the room there is: half a line reads as a fault, not as more. */
  .notes { flex: 0 0 round(down, 100%, var(--leading-line)); min-height: 0; overflow-y: auto; padding: 0 var(--space-4); font-size: var(--text-subheadline); line-height: var(--leading-line); color: var(--color-label-secondary); overflow-wrap: anywhere; user-select: text; }
  .below { flex: none; padding: 0 var(--space-4); font-size: var(--text-subheadline); line-height: var(--leading-line); color: var(--color-label); }
  /* In the reply's own space under it, so it stands clear of the button below. */
  .draft-text + .below { margin: calc(-1 * var(--space-2)) 0 var(--space-2); }
  .below.reached { visibility: hidden; }
  .notes h2 { margin: 0; font: var(--weight-semibold) var(--text-subheadline) var(--font-system); line-height: var(--leading-line); color: var(--color-label); }
  /* Answer 8: at most four 20 pt lines, then the block scrolls by itself, and the fourth says so. */
  .marks { flex: none; max-height: calc(4 * var(--leading-line)); overflow-y: auto; padding: 0 var(--space-4); border-top: var(--border-width) solid var(--color-separator); font-size: var(--text-subheadline); }
  .marks.goes-on { max-height: calc(3 * var(--leading-line)); }
  .mark { line-height: var(--leading-line); overflow-wrap: anywhere; color: var(--color-label-secondary); }
  .mark .marked, .mark.warning { color: var(--color-orange-text); }
  /* Answer 3: 28 pt fields with the ask box's look, 8 pt apart; the text takes the rest. */
  .edit-form { gap: var(--space-2); padding: var(--space-2) var(--space-4) 0; }
  .edit-row { display: flex; align-items: center; gap: var(--space-2); }
  .field { height: var(--control-height-large); padding: 0 var(--field-padding-x); box-sizing: border-box; border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-control); background: var(--color-fill); color: var(--color-label); font: var(--text-body) var(--font-system); outline: none; }
  input.field { flex: 1; min-width: 0; }
  input.field::placeholder { color: var(--color-label-secondary); }
  textarea.field { flex: 1; min-height: 0; height: auto; padding: var(--space-1) var(--field-padding-x); line-height: var(--leading-line); resize: none; overflow-y: auto; }
  .field:focus { border-color: var(--color-accent); box-shadow: 0 0 0 var(--focus-ring-width) var(--color-focus-ring); }
  .error { flex: none; height: var(--leading-line); line-height: var(--leading-line); color: var(--color-red-text); font-size: var(--text-subheadline); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* Answer 4: the words at the top, never centred, in their tone. */
  .state { padding: var(--space-2) var(--space-4); overflow-y: auto; color: var(--color-label); }
  .state-line { line-height: var(--leading-line); overflow-wrap: anywhere; }
  .state.quiet, .state.quiet .state-line { color: var(--color-label-secondary); }
  .state.failed .state-line { color: var(--color-red-text); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  /* Spec 507 R-19: the run's lines, the time and the last step first. */
  .state.run .state-line { padding-left: var(--space-4); text-indent: calc(-1 * var(--space-4)); }
  .state.quiet.run .state-line:first-child { color: var(--color-label); }
  /* Spec 507 R-4a: one 28 pt row for each project, on the edge of the words above. */
  .choices { display: flex; flex-direction: column; gap: var(--space-1); margin-top: var(--space-3); }
  .choice { display: flex; align-items: center; gap: var(--space-2); height: var(--control-height-large); padding: 0 var(--field-padding-x); border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-control); background: transparent; color: var(--color-label); font: var(--text-body) var(--font-system); text-align: left; cursor: default; }
  .choice:hover { background: var(--color-hover); }
  .choice[aria-checked='true'] { background: var(--color-accent-soft); border-color: var(--color-accent); }
  .choice:active { background: var(--color-pressed); }
  .digit { flex: none; font-variant-numeric: tabular-nums; color: var(--color-label-secondary); }
  .name { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .check { flex: none; width: var(--space-4); text-align: center; color: var(--color-accent-text); }
  /* Answer 9: the note at the left, the hint at its right; no height when it has nothing. */
  footer { flex: none; display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); min-height: var(--leading-line); padding: var(--space-1) var(--space-4); font-size: var(--text-subheadline); line-height: var(--leading-line); color: var(--color-label-secondary); }
  footer.silent { min-height: 0; height: 0; padding-block: 0; overflow: hidden; }
  /* Spec 507 R-45: a line that says why there is no deep draft is read whole. When the hint does not
     fit beside it, the hint goes below; one that never showed for this card takes no room. */
  .note { flex: 1 1 auto; max-width: 100%; overflow-wrap: anywhere; }
  .hint { flex: none; margin-left: auto; opacity: 0; transition: opacity var(--duration) var(--easing); }
  .hint.shown { opacity: 1; }
  .hint.away { display: none; }
  /* Answer 2: the bottom bar. */
  .bar { flex: none; display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-4); border-top: var(--border-width) solid var(--color-separator); }
  .end { margin-left: auto; display: flex; }
</style>
