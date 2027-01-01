<script lang="ts">
  // The card the pill grows into: the morning card (#92, docs/ux/daily-cards.svg), an alert
  // (docs/UX.md, "Alerts") or an answer (spec 271, R-1 to R-4; docs/ux/chat.svg). Heights match
  // pill.rs (CARD_*), so the panel fits it exactly. It never takes focus, so it is answered with
  // a click; the keys each button names come with the card keys.
  import { commands, type Card, type Payload } from '../lib/ipc';
  import DraftPanel from './DraftPanel.svelte';
  import { touches } from './touches';

  // `keys` (card keys, owner 29 November 2026): `held` while the card answers to ↵ and Esc,
  // `click` once the user typed in their app (or the card rose mid-typing), `unavailable` when
  // keys cannot be held. Unknown until Rust says.
  // `time` (issue 1361): how long a card that leaves by itself still has, for the line it fills.
  let { card, keys = null, time = null }: { card: Card | null; keys?: string | null; time?: Payload<'card-time'> | null } = $props();
  const line = $derived(card?.kind === 'command' && time?.serial === card.serial ? time : null);
  const held = $derived(keys === 'held');
  // Spec 922 R-33: the agent's card takes ↵ and ⌘↵ only once it has its answer (`Card::keys`).
  const takesReturn = $derived(held && !(card?.kind === 'answer' && card.by_agent && !card.done));
  const hint = $derived(keys === 'click' ? 'Click to confirm' : keys === 'unavailable' ? 'Keys need Accessibility · click' : '');
  // Spec 1293, R-3: a meeting's card that may not hold its keys names none.
  const meetingKeys = $derived(held && card?.kind === 'meeting' && card.keys);
  // The card whose message was copied, and the language it was copied in.
  let copied = $state({ serial: 0, language: '' });
  async function copyMessage(serial: number, language: string) {
    if (await commands.meetingsCopyMessage(serial)) copied = { serial, language };
  }
  // Spec 1293: no click counts in the first 500 ms of a meeting's card, so the second one of a
  // double-click does not answer it. Rust refuses the others; Close is the page's.
  const meeting = $derived(card?.kind === 'meeting' ? card.serial : 0);
  let shownAt = 0;
  $effect(() => {
    if (meeting) shownAt = performance.now();
  });
  function closeMeeting() {
    if (performance.now() - shownAt >= 500) commands.cardDismiss();
  }
  // What an answer used that the card shows (pill.rs USED_ROWS); Chat has them all.
  const USED = 3;
  // Spec 1291, R-6: a card nobody touched for two minutes gives way to an alert.
  const touched = touches();
  // Spec 27, slice 6: the key each command step's main button answers to (pill.rs Card::keys).
  const mainKey = (step: string) => (step === 'done' ? '⌘Z' : '↵');
  const onCard = () => card && touched();
  // Spec 1291: the to-dos an alert's Later puts off, and its choices while they are open.
  const later = $derived(card?.kind === 'alert' ? card.later : null);
  const todos = $derived(later?.todos ?? []);
  const choices = $derived(later?.choices ?? []);
</script>

