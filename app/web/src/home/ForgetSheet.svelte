<script lang="ts">
  // Forget (specs/12-knowledge-base/forget.md, section 7, R-123 to R-129; docs/ux/learned-page.html,
  // #forget and #forgotten): the card with all that goes, what may go too and what stays, and after the
  // yes what is true. Rust says all of it and holds the card; this sends its number and what was ticked.
  import { tick } from 'svelte';
  import { commands, type ForgetSays } from '../lib/ipc';
  import { Button, Sheet } from '../lib/ui';
  import { dayOf } from '../lib/format';

  let {
    fact = $bindable(null),
    onforgotten,
  }: {
    /** The id of the fact, while the sheet is open. */
    fact: string | null;
    /** Something was erased. */
    onforgotten: () => void;
  } = $props();

  type Part = { what: string; day?: string | null; words: string[] };

  let says = $state<ForgetSays | null>(null);
  let ticked = $state<boolean[]>([]);
  let whole = $state<boolean[]>([]);
  let working = $state(false);
  // A second click must not say yes to a card that nobody has read (R-126).
  let early = $state(false);
  let cancel = $state<HTMLButtonElement>();
  let sheet = $state<HTMLDivElement>();
  let looks = 0;

  $effect(() => {
    if (fact !== null) look(fact);
  });

  async function look(id: string) {
    const mine = ++looks;
    says = null;
    let now: ForgetSays;
    try {
      now = await commands.knowledgeForgetCard(id);
    } catch (e) {
      now = { says: 'no', why: String(e), by_hand: false };
    }
    if (mine === looks && fact === id) await show(now);
  }

  async function show(now: ForgetSays) {
    says = now;
    ticked = now.says === 'card' ? now.card.choices.map(() => false) : [];
    whole = [];
    if (now.says === 'card' && now.card.again) {
      early = true;
      setTimeout(() => (early = false), 1000);
    }
    await tick();
    // What it says now is at its top, and a yes may have come from far down a long card.
    if (sheet?.parentElement) sheet.parentElement.scrollTop = 0;
    cancel?.focus();
  }

  async function yes(number: number) {
    if (working || early) return;
    working = true;
    const chosen = ticked.flatMap((is, n) => (is ? [n] : []));
    try {
      const now = await commands.knowledgeForget(number, chosen);
      working = false;
      await show(now);
      if (now.says !== 'card' && now.says !== 'no') onforgotten();
    } catch (e) {
      working = false;
      await show({ says: 'no', why: String(e), by_hand: false });
    }
  }

  function closed() {
    looks++;
    fact = null;
    says = null;
    // It waits for a card still being made, so none is left held.
    commands.knowledgeForgetClose().catch(() => {});
  }

  const reveal = () => commands.knowledgeReveal().catch((e) => show({ says: 'no', why: String(e), by_hand: false }));
</script>

