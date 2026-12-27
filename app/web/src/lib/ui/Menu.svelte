<script lang="ts" module>
  /** One action in a menu, with its key shown on the right. */
  export interface MenuItem {
    id: string;
    label: string;
    /** A destructive action (Delete), drawn in red with a separator above it unless it comes first. */
    danger?: boolean;
    key?: string;
    /** A digit that picks it while the menu is open, shown before its label. */
    digit?: string;
  }
</script>

<script lang="ts">
  // Menu: a popover list of actions at a point (⌘K on a row). While it is open it takes the
  // arrow keys, Enter and Esc before the page does; a click outside closes it. It never takes
  // focus, so the field or row the user was on keeps it. It stays inside the window (#1093: a
  // row's "⋯" near the bottom opened its menu past the window's edge, out of reach). Opened from a
  // button (`above`, the button's top edge), it opens above the button when there is no room under
  // it, as a Mac pop-up does; otherwise, or at a point (⌘K), it moves up or left. A menu too wide
  // or too tall for the window is cut to it: long labels end in "…", and the list scrolls
  // (defaults of the design pass on #1096, the owner may veto them).
  let {
    items,
    open = $bindable(false),
    x = 0,
    y = 0,
    above,
    label = 'Actions',
    onpick,
  }: {
    items: MenuItem[];
    open?: boolean;
    x?: number;
    y?: number;
    /** The top edge of the button the menu was opened from, if any. */
    above?: number;
    label?: string;
    onpick: (id: string) => void;
  } = $props();

  let at = $state(0);
  let menu = $state<HTMLElement>();
  let left = $state(0);
  let top = $state(0);
  let placed = $state(false);
  // Placed once drawn, so its own size is known; before the frame is painted. It keeps the
  // window's inset (--space-2) and, above a button, the gap under menus (--space-1). It stays
  // hidden until placed: WebKit can run the page's script before its stylesheet applies, and a
  // menu open from the start then had no tokens and no size yet, and stayed at the window's
  // corner (#1116). It is placed again on the next frame, once the tokens and its own styles are
  // in. Until then it takes no keys either: Enter must not pick from a menu nobody sees.
  $effect(() => {
    if (!menu) {
      placed = false;
      return;
    }
    const el = menu;
    void items.length;
    const want = { x, y, above };
    let frame = 0;
    const place = () => {
      const space = (name: string) => parseFloat(getComputedStyle(el).getPropertyValue(name));
      const inset = space('--space-2');
      if (Number.isNaN(inset) || getComputedStyle(el).position !== 'fixed') {
        frame = requestAnimationFrame(place);
        return;
      }
      const inside = (to: number, size: number, room: number) => Math.max(inset, Math.min(to, room - size - inset));
      const height = el.offsetHeight;
      const up = want.above === undefined ? -1 : want.above - space('--space-1') - height;
      left = inside(want.x, el.offsetWidth, innerWidth);
      top = want.y + height > innerHeight - inset && up >= inset ? up : inside(want.y, height, innerHeight);
      placed = true;
    };
    place();
    return () => cancelAnimationFrame(frame);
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
    if (!open || !placed) return;
    const digit = e.metaKey || e.ctrlKey || e.altKey ? -1 : items.findIndex((i) => i.digit === e.key);
    if (digit >= 0) {
      pick(digit);
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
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
  <div class="menu" role="menu" aria-label={label} bind:this={menu} style:left="{left}px" style:top="{top}px" style:visibility={placed ? null : 'hidden'}>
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
        {#if item.digit}<span class="digit">{item.digit}</span>{/if}<span class="label">{item.label}</span>{#if item.key}<kbd>{item.key}</kbd>{/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .menu {
    /* max-content: its width never depends on where it last sat, so it is measured right. */
    position: fixed; z-index: 10; width: max-content; min-width: 200px;
    max-width: calc(100vw - 2 * var(--space-2)); max-height: calc(100vh - 2 * var(--space-2)); overflow-y: auto; padding: var(--space-1); border-radius: var(--radius-card);
    border: var(--border-width) solid var(--color-separator); background: var(--color-content-bg); box-shadow: var(--shadow-popover);
  }
  [role='menuitem'] {
    display: flex; justify-content: space-between; gap: var(--space-5);
    padding: var(--space-2) var(--space-2); border-radius: var(--radius-control);
  }
  .digit { flex: none; margin-right: calc(-1 * var(--space-3)); color: var(--color-label-secondary); font-variant-numeric: tabular-nums; }
  .label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [role='menuitem'].on { background: var(--color-accent-selected); }
  /* A separator sits between items only: a destructive item that comes first gets none (#1098). */
  [role='menuitem'].danger { color: var(--color-red-text); position: relative; }
  [role='menuitem'].danger:not(:first-child) { margin-top: var(--space-2); }
  [role='menuitem'].danger:not(:first-child)::before { content: ''; position: absolute; left: var(--space-2); right: var(--space-2); top: calc(-1 * var(--space-1) - var(--border-width)); border-top: var(--border-width) solid var(--color-separator); }
  kbd { flex: none; font: var(--text-subheadline) var(--font-system); color: var(--color-label-secondary); }
</style>
