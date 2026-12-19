<script lang="ts" module>
  /** One action in a menu, with its key shown on the right. */
  export interface MenuItem {
    id: string;
    label: string;
    /** A destructive action (Delete), drawn in red with a separator above it. */
    danger?: boolean;
    key?: string;
  }
</script>

<script lang="ts">
  // Menu: a popover list of actions at a point (⌘K on a row). While it is open it takes the
  // arrow keys, Enter and Esc before the page does; a click outside closes it. It never takes
  // focus, so the field or row the user was on keeps it. It stays inside the window: at a point
  // too near the bottom or the right edge it moves up or left, as a Mac menu does (#1093: a row's
  // "⋯" near the bottom opened its menu past the window's edge, out of reach).
  let {
    items,
    open = $bindable(false),
    x = 0,
    y = 0,
    label = 'Actions',
    onpick,
  }: { items: MenuItem[]; open?: boolean; x?: number; y?: number; label?: string; onpick: (id: string) => void } =
    $props();

  let at = $state(0);
  let menu = $state<HTMLElement>();
  let left = $state(0);
  let top = $state(0);
  // The window's inset the menu keeps (--space-2).
  const INSET = 8;
  const inside = (at: number, size: number, room: number) => Math.max(INSET, Math.min(at, room - size - INSET));

  // Placed once drawn, so its own size is known; before the frame is painted.
  $effect(() => {
    if (!menu) return;
    void items.length;
    left = inside(x, menu.offsetWidth, innerWidth);
    top = inside(y, menu.offsetHeight, innerHeight);
  });

  $effect(() => {
    if (open) at = 0;
  });

  function pick(i: number) {
    const item = items[i];
    open = false;
    if (item) onpick(item.id);
  }

  function onkeydown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      at = (at + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % Math.max(1, items.length);
    } else if (e.key === 'Enter') {
      pick(at);
    } else if (e.key === 'Escape' || (e.metaKey && e.key === 'k')) {
      open = false;
    } else {
      return;
    }
    e.preventDefault();
    e.stopImmediatePropagation();
  }
</script>

<svelte:window onkeydowncapture={onkeydown} onmousedown={() => (open = false)} />

{#if open}
  <div class="menu" role="menu" aria-label={label} bind:this={menu} style:left="{left}px" style:top="{top}px">
    {#each items as item, i (item.id)}
      <div
        role="menuitem"
        tabindex="-1"
        class:on={i === at}
        class:danger={item.danger}
        onmouseenter={() => (at = i)}
        onmousedown={(e) => {
          e.preventDefault();
          e.stopPropagation();
          pick(i);
        }}
      >
        {item.label}{#if item.key}<kbd>{item.key}</kbd>{/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .menu {
    /* max-content: its width never depends on where it last sat, so it is measured right. */
    position: fixed; z-index: 10; width: max-content; min-width: 200px; padding: var(--space-1); border-radius: var(--radius-card);
    border: var(--border-width) solid var(--color-separator); background: var(--color-content-bg); box-shadow: var(--shadow-popover);
  }
  [role='menuitem'] {
    display: flex; justify-content: space-between; gap: var(--space-5);
    padding: var(--space-2) var(--space-2); border-radius: var(--radius-control);
  }
  [role='menuitem'].on { background: var(--color-accent-selected); }
  [role='menuitem'].danger { color: var(--color-red-text); position: relative; margin-top: var(--space-2); }
  [role='menuitem'].danger::before { content: ''; position: absolute; left: var(--space-2); right: var(--space-2); top: calc(-1 * var(--space-1) - var(--border-width)); border-top: var(--border-width) solid var(--color-separator); }
  kbd { font: var(--text-subheadline) var(--font-system); color: var(--color-label-secondary); }
</style>
