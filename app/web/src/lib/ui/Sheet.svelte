<script lang="ts" module>
  // The open sheets, in the order they opened: Esc closes only the one on top, and only once, so
  // a question asked over a sheet (or opened by its Esc) is not closed by the same key.
  const stack: symbol[] = [];
</script>

<script lang="ts">
  // Sheet: a dialog inside the window, over a dimmed page (Settings in Home). It is part of the
  // page, inside the window's native frame, so macOS never draws a square shadow around it
  // (docs/DESIGN.md). A click on the dimmed page or Esc closes it. Its content exists only while
  // it is open.
  import type { Snippet } from 'svelte';

  let {
    open = $bindable(false),
    label,
    size = 'large',
    onclose,
    children,
  }: {
    open?: boolean;
    label: string;
    /** `large` for a page such as Settings, which lays out its own edges; `medium` for one
     *  item's details, as tall as its content; `alert` for a short question with its buttons.
     *  `medium` and `alert` keep their content off the sheet's edges themselves. */
    size?: 'large' | 'medium' | 'alert';
    onclose?: () => void;
    children: Snippet;
  } = $props();

  function close() {
    open = false;
    onclose?.();
  }

  const me = Symbol();
  $effect(() => {
    if (!open) return;
    stack.push(me);
    return () => {
      const at = stack.indexOf(me);
      if (at !== -1) stack.splice(at, 1);
    };
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (!open || e.key !== 'Escape' || e.defaultPrevented || stack[stack.length - 1] !== me) return;
    // Handled here, even when the page keeps the sheet open to ask first.
    e.preventDefault();
    close();
  }}
/>

{#if open}
  <!-- A click on the dim moves no focus: a question it opens keeps its default button focused. -->
  <div
    class="dim"
    role="presentation"
    onmousedown={(e) => {
      e.preventDefault();
      close();
    }}
  ></div>
  <div class="sheet" class:alert={size === 'alert'} class:medium={size === 'medium'} role="dialog" aria-modal="true" aria-label={label}>{@render children()}</div>
{/if}

<style>
  .dim { position: fixed; inset: 0; background: var(--color-scrim); z-index: 20; }
  .sheet {
    position: fixed; z-index: 21; left: 50%; top: calc(50% + var(--title-bar-height) / 2); transform: translate(-50%, -50%);
    width: clamp(640px, calc(100vw - 2 * var(--space-8)), 1040px);
    height: clamp(420px, calc(100vh - var(--title-bar-height) - 2 * var(--space-8)), 760px);
    border-radius: var(--radius-sheet); overflow: hidden; box-shadow: var(--shadow-sheet); background: var(--color-content-bg);
  }
  .sheet.medium { width: min(600px, calc(100vw - 2 * var(--space-8))); height: auto; max-height: calc(100vh - var(--title-bar-height) - 2 * var(--space-8)); overflow-y: auto; padding: var(--space-5); }
  .sheet.alert { width: min(420px, calc(100vw - 2 * var(--space-8))); height: auto; padding: var(--space-5); }
</style>
