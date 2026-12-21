<script lang="ts">
  // A first dictation into the box, with its time from key release. A copy that does not listen
  // to the dictation key (the dev app without HYPERME_DEV_KEYS=1) shows one line instead, and
  // Rust lets Done light up without a dictation (#849 AC-1, card #850).
  import { onDestroy, onMount, tick } from 'svelte';
  import { commands, on } from '../lib/ipc';
  import { thisCopy } from '../lib/this-copy';
  import Status, { type Tone } from './Status.svelte';

  let { pasted }: { pasted: () => void } = $props();

  // Unknown until Rust answers: neither the box nor the line shows before then.
  let listens = $state<boolean | null>(null);
  let box = $state<HTMLTextAreaElement>();
  let tone = $state<Tone>('');
  let text = $state('');

  const stop = on('dictation-pasted', (ms) => {
    tone = 'ok';
    text = `Pasted in ${(ms / 1000).toFixed(2)} s`;
    pasted();
  });
  onMount(async () => {
    try {
      listens = (await thisCopy()).listens_to_keys;
      if (!listens) return;
      await commands.onboardingTry();
      await tick();
      box?.focus();
    } catch (e) {
      tone = 'bad';
      text = String(e);
    }
  });
  onDestroy(() => stop.then((off) => off()));
</script>

<section class="screen" data-step="try">
  <h1>Try it</h1>
  {#if listens === false}
    <p class="lead" id="try-no-key">This test copy doesn't listen to the dictation key, so there is nothing to try here.</p>
  {:else if listens}
    <p class="lead">Click in the box, hold <kbd>fn</kbd> and say anything. Let go when you are done.</p>
    <textarea bind:this={box} id="try-box" placeholder="Your words appear here"></textarea>
  {/if}
  <div class="result"><Status id="try-state" large {tone} {text} /></div>
</section>

<style>
  textarea {
    width: 100%; height: 160px; padding: var(--space-4); border-radius: var(--radius-sheet); resize: none;
    background: var(--color-content-bg); color: var(--color-label); border: 1px solid var(--color-control-border);
    font: var(--text-title3)/1.5 var(--font-system); transition: border-color var(--duration-fast) var(--easing), box-shadow var(--duration-fast) var(--easing);
  }
  textarea:focus { outline: 0; border-color: var(--color-accent); box-shadow: 0 0 0 3px var(--color-accent-soft); }
  kbd { font: 600 var(--text-subheadline) var(--font-system); padding: 0 var(--space-2); border-radius: var(--radius-small); background: var(--color-content-bg); border: 1px solid var(--color-control-border); border-bottom-width: 2px; color: var(--color-label); }
  .result { margin-top: var(--space-4); min-height: 20px; }
</style>
