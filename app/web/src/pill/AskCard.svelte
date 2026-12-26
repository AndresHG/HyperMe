<script module lang="ts">
  // What is typed for the question on the card, kept while an alert or another card has its place:
  // text the user typed is never lost (spec 1291 R-6).
  let typed = { to: '', text: '' };
</script>

<script lang="ts">
  // The question card (spec 507, R-23 to R-27a): what a deep task's agent asks while it waits, or
  // HyperMe itself before a project's tool servers start (R-65), in the middle of the draft panel. The page only tells which key or button it got; what that does is
  // Rust's to say (`deep_draft::ask`). A click gives the card the keyboard: before it, keys go to the
  // app in front.
  import { onMount } from 'svelte';
  import { commands, on, type Card } from '../lib/ipc';
  import type { AskPress } from '../lib/bindings';
  import Marked from './Marked.svelte';

  type Ask = NonNullable<Extract<Card, { kind: 'command' }>['ask']>;
  let { ask, lines, text = $bindable('') }: { ask: Ask; lines: string[]; text?: string } = $props();
  const question = $derived(ask.question ?? null);
  const call = $derived(ask.call ?? null);
  const servers = $derived(ask.servers ?? null);
  // What only `A` allows.
  const allows = $derived(servers ?? call);
  let field = $state<HTMLInputElement>();
  let box = $state<HTMLElement>();
  let end = $state<HTMLElement>();
  // A dictation is under way: its Esc and ↵ are its own (issue 561).
  let dictating = $state(false);

  const press = (press: AskPress) => commands.deepAskPress(ask.id, press);

  // Another question begins with an empty field, and at its top; the same one, back, with its words.
  let textFor = '';
  let focused = false;
  $effect(() => {
    const now = `${ask.id} ${question?.at ?? 0}`;
    if (textFor !== now) {
      textFor = now;
      text = typed.to === now ? typed.text : '';
      box?.scrollTo(0, 0);
      focused = false;
    }
    // A redraw never takes the keyboard from an option or a button the user tabbed to. A click on one
    // leaves the keyboard nowhere in WebKit: then it comes back here.
    if (ask.held && !(focused && document.activeElement instanceof HTMLButtonElement)) focus();
    focused = ask.held;
  });
  // After the one above, which says whose words these are.
  $effect(() => {
    typed = { to: textFor, text };
  });
  // A question's field, or a tool's card itself, so the arrow keys scroll it.
  const focus = () => (field ?? box)?.focus({ preventScroll: true });

  // `A` waits until the end of what the tool would send, or of the servers' card, has been in view:
  // the card scrolls.
  $effect(() => {
    if (!end || !allows?.may_allow || call?.cut || allows.seen) return;
    const id = ask.id;
    const seen = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) commands.deepAskPress(id, { kind: 'seen' });
    }, { root: box, threshold: 1 });
    seen.observe(end);
    return () => seen.disconnect();
  });

  function key(e: KeyboardEvent) {
    // The dictation's own key presses no button either.
    if (ask.held && dictating && (e.key === 'Enter' || e.key === ' ') && e.target instanceof HTMLButtonElement) e.preventDefault();
    if (!ask.held || dictating || e.isComposing) return;
    const plain = !e.metaKey && !e.ctrlKey && !e.altKey;
    const take = (what: AskPress) => {
      e.preventDefault();
      press(e.repeat ? { kind: 'other' } : what);
    };
    // A button the user tabbed to does its own thing: Enter on "No answer" never sends one, and on
    // Cancel starts nothing.
    if ((question || servers) && e.key === 'Enter' && e.target instanceof HTMLButtonElement) press({ kind: 'other' });
    else if (e.metaKey && !e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'k') take({ kind: 'more' });
    else if (e.key === 'Escape') take({ kind: 'esc' });
    else if (e.key === 'Enter') take(text.trim() ? { kind: 'send', text } : { kind: 'enter' });
    else if (allows && plain && e.key.toLowerCase() === 'a') take({ kind: 'allow' });
    // A digit picks while nothing is typed; after that it is part of the answer.
    else if (question && plain && !text && Number(e.key) >= 1 && Number(e.key) <= question.options.length) take({ kind: 'digit', n: Number(e.key) });
    else press({ kind: 'other' });
  }

  onMount(() => {
    // A dictation started with the cursor here writes the answer; only the user sends it.
    const offText = on('edit-text', (words) => {
      if (!field) return;
      const start = field.selectionStart ?? text.length;
      const spaced = start && !/\s$/.test(text.slice(0, start)) ? ` ${words}` : words;
      field.setRangeText(spaced, start, field.selectionEnd ?? start, 'end');
      field.dispatchEvent(new Event('input', { bubbles: true }));
      field.focus();
    });
    const offPhase = on('ask-phase', (phase) => (dictating = phase !== 'idle'));
    return () => {
      offText.then((off) => off());
      offPhase.then((off) => off());
    };
  });
