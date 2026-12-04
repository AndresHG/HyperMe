<script lang="ts">
  // The details popover (specs/232-calendar, R-8): title, day and time, account, Join or Open in
  // Google Calendar. Drawn inside the window (DESIGN.md: never its own window); Esc closes. A
  // link that is not a web link shows as text and never opens (R-9).
  import type { EventRow } from '../lib/ipc';

  let { event, open, close }: { event: EventRow; open: () => void; close: () => void } = $props();
  let box = $state<HTMLElement>();
  $effect(() => {
    box?.focus();
  });
</script>

<div
  class="details"
  role="dialog"
  aria-label={event.title}
  tabindex="-1"
  bind:this={box}
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }}
>
  <h3>{event.title}</h3>
  <p class="when">{event.when}</p>
  {#if event.account}<p class="account">{event.account}</p>{/if}
  {#if event.link_text}<p class="link-text">{event.link_text}</p>{/if}
  <div class="actions">
    {#if event.join}<button class="primary" onclick={open}>Join</button>{/if}
    {#if event.google}<button onclick={open}>Open in Google Calendar</button>{/if}
    <button onclick={close}>Close</button>
  </div>
</div>

<style>
  .details { position: absolute; right: var(--space-4); top: var(--space-4); width: 280px; z-index: 5; padding: var(--space-4); border-radius: var(--radius-card); background: var(--color-content-bg); box-shadow: var(--shadow-popover); outline: none; }
  h3 { margin: 0 0 var(--space-1); font-size: var(--text-title3); font-weight: var(--weight-semibold); overflow-wrap: anywhere; }
  p { margin: 0 0 var(--space-1); color: var(--color-label-secondary); font-size: var(--text-callout); }
  .link-text { overflow-wrap: anywhere; -webkit-user-select: text; user-select: text; }
  .actions { display: flex; flex-wrap: wrap; gap: var(--space-2); margin-top: var(--space-3); }
  .actions button { font-size: var(--text-callout); padding: 0 var(--space-3); height: var(--control-height); border-radius: var(--radius-control); border: 1px solid var(--color-control-border); background: var(--color-control-bg); }
  .actions .primary { border: 0; background: var(--color-accent); color: var(--color-on-accent); }
</style>