<svelte:window onpointermove={onCard} onpointerdown={onCard} onkeydown={onCard} />
{#if card?.kind === 'command' && card.sheet_frame}
  <!-- Spec 577 R-1, R-2, D-2: a Draft and its states are the draft panel; every other card stays a card. -->
  <DraftPanel {card} {keys} />
{:else}
<div id="card" class="card" role="dialog" aria-label={card?.kind === 'answer' ? 'Answer' : card?.kind === 'meeting' ? card.title : 'Morning card'} hidden={!card}>
  {#if card?.kind === 'answer'}
    <h1 class="question">{card.title}</h1>
    <!-- Spec 391, R-29: Open in Chat on every answer, whatever its length, failed or not; it
         opens this answer's thread. On the agent's card its key gives way to a note, which is read whole. -->
    {#if card.failed}
      <div class="answer failed">{card.failed}</div>
      <div class="more-row">
        <button class="more" onclick={() => commands.answerOpen()}>Open in Chat{#if held && !(card.by_agent && card.note)}<kbd>⌘O</kbd>{/if}</button>
        {#if card.note}<span class="note">{card.note}</span>{/if}
      </div>
      <div class="keys">
        <button class="main" onclick={() => commands.answerRetry()}>Retry</button>
        <button onclick={() => commands.answerPaste()}>Paste as text{#if held}<kbd>⌘↵</kbd>{/if}</button>
        <button onclick={() => commands.cardDismiss()}>Close{#if held}<kbd>esc</kbd>{/if}</button>
        {#if hint}<span class="hint">{hint}</span>{/if}
      </div>
    {:else}
      <div class="answer" class:thinking={card.working || (!card.done && card.text === 'Thinking…')}>{card.text}</div>
      <!-- Spec 922, R-14, R-21: what HyperMe adds to the agent's answer, then what it used; a click
           opens the event's own page. -->
      {#each card.added as line, i (i)}<div class="added">{line}</div>{/each}
      {#if card.used.length}
        <div class="line">What Hyper used{card.used.length > USED ? ` · ${USED} of ${card.used.length}` : ''}</div>
        {#each card.used.slice(0, USED) as item, i (i)}
          <button class="line similar used" disabled={!item.opens} onclick={() => commands.chatOpenUsed(card.thread, card.turn, i)}>
            <span class="title">{item.title}</span><span class="key">{item.starts}</span>{#if item.opens}<span class="go">↗</span>{/if}
          </button>
        {/each}
      {/if}
      <div class="more-row">
        <button class="more" onclick={() => commands.answerOpen()}>Open in Chat{#if held && !(card.by_agent && card.note)}<kbd>⌘O</kbd>{/if}</button>
        <!-- Spec 922, R-13a: the person's own words, a click only, apart from Paste. -->
        {#if card.note}<span class="note">{card.note}</span>
        {:else if card.by_agent}<button class="more" onclick={() => commands.answerPasteWords(card.title)}>Paste as text</button>{/if}
      </div>
      <div class="keys">
        <button class="main" disabled={!card.done} onclick={() => commands.answerCopy()}>Copy{#if takesReturn}<kbd>↵</kbd>{/if}</button>
        <button disabled={!card.done} onclick={() => commands.answerPaste()}>Paste{#if takesReturn}<kbd>⌘↵</kbd>{/if}</button>
        <button onclick={() => commands.cardDismiss()}>Close{#if held}<kbd>esc</kbd>{/if}</button>
        {#if hint}<span class="hint">{hint}</span>{/if}
      </div>
    {/if}
  {:else if card?.kind === 'command'}
    <!-- Spec 27, slice 6: what a voice command understood, and what its keys do. -->
    <h1>{card.title}</h1>
    <!-- Spec 382 R-16a: a tracker HyperMe picked itself ("last used") is in the attention colour. -->
    <!-- Spec 922, AC-25: a change the agent prepared is read whole: its lines wrap, and scroll past the card's height. -->
    <div class:whole={card.whole}>
      {#each card.lines as line, i (i)}<div class="line strong" class:attention={card.attention === i}>{line}</div>{/each}
    </div>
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
    <!-- #1567: runs the command again with the selected text it left out; its result is a card too. -->
    {#if card.third}
      <div class="more-row">
        <button class="more" onclick={() => commands.cardCommandThird(card.serial)}>{card.third}{#if held}<kbd>⇧↵</kbd>{/if}</button>
      </div>
    {/if}
    {#each card.options as option, i (i)}
      <button class="task pick" onclick={() => commands.cardCommandPick(card.serial, i + 1)}>
        <kbd>{i + 1}</kbd><span>{option}</span>
      </button>
    {/each}
    <div class="keys">
      {#if card.main}
        <!-- Spec 27, R-15 (owner, 5 December 2026): on a done card Undo is a plain button, not the
             highlighted one, so it never reads as "accept"; it still answers ⌘Z. -->
        <button class:main={card.step !== 'done'} onclick={() => commands.cardCommandMain(card.serial)}>{card.main}{#if held}<kbd>{mainKey(card.step)}</kbd>{/if}</button>
      {/if}
      {#if card.second}
        <button onclick={() => commands.cardCommandSecond(card.serial)}>{card.second}{#if held}<kbd>⌘↵</kbd>{/if}</button>
      {/if}
      <button onclick={() => commands.cardDismiss()}>Close{#if held}<kbd>esc</kbd>{/if}</button>
      {#if hint}<span class="hint">{hint}</span>{/if}
    </div>
  {:else if card?.kind === 'meeting'}
    <!-- Spec 1293, R-5, R-18, R-20: the language, who gets the text, the reminder and its message. -->
    <h1>{card.title}</h1>
    <div class="more-row">
      <span class="line strong">{card.language}</span>
      <button class="more" onclick={() => commands.meetingsCardLanguage(card.serial)}>{card.other_language}{#if meetingKeys}<kbd>⌘K</kbd>{/if}</button>
    </div>
    <div class="reads">{card.who_reads}</div>
    <div class="line">Tell the others that you are transcribing.</div>
    <div class="more-row">
      <button class="more" onclick={() => copyMessage(card.serial, card.language)}>{copied.serial === card.serial && copied.language === card.language ? 'Copied' : 'Copy message'}</button>
    </div>
    <div class="keys">
      <button class="main" onclick={() => commands.meetingsTranscribe(card.serial)}>Transcribe{#if meetingKeys}<kbd>↵</kbd>{/if}</button>
      <button onclick={closeMeeting}>Close{#if meetingKeys}<kbd>esc</kbd>{/if}</button>
      <!-- R-46: only on a card that came by itself. -->
      {#if card.never}<button onclick={() => commands.meetingsNeverAsk(card.serial)}>{card.never}</button>
      {:else if !meetingKeys}<span class="hint">{hint || 'Click to confirm'}</span>{/if}
    </div>
  {:else if card?.kind === 'alert'}
    {#if card.copy}
      <!-- Spec 151, R-18, R-19: an edit that could not be pasted, whole, up to six lines then
           scrolling (pill.rs EDIT_LINES). Copy is a click: the card never takes focus. -->
      <h1>{card.title}</h1>
      <div class="text">{card.detail}</div>
    {:else}
      <h1 class="one-line"><span class="bad">!</span> {card.title}</h1>
      <!-- Spec 1291, R-10: a second line has the rest, under "Also". -->
      {#each card.detail.split('\n') as line, i (i)}
        <div class="line strong">{line}</div>
      {/each}
    {/if}
    <!-- Spec 1291, R-24: the choices of Later, in the alert. A click names the to-dos this card
         showed, so it never puts off another alert's. -->
    {#each choices as choice (choice.key)}
      <button class="task pick" onclick={() => commands.cardLaterPick(todos, choice.key)}>
        <kbd>{choice.key}</kbd><span>{choice.label}</span>{#if choice.at}<em>{choice.at}</em>{/if}
      </button>
    {/each}
    <div class="keys">
      {#if choices.length}
        <button onclick={() => commands.cardLaterBack()}>Back{#if held}<kbd>esc</kbd>{/if}</button>
      {:else}
        <button class="main" onclick={() => commands.cardAction()}>{card.action}{#if held}<kbd>↵</kbd>{/if}</button>
        {#if card.later}<button onclick={() => commands.cardLater(todos)}>Later{#if held}<kbd>⌘K</kbd>{/if}</button>{/if}
        <button onclick={() => commands.cardDismiss()}>Close{#if held}<kbd>esc</kbd>{/if}</button>
      {/if}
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
    <!-- Spec 381 R-7, with a mail feed: "n more" under the to-dos, then mail waiting for you
         (R-4: sender, subject, preview, time, Reply), then the foot line. Without one these
         fields are empty and the card has two parts. -->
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
      <button onclick={() => commands.cardDismiss()}>Close{#if held}<kbd>esc</kbd>{/if}</button>
      {#if hint}<span class="hint">{hint}</span>{/if}
    </div>
  {/if}
  {#if line}
    <!-- Issue 1361, AC-2: a step a second, by transform alone; Rust says when it stops or goes on.
         Full half a second early, so the card is never closed before the last step is drawn. -->
    {#key line}
      <i
        class="time-left" class:running={line.running} aria-hidden="true"
        style:--used={1 - line.left_ms / line.total_ms} style:--left="{Math.max(0, line.left_ms - 500)}ms" style:--steps={Math.max(1, Math.ceil(line.left_ms / 1000))}
      ></i>
    {/key}
  {/if}
</div>
{/if}

<style>
  .card {
    position: relative; width: 100%; height: 100%; padding: var(--space-5); border-radius: var(--radius-sheet);
    background: var(--color-pill-bg); box-shadow: inset 0 0 0 1px var(--color-pill-border-strong); color: var(--color-pill-label);
    font: var(--text-callout) var(--font-system); overflow: hidden;
  }
  .card[hidden] { display: none; }
  h1 { margin: 0; height: 24px; font: 700 var(--text-title3) var(--font-system); }
  .line { height: 20px; line-height: 20px; color: var(--color-pill-label-secondary); font-size: var(--text-subheadline); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .text { max-height: 120px; line-height: 20px; overflow-y: auto; white-space: pre-wrap; overflow-wrap: anywhere; color: var(--color-pill-label); }
  .reads { line-height: 20px; color: var(--color-pill-label-secondary); font-size: var(--text-subheadline); overflow-wrap: anywhere; }
  .line.strong { color: var(--color-pill-label); font-size: var(--text-callout); }
  .line.strong.attention { color: var(--color-orange); }
  /* pill.rs counts these lines (WHOLE_LETTERS): what is left of the card between its title and its keys. */
  .whole { max-height: calc(100% - 66px); overflow-y: auto; }
  .whole .line { height: auto; white-space: normal; overflow-wrap: anywhere; }
  .line.similar { display: flex; gap: var(--space-2); width: 100%; padding: 0; border: 0; background: none; text-align: left; color: var(--color-pill-label); cursor: pointer; }
  .line.similar:disabled { cursor: default; opacity: 0.5; }
  .line.similar .key { color: var(--color-pill-label-secondary); flex: none; }
  .line.similar .title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .line.similar .go { flex: none; color: var(--color-pill-label-secondary); }
  /* What an answer used is read, not only opened: full colour with no page. */
  .line.used:disabled { opacity: 1; color: var(--color-pill-label); }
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
  .line.attention { color: var(--color-orange); }
  button.more-line { display: block; width: 100%; height: 20px; padding: 0; border-radius: 0; text-align: left; background: none; font-weight: 400; color: var(--color-pill-accent-text); }
  .keys { height: 42px; display: flex; align-items: flex-end; gap: var(--space-2); }
  button { font: 600 var(--text-subheadline) var(--font-system); height: 26px; padding: 0 var(--space-3); border-radius: var(--radius-control); border: 0; background: var(--color-pill-hover); color: var(--color-pill-label-secondary); }
  button.main { background: var(--color-accent); color: var(--color-on-accent); }
  .bad { color: var(--color-recording); }
  kbd { font: inherit; opacity: 0.7; margin-left: var(--space-1); }
  .hint { margin-left: auto; align-self: center; font-size: var(--text-footnote); color: var(--color-pill-label-tertiary); }
  h1.question, h1.one-line { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .answer { height: 80px; line-height: 20px; display: -webkit-box; -webkit-line-clamp: 4; line-clamp: 4; -webkit-box-orient: vertical; overflow: hidden; white-space: pre-line; overflow-wrap: anywhere; }
  .answer.thinking, .answer.failed { color: var(--color-pill-label-secondary); }
  .added { line-height: 20px; overflow-wrap: anywhere; color: var(--color-pill-label-secondary); }
  .more-row { height: 20px; display: flex; gap: var(--space-3); }
  .more-row .note { flex: 1; min-width: 0; line-height: 20px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--color-pill-label-secondary); font-size: var(--text-subheadline); }
  button.more { flex: none; height: 20px; padding: 0; background: none; color: var(--color-pill-accent-text); font-weight: 400; }
  /* docs/DESIGN.md, "Behaviour", in the pill's dark tokens: a disabled button keeps the card's
     button fill (never the accent) and shows its label in the tertiary colour (issue 525). */
  .time-left { position: absolute; left: 0; bottom: 0; width: 100%; height: 2px; background: var(--color-pill-accent-text); transform: scaleX(var(--used)); transform-origin: left; }
  .time-left.running { animation: fill var(--left) steps(var(--steps)) forwards; }
  @keyframes fill { to { transform: scaleX(1); } }
  button:disabled { color: var(--color-pill-label-tertiary); cursor: default; }
  button.main:disabled { background: var(--color-pill-hover); }
</style>
