<script lang="ts">
  // The microphone check: 24 bars shaped like a hill, driven by the live level. The level comes
  // from Rust (`onboarding-level`) while this screen is open.
  import { onDestroy, onMount } from 'svelte';
  import { commands, on } from '../lib/ipc';
  import { thisCopy } from '../lib/this-copy';
  import Status, { type Tone } from './Status.svelte';

  let { heard }: { heard: () => void } = $props();

  const BARS = 24;
  const shape = Array.from({ length: BARS }, (_, i) => 0.35 + 0.65 * Math.sin((Math.PI * (i + 0.5)) / BARS));
  let heights = $state(new Array<number>(BARS).fill(6));
  let live = $state(false);
  let tone = $state<Tone>('busy');
  let text = $state('Listening…');
  let working = false;
  // The name macOS's dialog shows: "HyperMe Dev" in the dev app (#849).
  let name = $state('');
  thisCopy().then((c) => (name = c.name), () => {});

  const stop = on('onboarding-level', ([raw, voice]) => {
    const level = raw ?? 0;
    live = level > 0.05;
    heights = shape.map((s) => Math.max(6, 2 * Math.round(30 * level * s * (0.75 + 0.25 * Math.random()))));
    if (voice && !working) {
      working = true;
      tone = 'ok';
      text = 'Working';
      heard();
    }
  });

  onMount(() => {
    commands.onboardingMic(true).catch((e) => {
      tone = 'bad';
      text = String(e);
    });
  });
  onDestroy(() => {
    stop.then((off) => off());
    commands.onboardingMic(false);
  });
</script>

<section class="screen" data-step="microphone">
  <h1>Check your microphone</h1>
  <p class="lead">{name ? `Say a few words. If macOS asks whether ${name} can use the microphone, allow it.` : 'Say a few words.'}</p>
  <div class="card meter-card">
    <div class="bars" class:live aria-hidden="true">{#each heights as h, i (i)}<i style:--h={h}><b></b><b></b></i>{/each}</div>
    <Status id="mic-state" {tone} {text} />
  </div>
</section>

<style>
  .meter-card { padding: var(--space-6) var(--space-6) var(--space-5); display: flex; flex-direction: column; gap: var(--space-4); align-items: center; }
  .bars { display: flex; align-items: center; gap: var(--space-1); height: 60px; }
  /* A bar is a 60 px slot drawn in three parts that move with transform only: two caps (5 × 3 px,
     round on their outer end) that slide apart, and a square body between them scaled to fill the
     gap. Scaling one rounded bar would flatten its ends. At rest the caps meet and the bar is the
     same 5 × 6 px pill as before. The parts meet edge to edge, so the translucent rest colour never
     doubles; `--h` is the bar's height in whole even pixels (6 to 60), so every edge lands on a pixel. */
  .bars i { position: relative; display: block; width: 5px; height: 60px; }
  .bars i::before, .bars b {
    position: absolute; left: 0; width: 5px;
    background: var(--color-control-border);
    transition: transform var(--duration-fast) var(--easing), background var(--duration-fast) var(--easing);
  }
  .bars i::before { content: ''; top: 29px; height: 2px; transform: scaleY(calc((var(--h) - 6) / 2)); }
  .bars b { height: 3px; }
  .bars b:first-child { top: 27px; border-radius: 2.5px 2.5px 0 0; transform: translateY(calc((6 - var(--h)) / 2 * 1px)); }
  .bars b:last-child { top: 30px; border-radius: 0 0 2.5px 2.5px; transform: translateY(calc((var(--h) - 6) / 2 * 1px)); }
  .bars.live i::before, .bars.live b { background: var(--color-accent); }
</style>
