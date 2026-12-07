<script lang="ts">
  // The card the pill grows into: the morning card (#92, docs/ux/daily-cards.svg), an alert
  // (docs/UX.md, "Alerts") or an answer (spec 271, R-1 to R-4; docs/ux/chat.svg). Heights match
  // pill.rs (CARD_*), so the panel fits it exactly. It never takes focus, so it is answered with
  // a click; the keys each button names come with the card keys.
  import { onMount } from 'svelte';
  import { commands, on, type Card } from '../lib/ipc';

  // `keys` (card keys, owner 29 November 2026): `held` while the card answers to ↵ and Esc,
  // `click` once the user typed in their app (or the card rose mid-typing), `unavailable` when
  // keys cannot be held. Unknown until Rust says.
  let { card, keys = null }: { card: Card | null; keys?: string | null } = $props();
  const held = $derived(keys === 'held');
  const hint = $derived(keys === 'click' ? 'Click to confirm' : keys === 'unavailable' ? 'Keys need Accessibility · click' : '');
  // Spec 27, slice 6: the key each command step's main button answers to (pill.rs Card::keys).
  const mainKey = (step: string) => (step === 'done' ? '⌘Z' : '↵');
  // Spec 381 R-17, R-18 (owner, 4 December 2026): the draft's Edit form. The pill takes focus
  // only while it is open; ⌘↵ applies and the card is built again, Esc leaves it as it was.
  let editTo = $state('');
  let editSubject = $state('');
  let editText = $state('');
  let editError = $state('');
  let editFor = -1;
  let toInput = $state<HTMLInputElement>();
  let subjectInput = $state<HTMLInputElement>();
  let textInput = $state<HTMLTextAreaElement>();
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
    // `bind:value` follows the field's input event.
    field.dispatchEvent(new Event('input', { bubbles: true }));
    field.focus();
  }
  // Issue 561, Q-3: Rust keeps the form as typed, so a "Hyper, …" command's card that takes the
  // draft's place parks it with these edits instead of losing them. Local only.
  $effect(() => {
    // Read first, so the effect follows every field even while no form is open.
    const [to, subject, text] = [editTo, editSubject, editText];
    if (editFor === -1) return;
    commands.cardDraftTyped(editFor, to, subject, text);
  });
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
    const d = card?.kind === 'command' ? card.draft : null;
    if (!d?.editing || card?.kind !== 'command') {
      editFor = -1;
      return;
    }
    if (editFor === card.serial) return;
    editFor = card.serial;
    // A draft parked by a command's card comes back with the form as typed (issue 561).
    editTo = d.form?.to ?? d.to;
    editSubject = d.form?.subject ?? d.subject;
    editText = d.form?.text ?? d.text;
    editError = '';
    queueMicrotask(() => (d.to ? textInput : toInput)?.focus());
  });
  // The form shows before Rust has made the panel key, so its first focus may not take; once
  // the panel is key the cursor goes back into the form, unless a field of it already has it
  // (live check of PR 470).
  let editForm = $state<HTMLElement>();
  function panelKey() {
    if (editFor === -1 || !editForm || editForm.contains(document.activeElement)) return;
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
  // Spec 381 R-12: a draft's square-bracket blanks, highlighted; the text stays plain (R-27).
  const pieces = (text: string, blanks: string[]) => {
    if (!blanks.length) return [{ text, blank: false }];
    const out: { text: string; blank: boolean }[] = [];
    let rest = text;
    for (const blank of blanks) {
      const at = rest.indexOf(blank);
      if (at < 0) continue;
      if (at > 0) out.push({ text: rest.slice(0, at), blank: false });
      out.push({ text: blank, blank: true });
      rest = rest.slice(at + blank.length);
    }
    if (rest) out.push({ text: rest, blank: false });
    return out;
  };
</script>

<!-- Review of PR 568: the form lets go of the keyboard when another app takes it, so a dictation
     goes there; a click back into the form asks for it again. -->
<svelte:window onfocus={panelKey} onblur={() => editFor !== -1 && commands.cardDraftBlur(editFor)} />

<div id="card" class="card" role="dialog" aria-label={card?.kind === 'answer' ? 'Answer' : 'Morning card'} hidden={!card}>
  {#if card?.kind === 'answer'}
    <h1 class="question">{card.title}</h1>
    <!-- Spec 391, R-29: Open in Chat on every answer, whatever its length, failed or not; it
         opens this answer's thread. -->
    {#if card.failed}
      <div class="answer failed">{card.failed}</div>
      <div class="more-row">
        <button class="more" onclick={() => commands.answerOpen()}>Open in Chat{#if held}<kbd>⌘O</kbd>{/if}</button>
      </div>
      <div class="keys">
        <button class="main" onclick={() => commands.answerRetry()}>Retry</button>
        <button onclick={() => commands.answerPaste()}>Paste as text{#if held}<kbd>⌘↵</kbd>{/if}</button>
        <button onclick={() => commands.cardDismiss()}>Close{#if held}<kbd>esc</kbd>{/if}</button>
        {#if hint}<span class="hint">{hint}</span>{/if}
      </div>
    {:else}
      <div class="answer" class:thinking={!card.done && card.text === 'Thinking…'}>{card.text}</div>
      <div class="more-row">
        <button class="more" onclick={() => commands.answerOpen()}>Open in Chat{#if held}<kbd>⌘O</kbd>{/if}</button>
        {#if card.note}<span class="note">{card.note}</span>{/if}
      </div>
      <div class="keys">
        <button class="main" disabled={!card.done} onclick={() => commands.answerCopy()}>Copy{#if held}<kbd>↵</kbd>{/if}</button>
        <button disabled={!card.done} onclick={() => commands.answerPaste()}>Paste{#if held}<kbd>⌘↵</kbd>{/if}</button>
        <button onclick={() => commands.cardDismiss()}>Close{#if held}<kbd>esc</kbd>{/if}</button>
        {#if hint}<span class="hint">{hint}</span>{/if}
      </div>
    {/if}
  {:else if card?.kind === 'command'}
    <!-- Spec 27, slice 6: what a voice command understood, and what its keys do. -->
    <h1>{card.title}</h1>
    <!-- Spec 382 R-16a: a tracker HyperMe picked itself ("last used") is in the attention colour. -->
    {#each card.lines as line, i (i)}<div class="line strong" class:attention={card.attention === i}>{line}</div>{/each}
    {#if card.draft?.editing}
      {@const serial = card.serial}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="edit-form" bind:this={editForm} onkeydown={(e) => editKey(e, serial)} onpointerdown={() => !document.hasFocus() && commands.cardDraftEdit(serial)}>
        <div class="line">{card.draft.account}</div>
        <label class="edit-row"><span class="label">To</span><input bind:this={toInput} bind:value={editTo} aria-label="To" placeholder="name@example.com" /></label>
        <label class="edit-row"><span class="label">Subject</span><input bind:this={subjectInput} bind:value={editSubject} aria-label="Subject" /></label>
        <textarea bind:this={textInput} bind:value={editText} aria-label="Text"></textarea>
        <div class="line attention">{editError}</div>
      </div>
    {:else if card.draft}
      <!-- Spec 381 R-18, R-19: the draft as ↵ sends it, its blanks marked, and every link,
           address or phone number not in your words, with where it came from. Plain text. -->
      <div class="line">{card.draft.account}</div>
      <div class="line strong field"><span class="label">To</span>{#if card.draft.to}<span class="value">{card.draft.to}</span>{:else}<span class="value attention">empty</span>{/if}</div>
      <div class="line strong field"><span class="label">Subject</span><span class="value">{card.draft.subject}</span></div>
      <div class="draft-text" class:all={card.draft.all} style="height:{card.draft.text_rows * 20}px; -webkit-line-clamp:{card.draft.all ? 'none' : card.draft.text_rows}; line-clamp:{card.draft.all ? 'none' : card.draft.text_rows}">{#each pieces(card.draft.text, card.draft.blanks) as piece, i (i)}{#if piece.blank}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}</div>
      {#each card.draft.marks as mark, i (i)}<div class="line mark"><span class="marked">{mark.text}</span> · {mark.words}</div>{/each}
      {#each card.draft.warnings as warning, i (i)}<div class="line attention">{warning}</div>{/each}
      {#if card.draft.more}
        <!-- ⌘K's actions (R-18): Show all and Open the thread in Gmail. -->
        <div class="more-actions">
          <button onclick={() => commands.cardDraftEdit(card.serial)}>Edit</button>
          {#if !card.draft.all}<button onclick={() => commands.cardDraftShowAll(card.serial)}>Show all</button>{/if}
          <button onclick={() => commands.cardDraftOpenThread(card.serial)}>Open in Gmail</button>
        </div>
      {/if}
    {/if}
    <!-- Spec 382 R-28, R-29: similar open issues, filled in after the card opened; a click opens one. -->
    {#if card.similar.length}
      <div class="line">Similar open issues</div>
      {#each card.similar as row, i (i)}
        <button class="line similar" disabled={!row.link} onclick={() => commands.cardSimilarOpen(card.serial, i)}>
          <span class="key">{row.identifier}</span><span class="title">{row.title}</span>{#if row.link}<span class="go">↗</span>{/if}
        </button>
      {/each}
    {/if}
    {#if card.note}<div class="line">{card.note}</div>{/if}
    {#each card.options as option, i (i)}
      <button class="task pick" onclick={() => commands.cardCommandPick(card.serial, i + 1)}>
        <kbd>{i + 1}</kbd><span>{option}</span>
      </button>
    {/each}
    {#if card.draft?.editing}
      <div class="keys">
        <button class="main" onclick={() => applyEdit(card.serial)}>Apply<kbd>⌘↵</kbd></button>
        <button onclick={() => commands.cardDraftEditCancel(card.serial)}>Cancel<kbd>esc</kbd></button>
      </div>
    {:else}
    <div class="keys">
      {#if card.main}
        <!-- Spec 27, R-15 (owner, 5 December 2026): on a done card Undo is a plain button, not the
             highlighted one, so it never reads as "accept"; it still answers ⌘Z. -->
        <button class:main={card.step !== 'done'} disabled={card.draft ? !card.draft.ready : false} onclick={() => commands.cardCommandMain(card.serial)}>{card.main}{#if held && (!card.draft || card.draft.ready)}<kbd>{mainKey(card.step)}</kbd>{/if}</button>
      {/if}
      {#if card.second}
        <button onclick={() => commands.cardCommandSecond(card.serial)}>{card.second}{#if held}<kbd>⌘↵</kbd>{/if}</button>
      {/if}
      {#if card.draft}
        <button onclick={() => commands.cardCommandMore(card.serial)}>More{#if held}<kbd>⌘K</kbd>{/if}</button>
      {/if}
      <button onclick={() => commands.cardDismiss()}>Close{#if held}<kbd>esc</kbd>{/if}</button>
      {#if hint}<span class="hint">{hint}</span>{/if}
    </div>
    {/if}
  {:else if card?.kind === 'alert'}
    {#if card.copy}
      <!-- Spec 151, R-18, R-19: an edit that could not be pasted, whole, up to six lines then
           scrolling (pill.rs EDIT_LINES). Copy is a click: the card never takes focus. -->
      <h1>{card.title}</h1>
      <div class="text">{card.detail}</div>
    {:else}
      <h1><span class="bad">!</span> {card.title}</h1>
      <div class="line strong">{card.detail}</div>
    {/if}
    <div class="keys">
      <button class="main" onclick={() => commands.cardAction()}>{card.action}{#if held}<kbd>↵</kbd>{/if}</button>
      <button onclick={() => commands.cardDismiss()}>{card.copy ? 'Close' : 'Later'}{#if held}<kbd>esc</kbd>{/if}</button>
      {#if hint}<span class="hint">{hint}</span>{/if}
    </div>
  {:else if card}
    <h1>{card.title}</h1>
    {#if card.yesterday}<div class="line">{card.yesterday}</div>{/if}
    {#if card.meetings}<div class="line strong">{card.meetings}</div>{/if}
    {#each card.tasks as t, i (i)}
      <div class="task {t.tone ?? ''}">
        <i></i><span>{t.title}</span>
        {#if t.mark}<em>{t.mark}</em>{/if}
      </div>
    {/each}
    <!-- Spec 381 R-7, with the 0.3 preview on: "n more" under the to-dos, then mail waiting for
         you (R-4: sender, subject, preview, time, Reply), then the foot line. Without it these
         fields are empty and the card is 0.2's. -->
    {#if card.todos_more}<button class="line more-line" onclick={() => commands.cardOpenToday()}>{card.todos_more}</button>{/if}
    {#if card.mail_part}
      <div class="line strong">{card.mail_part.title}</div>
      {#each card.mail_part.rows as row (row.thread)}
        <div class="mail">
          <div class="mail-text">
            <div class="mail-head"><span class="who">{row.sender}</span><span class="subject">{row.subject}</span><span class="at">{row.time}</span></div>
            <div class="preview">{row.preview}</div>
          </div>
          <button class="reply" onclick={() => commands.cardMailReply(row.thread)}>Reply</button>
          <!-- Spec 381 R-11: Draft writes a reply for this thread; nothing is saved before ↵. -->
          <button class="reply" onclick={() => commands.cardMailDraft(row.thread)}>Draft</button>
        </div>
      {/each}
      {#if card.mail_part.more}<button class="line more-line" onclick={() => commands.cardOpenToday()}>{card.mail_part.more}</button>{/if}
    {/if}
    {#if card.footer}<div class="line">{card.footer}</div>{/if}
    {#if card.mail}<div class="line strong">{card.mail}</div>{/if}
    {#if card.stale}<div class="line">{card.stale}</div>{/if}
    <div class="keys">
      <button class="main" onclick={() => commands.cardOpenToday()}>Open Today{#if held}<kbd>↵</kbd>{/if}</button>
      <button onclick={() => commands.cardDismiss()}>Later{#if held}<kbd>esc</kbd>{/if}</button>
      {#if hint}<span class="hint">{hint}</span>{/if}
    </div>
  {/if}
</div>

<style>
  .card {
    width: 100%; height: 100%; padding: var(--space-5); border-radius: var(--radius-sheet);
    background: var(--color-pill-bg); box-shadow: inset 0 0 0 1px var(--color-pill-border-strong); color: var(--color-pill-label);
    font: var(--text-callout) var(--font-system); overflow: hidden;
  }
  .card[hidden] { display: none; }
  h1 { margin: 0; height: 24px; font: 700 var(--text-title3) var(--font-system); }
  .line { height: 20px; line-height: 20px; color: var(--color-pill-label-secondary); font-size: var(--text-subheadline); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .text { max-height: 120px; line-height: 20px; overflow-y: auto; white-space: pre-wrap; overflow-wrap: anywhere; color: var(--color-pill-label); }
  .line.strong { color: var(--color-pill-label); font-size: var(--text-callout); }
  .line.strong.attention { color: var(--color-orange); }
  .line.similar { display: flex; gap: var(--space-2); width: 100%; padding: 0; border: 0; background: none; text-align: left; color: var(--color-pill-label); cursor: pointer; }
  .line.similar:disabled { cursor: default; opacity: 0.5; }
  .line.similar .key { color: var(--color-pill-label-secondary); flex: none; }
  .line.similar .title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .line.similar .go { flex: none; color: var(--color-pill-label-secondary); }
  .task { height: 28px; margin-bottom: var(--space-1); border-radius: var(--radius-card); background: var(--color-pill-raised); display: flex; align-items: center; gap: var(--space-2); padding: 0 var(--space-3); }
  .task i { width: 7px; height: 7px; border-radius: var(--radius-capsule); box-shadow: inset 0 0 0 1px var(--color-pill-label-secondary); flex: none; }
  .task.due i { background: var(--color-raw); box-shadow: none; }
  .task.unblocked i { background: var(--color-accent); box-shadow: none; }
  .task.pick { width: 100%; border: 0; text-align: left; font: var(--text-callout) var(--font-system); color: var(--color-pill-label); }
  .task.pick kbd { margin: 0; opacity: 0.6; }
  .task span { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .task em { font-style: normal; font-size: var(--text-subheadline); color: var(--color-pill-label-tertiary); }
  .task.due em { color: var(--color-raw); }
  .task.unblocked em { color: var(--color-pill-accent-text); }
  /* Spec 381: a mail item is MAIL_ROW (48 pt) in pill.rs: two 20 pt lines centred in 44 pt, 4 pt gap. */
  .mail { height: 44px; margin-bottom: var(--space-1); padding: 0 var(--space-3); border-radius: var(--radius-card); background: var(--color-pill-raised); display: flex; align-items: center; gap: var(--space-2); }
  .mail-text { flex: 1; min-width: 0; }
  .mail-head { height: 20px; line-height: 20px; display: flex; gap: var(--space-2); }
  .mail-head .who { flex: none; max-width: 40%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mail-head .subject { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--color-pill-label-secondary); }
  .mail-head .at { flex: none; font-size: var(--text-subheadline); color: var(--color-pill-label-tertiary); }
  .mail .preview { height: 20px; line-height: 20px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--text-subheadline); color: var(--color-pill-label-secondary); }
  button.reply { flex: none; }
  /* Spec 381 R-18: a draft's fields, its text (DRAFT_LINES in pill.rs, 20 pt each), blanks and marks. */
  .line.field { display: flex; gap: var(--space-2); }
  .line.field .label { flex: none; width: 56px; color: var(--color-pill-label-secondary); font-size: var(--text-subheadline); }
  .line.field .value { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .line .attention, .line.attention { color: var(--color-orange); }
  .draft-text { line-height: 20px; display: -webkit-box; -webkit-box-orient: vertical; overflow: hidden; white-space: pre-line; overflow-wrap: anywhere; color: var(--color-pill-label); }
  .draft-text mark { background: var(--color-accent-soft); color: var(--color-pill-accent-text); border-radius: var(--radius-control); padding: 0 var(--space-1); }
  .line.mark .marked { color: var(--color-orange); }
  .draft-text.all { display: block; overflow-y: auto; white-space: pre-wrap; }
  /* CARD_ROW (32 pt) in pill.rs: a row of 26 pt buttons. */
  .more-actions { height: 32px; display: flex; align-items: center; gap: var(--space-2); }
  /* DRAFT_FORM in pill.rs: a 20 pt line, two 32 pt rows, six text lines and 8 pt, a 20 pt line. */
  .edit-row { height: 32px; display: flex; align-items: center; gap: var(--space-2); }
  .edit-row .label { flex: none; width: 56px; color: var(--color-pill-label-secondary); font-size: var(--text-subheadline); }
  .edit-form input, .edit-form textarea { font: var(--text-callout) var(--font-system); color: var(--color-pill-label); background: var(--color-pill-raised); border: 0; border-radius: var(--radius-control); box-shadow: inset 0 0 0 1px var(--color-pill-border-strong); outline: none; }
  .edit-form input { flex: 1; min-width: 0; height: 26px; padding: 0 var(--space-2); }
  .edit-form textarea { display: block; width: 100%; height: 128px; padding: var(--space-1) var(--space-2); line-height: 20px; resize: none; box-sizing: border-box; }
  .edit-form input:focus, .edit-form textarea:focus { box-shadow: inset 0 0 0 1px var(--color-accent); }
  button.more-line { display: block; width: 100%; height: 20px; padding: 0; border-radius: 0; text-align: left; background: none; font-weight: 400; color: var(--color-pill-accent-text); }
  .keys { height: 42px; display: flex; align-items: flex-end; gap: var(--space-2); }
  button { font: 600 var(--text-subheadline) var(--font-system); height: 26px; padding: 0 var(--space-3); border-radius: var(--radius-control); border: 0; background: var(--color-pill-hover); color: var(--color-pill-label-secondary); }
  button.main { background: var(--color-accent); color: var(--color-on-accent); }
  .bad { color: var(--color-recording); }
  kbd { font: inherit; opacity: 0.7; margin-left: var(--space-1); }
  .hint { margin-left: auto; align-self: center; font-size: var(--text-footnote); color: var(--color-pill-label-tertiary); }
  h1.question { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .answer { height: 80px; line-height: 20px; display: -webkit-box; -webkit-line-clamp: 4; line-clamp: 4; -webkit-box-orient: vertical; overflow: hidden; white-space: pre-line; overflow-wrap: anywhere; }
  .answer.thinking, .answer.failed { color: var(--color-pill-label-secondary); }
  .more-row { height: 20px; display: flex; gap: var(--space-3); }
  .more-row .note { flex: 1; min-width: 0; line-height: 20px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--color-pill-label-secondary); font-size: var(--text-subheadline); }
  button.more { flex: none; height: 20px; padding: 0; background: none; color: var(--color-pill-accent-text); font-weight: 400; }
  /* docs/DESIGN.md, "Behaviour", in the pill's dark tokens: a disabled button keeps the card's
     button fill (never the accent) and shows its label in the tertiary colour (issue 525). */
  button:disabled { color: var(--color-pill-label-tertiary); cursor: default; }
  button.main:disabled { background: var(--color-pill-hover); }
</style>
