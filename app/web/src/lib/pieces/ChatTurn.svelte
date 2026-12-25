<script lang="ts">
  // One turn of a chat thread: the question, then the answer as plain text with its links, never
  // HTML (spec 271, R-18). Shared by Home's Chat and the quick sheet's Chat tab (spec 391, R-20,
  // R-44, D-7). `failed` replaces the answer with why it failed; `pending` is an answer still
  // coming, "Thinking…" until its first words, always plain text, whoever writes it. The page adds its own buttons under it. `plain`:
  // a mail thread's turn (spec 381 R-27) or the agent's (spec 922 R-30), shown as plain text with no live link.
  // `note` is what HyperMe itself says under the agent's answer (R-14), apart so that Copy leaves it out.
  // `used` is what the agent's answer used (R-21); `onused` opens one by its place in the list.
  import type { Snippet } from 'svelte';
  import type { UsedItem } from '../ipc';

  let {
    question,
    answer,
    note = null,
    failed = null,
    pending = false,
    plain = false,
    used = [],
    onlink,
    onused,
    actions,
  }: {
    question: string;
    answer: string | null;
    note?: string | null;
    failed?: string | null;
    pending?: boolean;
    plain?: boolean;
    used?: UsedItem[];
    onlink: (href: string) => void;
    onused?: (at: number) => void;
    actions?: Snippet;
  } = $props();

  const shown = $derived([answer ?? '', ...(note ? [note] : [])].join('\n\n'));

  /** Plain text with its links: never HTML (R-18). A link stops before a sentence's `.`, `,`,
   * `:`, `;`, `?` or `!` at its end (#1161); `panel_chat::links` keeps the same rule, and both
   * tests read `chat-links.json`. */
  function pieces(text: string): { text: string; href?: string }[] {
    const out: { text: string; href?: string }[] = [];
    let at = 0;
    for (const m of text.matchAll(/https?:\/\/[^\s<>"')\]]+/g)) {
      const href = m[0].replace(/[.,:;?!]+$/, '');
      if (/^https?:\/\/$/.test(href)) continue;
      if (m.index > at) out.push({ text: text.slice(at, m.index) });
      out.push({ text: href, href });
      at = m.index + href.length;
    }
    if (at < text.length) out.push({ text: text.slice(at) });
    return out;
  }
</script>

<div class="turn" class:pending aria-busy={(pending && !answer) || undefined} data-piece="chat-turn">
  <p class="question">{question}</p>
  {#if failed !== null}
    <p class="answer failed">{failed}</p>
  {:else if pending}
    <p class="answer" class:thinking={!answer}>{answer || 'Thinking…'}</p>
  {:else if plain}
    <p class="answer">{shown}</p>
  {:else}
    <p class="answer">{#each pieces(shown) as p, k (k)}{#if p.href}<a href={p.href} onclick={(e) => { e.preventDefault(); onlink(p.href ?? ''); }}>{p.text}</a>{:else}{p.text}{/if}{/each}</p>
  {/if}
  {#if used.length}
    <div class="used">
      What Hyper used
      {#each used as item, i (i)}
        <button disabled={!item.opens} onclick={() => onused?.(i)}><span class="title">{item.title}</span><span>{item.when}{item.opens ? ' ↗' : ''}</span></button>
      {/each}
    </div>
  {/if}
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</div>

<style>
  .turn { padding: var(--space-3) 0; border-bottom: 1px solid var(--color-separator); }
  .question { font-weight: 600; margin: 0 0 var(--space-1); }
  .answer { margin: 0; white-space: pre-line; overflow-wrap: anywhere; line-height: 1.45; }
  .answer.failed, .answer.thinking { color: var(--color-label-secondary); }
  .used { margin-top: var(--space-2); color: var(--color-label-secondary); font-size: var(--text-callout); }
  .used button {
    display: flex; gap: var(--space-2); max-width: 100%; padding: var(--space-1) 0; border: 0; background: none;
    color: inherit; font: inherit; text-align: left; white-space: nowrap; cursor: pointer;
  }
  .used button:disabled { cursor: default; }
  .used .title { min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--color-label); }
  .actions { display: flex; gap: var(--space-1); margin-top: var(--space-1); }
</style>