{#snippet list(parts: Part[])}
  {#each parts as part, n (n)}
    <p class="part">
      <span>{part.what}{#if part.day}<span class="meta">{` · ${dayOf(part.day)}`}</span>{/if}</span>
      {#each part.words as words, n (n)}<span class="words">{words}</span>{/each}
    </p>
  {/each}
{/snippet}

{#snippet named(parts: Part[])}
  <ul>
    {#each parts as part, n (n)}<li>{part.what}{part.day ? `, ${dayOf(part.day)}` : ''}</li>{/each}
  </ul>
{/snippet}

<Sheet open={fact !== null} label="Forget" size="medium" busy={working} onclose={closed}>
  <div class="forget" id="forget" bind:this={sheet} aria-busy={working || says === null}>
    {#if says === null}
      <h2>Forget this?</h2>
      <p class="meta" role="status">Looking for its words…</p>
      <div class="foot"><Button bind:ref={cancel} onclick={closed}>Cancel</Button></div>
    {:else if says.says === 'card'}
      {@const card = says.card}
      {#if card.again}<p class="again" role="alert">Something changed. Look again</p>{/if}
      <h2>Forget this?</h2>
      <p class="fact">{card.words} <span class="meta">· {card.page}</span></p>
      <p class="meta">This cannot be undone.</p>
      <h3>This goes</h3>
      {@render list(card.goes)}
      <p class="meta">And what HyperMe’s own log has of it, with the source’s exact words.</p>
      {#if card.choices.length}
        <div class="head">
          <h3>These have the words too. Choose what else goes</h3>
          {#if card.choices.length > 3}<Button size="small" disabled={working} onclick={() => (ticked = ticked.map(() => true))}>Choose all</Button>{/if}
        </div>
        {#each card.choices as choice, n (n)}
          <div class="choice">
            <label>
              <input type="checkbox" class="ui-checkbox" disabled={working} bind:checked={ticked[n]} />
              <span>{choice.part.what}{` · ${[choice.place, choice.part.day && dayOf(choice.part.day)].filter(Boolean).join(', ')}`}</span>
            </label>
            {#if whole[n]}
              <span class="words all">{choice.all}</span>
            {:else}
              {#each choice.part.words as words, n (n)}<q class="words">{words}</q>{/each}
            {/if}
            {#if choice.all}<button class="link" aria-expanded={!!whole[n]} aria-label="{whole[n] ? 'Show less' : 'Show all'}: {choice.part.what}" onclick={() => (whole[n] = !whole[n])}>{whole[n] ? 'Show less' : 'Show all'}</button>{/if}
          </div>
        {/each}
      {/if}
      {#if card.stays.length}
        <h3>This stays</h3>
        {@render list(card.stays)}
      {/if}
      <p class="meta">{card.notes.join(' ')}</p>
      <h3>HyperMe cannot reach</h3>
      {#each card.out_of_reach as line (line)}<p class="meta">{line}</p>{/each}
      <div class="foot">
        <Button bind:ref={cancel} disabled={working} onclick={closed}>Cancel</Button>
        <!-- Return never says this yes (R-125): a click or Space does. -->
        <span class="red"><Button disabled={working || early} onkeydown={(e: KeyboardEvent) => e.key === 'Enter' && e.preventDefault()} onclick={() => yes(card.number)}>{working ? 'Forgetting…' : 'Forget'}</Button></span>
      </div>
    {:else if says.says === 'no'}
      <h2>Not forgotten</h2>
      <p role="alert">{says.why}</p>
      <div class="foot">
        {#if says.by_hand}<Button onclick={reveal}>Show in Finder</Button>{/if}
        <Button bind:ref={cancel} onclick={closed}>Done</Button>
      </div>
    {:else if says.says === 'forgotten'}
      <h2 role="status">Forgotten</h2>
      <div class="foot"><Button bind:ref={cancel} onclick={closed}>Done</Button></div>
    {:else if says.says === 'still'}
      <h2 role="status">Forgotten from your knowledge</h2>
      {#if says.parts.length}
        <p>The words are still in:</p>
        {@render named(says.parts)}
      {/if}
      {#if says.may.length}
        <p>{says.parts.length ? 'They may also be in:' : 'The words may still be in:'}</p>
        {@render named(says.may)}
      {/if}
      {#if says.short}<p class="meta">Some of its words are too short to look for elsewhere.</p>{/if}
      <div class="foot"><Button bind:ref={cancel} onclick={closed}>Done</Button></div>
    {:else if says.says === 'not_all'}
      <h2 role="alert">Not all was forgotten</h2>
      {#if says.pages.length}
        <p>These still have it:</p>
        {@render list(says.pages)}
      {/if}
      {#if says.still.length}
        <p>{says.pages.length ? 'The words are also in:' : 'The words are still in:'}</p>
        {@render named(says.still)}
      {/if}
      {#if says.may.length}
        <p>{says.pages.length || says.still.length ? 'They may also be in:' : 'The words may still be in:'}</p>
        {@render named(says.may)}
      {/if}
      {#if !says.again}<p class="meta">Take the line away in its file, and the rest goes when you open Knowledge.</p>{/if}
      <div class="foot">
        {#if says.again}<Button onclick={() => fact && look(fact)}>Look again</Button>
        {:else}<Button onclick={reveal}>Show in Finder</Button>{/if}
        <Button bind:ref={cancel} onclick={closed}>Done</Button>
      </div>
    {:else}
      <h2>Not all was forgotten</h2>
      <p role="alert">{says.why}</p>
      {#if says.gone.length}
        <p>Gone for good:</p>
        {@render named(says.gone)}
      {/if}
      {#if says.left.length}
        <p>Not deleted:</p>
        {@render named(says.left)}
      {/if}
      <p class="meta">
        {says.learned ? 'The fact is still in your knowledge.' : says.learned === false ? 'The fact is not in your knowledge any more.' : 'Whether the fact is still in your knowledge cannot be read now.'}
      </p>
      <div class="foot">
        {#if says.learned}<Button onclick={() => fact && look(fact)}>Look again</Button>{/if}
        <Button bind:ref={cancel} onclick={closed}>Done</Button>
      </div>
    {/if}
  </div>
</Sheet>

<style>
  h2 { margin: 0 0 var(--space-2); font-size: var(--text-title2); line-height: var(--leading-title2); font-weight: var(--weight-semibold); letter-spacing: normal; text-transform: none; color: var(--color-label); }
  /* The parts of the card, as the headings of Home's sheets. */
  h3 { margin: var(--space-4) 0 var(--space-2); font-size: var(--text-subheadline); font-weight: var(--weight-semibold); letter-spacing: .06em; text-transform: uppercase; color: var(--color-label-secondary); }
  .forget { overflow-wrap: anywhere; }
  p { margin: 0 0 var(--space-1); }
  .again { color: var(--color-red-text); margin-bottom: var(--space-2); }
  .meta { color: var(--color-label-secondary); font-size: var(--text-subheadline); line-height: var(--leading-subheadline); }
  .part, .choice { display: flex; flex-direction: column; align-items: flex-start; margin: 0 0 var(--space-2); }
  .words { font-size: var(--text-subheadline); line-height: var(--leading-subheadline); -webkit-user-select: text; user-select: text; }
  .words.all { white-space: pre-wrap; max-height: 160px; overflow-y: auto; }
  q { quotes: '“' '”'; }
  label { display: flex; align-items: flex-start; gap: var(--space-2); }
  .choice > :not(label) { margin-left: var(--space-5); }
  .link { padding: 0; border: 0; background: none; color: var(--color-accent-text); font: inherit; font-size: var(--text-subheadline); line-height: var(--leading-subheadline); }
  .head { display: flex; align-items: flex-end; justify-content: space-between; gap: var(--space-2); margin: var(--space-4) 0 var(--space-2); }
  .head h3 { margin: 0; }
  ul { margin: 0 0 var(--space-2); padding: 0; list-style: none; }
  /* In sight whatever the length of the card (R-123): it covers the sheet's own padding. */
  .foot {
    position: sticky; bottom: calc(-1 * var(--space-5)); display: flex; justify-content: flex-end; gap: var(--space-2);
    margin: var(--space-3) calc(-1 * var(--space-5)) calc(-1 * var(--space-5)); padding: var(--space-3) var(--space-5) var(--space-5);
    background: var(--color-content-bg); border-top: 1px solid var(--color-separator);
  }
  .red > :global(.button:not(:disabled)) { color: var(--color-red-text); }
</style>
