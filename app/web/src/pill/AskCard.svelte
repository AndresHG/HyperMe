<script lang="ts">
  // The question card (spec 507, R-23 to R-27a): what a deep task's agent asks while it waits, in
  // the middle of the draft panel. The page only tells which key or button it got; what that does is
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
  let field = $state<HTMLInputElement>();
  // A dictation is under way: its Esc and ↵ are its own (issue 561).
  let dictating = $state(false);

  const press = (press: AskPress) => commands.deepAskPress(ask.id, press);

  // Another question begins with an empty field.
  let textFor = '';
  $effect(() => {
    const now = `${ask.id} ${question?.at ?? 0}`;
    if (textFor !== now) {
      textFor = now;
      text = '';
    }
    if (ask.held) field?.focus();
  });

  function key(e: KeyboardEvent) {
    if (!ask.held || dictating || e.isComposing) return;
    const plain = !e.metaKey && !e.ctrlKey && !e.altKey;
    const take = (what: AskPress) => {
      e.preventDefault();
      press(e.repeat ? { kind: 'other' } : what);
    };
    if (e.metaKey && !e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'k') take({ kind: 'more' });
    else if (e.key === 'Escape') take({ kind: 'esc' });
    else if (e.key === 'Enter') take(text.trim() ? { kind: 'send', text } : { kind: 'enter' });
    else if (call && plain && e.key.toLowerCase() === 'a') take({ kind: 'allow' });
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
  onfocus={() => field?.focus()}
  onblur={() => {
    if (ask.held) commands.deepAskBlur(ask.id);
  }}
/>

<div class="ask">
  {#each lines as line, i (i)}<div class="quiet">{line}</div>{/each}
  {#if call}
    <div class="row"><span class="label">Server</span><span class="value">{call.server || 'none'}</span></div>
    <div class="row"><span class="label">Tool</span><span class="value">{call.tool}</span></div>
    {#if call.warning}<div class="warning">{call.warning}</div>{/if}
    <div class="arguments" aria-label="What it sends">
      {#each call.arguments as line, i (i)}<div class="argument"><Marked {line} /></div>{:else}<div class="quiet">It sends nothing with it</div>{/each}
      {#if call.cut}<div class="cut">There is more: show all of it before you allow it</div>{/if}
    </div>
  {:else if question}
    <h2>{#if question.of > 1}<span class="count">{`${question.at} of ${question.of} · `}</span>{/if}<Marked line={question.text} /></h2>
    {#each question.options as option, i (i)}
      <button class="option" aria-pressed={question.several ? option.picked : undefined} onclick={() => press({ kind: 'pick', n: i + 1 })}>
        <span class="digit">{i + 1}</span>
        <span class="words">
          <Marked line={option.label} />
          {#if option.description.text}<span class="about"><Marked line={option.description} /></span>{/if}
        </span>
        {#if question.several}<span class="check" aria-hidden="true">{option.picked ? '✓' : ''}</span>{/if}
      </button>
    {/each}
    <input class="field" bind:this={field} bind:value={text} aria-label="Your answer" placeholder={question.options.length ? 'Or type your answer' : 'Type your answer'} />
  {/if}
</div>

<style>
  .ask { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-2) var(--space-4); line-height: var(--leading-line); overflow-wrap: anywhere; }
  .ask > * { flex: none; }
  .quiet, .count, .cut { color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .row { display: flex; gap: var(--space-2); }
  .label { flex: none; width: calc(var(--space-8) + var(--space-6)); font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .value { flex: 1; min-width: 0; font-weight: var(--weight-semibold); }
  .warning { color: var(--color-red-text); }
  /* Each argument is a paragraph of its own, spaces and all, so none passes for two. */
  .arguments { padding: var(--space-1) var(--field-padding-x); border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-control); background: var(--color-fill); user-select: text; }
  .argument { white-space: pre-wrap; padding-left: var(--space-4); text-indent: calc(-1 * var(--space-4)); }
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
  .field { height: var(--control-height-large); padding: 0 var(--field-padding-x); box-sizing: border-box; border: var(--border-width) solid var(--color-control-border); border-radius: var(--radius-control); background: var(--color-fill); color: var(--color-label); font: var(--text-body) var(--font-system); outline: none; }
  .field::placeholder { color: var(--color-label-secondary); }
  .field:focus { border-color: var(--color-accent); box-shadow: 0 0 0 var(--focus-ring-width) var(--color-focus-ring); }
</style>