</script>

<svelte:window
  onkeydown={key}
  onpointerdown={() => {
    if (!ask.held || !document.hasFocus()) commands.deepAskHold(ask.id);
  }}
  onfocus={() => {
    if (ask.held) focus();
  }}
  onblur={() => {
    if (ask.held) commands.deepAskBlur(ask.id);
  }}
/>

<div class="ask" bind:this={box} tabindex="-1">
  {#each call ? lines.slice(0, 1) : lines as line, i (i)}<div class="quiet">{line}</div>{/each}
  {#if call}
    <h2>{call.may_allow ? 'Let the agent use this tool once?' : 'The agent wants to use this tool'}</h2>
    <!-- R-71: its name stands out from what HyperMe says of it. -->
    {#each lines.slice(1) as line, i (i)}<div>{#if call.server && line.startsWith(`${call.server} says `)}<strong>{call.server}</strong>{line.slice(call.server.length)}{:else}{line}{/if}</div>{/each}
    <div class="row"><span class="label">Server</span><span class="value">{call.server || 'Not named'}</span></div>
    <div class="row"><span class="label">Tool</span><span class="value">{call.tool}</span></div>
    {#if call.warning}<div class="warning">{call.warning}</div>{/if}
    <div class="quiet" id="ask-sends">What it sends</div>
    <div class="arguments" role="group" aria-labelledby="ask-sends">
      {#each call.arguments as line, i (i)}<div class="argument"><Marked {line} /></div>{:else}<div class="quiet">It sends nothing</div>{/each}
      {#if call.cut}<div class="cut">{call.may_allow ? 'There is more: show all of it before you allow it' : 'There is more'}</div>{/if}
      <div class="end" bind:this={end}></div>
    </div>
  {:else if servers}
    {#each servers.servers as server, i (i)}
      <!-- Each part in marks of its own, spaces and all, so none passes for another or for our words. -->
      <div class="server">
        <strong>{server.name}</strong> {server.does}
        {#each server.parts as part, j (j)}{j ? ' ' : ''}<code class="part">{part}</code>{/each}
        {#if server.sets.length}<span class="quiet">with</span> {#each server.sets as set, j (j)}{j ? ' ' : ''}<code class="part">{set}</code>{/each}{/if}
      </div>
    {/each}
    {#if servers.not_used.length}
      <div class="quiet">Not used:</div>
      {#each servers.not_used as left, i (i)}<div class="quiet"><code class="part">{left.name}</code> {left.why}</div>{/each}
    {/if}
    <div class="quiet">{servers.not_read}</div>
    {#each servers.after as line, i (i)}<div>{line}</div>{/each}
    <div class="end" bind:this={end}></div>
  {:else if question}
    <h2 id="ask-question">{#if question.of > 1}<span class="count">{`${question.at} of ${question.of} · `}</span>{/if}<Marked line={question.text} /></h2>
    {#if question.several}<div class="quiet">Choose one or more</div>{/if}
    {#each question.options as option, i (i)}
      <!-- What is typed goes in place of what is picked. -->
      {@const picked = option.picked && !text.trim()}
      <button class="option" aria-pressed={question.several ? picked : undefined} onclick={() => press({ kind: 'pick', n: i + 1 })}>
        <span class="digit">{i + 1}</span>
        <span class="words">
          <Marked line={option.label} />
          {#if option.description.text}<span class="about"><Marked line={option.description} /></span>{/if}
        </span>
        {#if question.several}<span class="check" aria-hidden="true">{picked ? '✓' : ''}</span>{/if}
      </button>
    {/each}
    <input class="field" bind:this={field} bind:value={text} aria-label="Your answer" aria-describedby="ask-question" placeholder={question.options.length ? 'Or type your answer instead' : 'Type your answer'} />
  {/if}
</div>

<style>
  .ask { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-2) var(--space-4); line-height: var(--leading-line); overflow-wrap: anywhere; outline: none; }
  .ask > * { flex: none; }
  .quiet, .count, .cut { color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .row { display: flex; gap: var(--space-2); }
  .label { flex: none; width: calc(var(--space-8) + var(--space-6)); font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .value { flex: 1; min-width: 0; font-weight: var(--weight-semibold); }
  .warning { color: var(--color-orange-text); }
  /* Each argument is a paragraph of its own, spaces and all, so none passes for two. */
  .arguments { padding: var(--space-1) var(--field-padding-x); border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-control); background: var(--color-fill); user-select: text; }
  .argument { white-space: pre-wrap; padding-left: var(--space-4); text-indent: calc(-1 * var(--space-4)); }
  .end { height: var(--border-width); }
  /* The last point of the last line: that line whole in view is the end. The gap above it is not more to read. */
  .ask > .end { margin-top: calc(-1 * (var(--space-1) + var(--border-width))); }
  .server { padding-bottom: var(--space-1); user-select: text; }
  /* One box however many lines it takes: a line of it in a box of its own would read as another part
     (R-65, AC-86). Its first line stands on the line of the words before it. */
  .part { display: inline-block; vertical-align: top; max-width: 100%; min-height: calc(var(--leading-line) + 2 * var(--border-width)); margin: calc(-1 * var(--border-width)) 0 var(--space-1); padding: 0 var(--space-1); border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-small); background: var(--color-fill); font: inherit; white-space: pre-wrap; }
  h2 { margin: var(--space-1) 0; font: var(--weight-semibold) var(--text-body) var(--font-system); line-height: var(--leading-line); }
  .count { font-weight: var(--weight-regular); }
  .option { display: flex; align-items: baseline; gap: var(--space-2); padding: var(--space-1) var(--field-padding-x); border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-control); background: transparent; color: var(--color-label); font: var(--text-body) var(--font-system); line-height: var(--leading-line); text-align: left; cursor: default; overflow-wrap: anywhere; }
  .option:hover { background: var(--color-hover); }
  .option[aria-pressed='true'] { background: var(--color-accent-soft); border-color: var(--color-accent); }
  .option:active { background: var(--color-pressed); }
  .digit { flex: none; font-variant-numeric: tabular-nums; color: var(--color-label-secondary); }
  .words { flex: 1; min-width: 0; }
  .about { display: block; font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .check { flex: none; width: var(--space-4); text-align: center; color: var(--color-accent-text); }
  .field { margin-top: var(--space-1); height: var(--control-height-large); padding: 0 var(--field-padding-x); box-sizing: border-box; border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-control); background: var(--color-fill); color: var(--color-label); font: var(--text-body) var(--font-system); outline: none; }
  .field::placeholder { color: var(--color-label-secondary); }
  .field:focus { border-color: var(--color-accent); box-shadow: 0 0 0 var(--focus-ring-width) var(--color-focus-ring); }
</style>
