<script lang="ts" module>
  // The open sheets, in the order they opened: Esc closes only the one on top, and only once, so
  // a question asked over a sheet (or opened by its Esc) is not closed by the same key. Each one
  // is drawn by its place here, so the one Esc closes is the one on top (#374, AC-2).
  const stack: { id: symbol; depth: number; box: () => HTMLElement | undefined }[] = [];

  /** Whether `node` is inside the sheet on top, or no sheet is open: a page's own keys work only
   *  then (#374, AC-1). */
  export function onTopSheet(node: Node | undefined): boolean {
    const top = stack[stack.length - 1];
    if (!top) return true;
    return !!node && !!top.box()?.contains(node);
  }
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
    busy = false,
    onclose,
    children,
  }: {
    open?: boolean;
    label: string;
    /** `large` for a page such as Settings, which lays out its own edges; `medium` for one
     *  item's details, as tall as its content; `alert` for a short question with its buttons.
     *  `medium` and `alert` keep their content off the sheet's edges themselves. */
    size?: 'large' | 'medium' | 'alert';
    /** Something is being done that cannot be left half way: neither Esc nor a click on the dimmed page
     *  closes it. */
    busy?: boolean;
    onclose?: () => void;
    children: Snippet;
  } = $props();

  function close() {
    if (busy) return;
    open = false;
    onclose?.();
  }

  const me = Symbol();
  const onTop = () => open && stack[stack.length - 1]?.id === me;
  let box = $state<HTMLDivElement>();
  // One above the sheet on top when it opened, so it is drawn over every sheet still open, even
  // after one under them closed (review of PR 775).
  let depth = $state(0);
  // The control in this sheet that last had the focus: where focus that falls to the page goes
  // back to (#662, AC-2). The page gives each sheet its default control the focus when it opens.
  let last: HTMLElement | null = null;

  // The controls Tab moves between, in order: enabled, shown, not taken out with tabindex="-1",
  // and one radio per group (the checked one, as WebKit does).
  function controls(): HTMLElement[] {
    if (!box) return [];
    const all = box.querySelectorAll<HTMLElement>('button, input, textarea, select, a[href], [tabindex]');
    return [...all].filter((el) => {
      if (el.tabIndex < 0 || el.matches(':disabled') || el.closest('[inert]') || el.getClientRects().length === 0) return false;
      if (!(el instanceof HTMLInputElement) || el.type !== 'radio' || el.checked || !el.name) return true;
      return !box!.querySelector(`input[type="radio"][name="${CSS.escape(el.name)}"]:checked`) && box!.querySelector(`input[type="radio"][name="${CSS.escape(el.name)}"]`) === el;
    });
  }

  // #662, AC-1: Tab and Shift+Tab go round the controls of the sheet on top, never to the page or
  // a sheet under it.
  function tab(e: KeyboardEvent) {
    if (!box) return;
    e.preventDefault();
    const list = controls();
    if (list.length === 0) return;
    const at = document.activeElement;
    let i = at instanceof HTMLElement ? list.indexOf(at) : -1;
    if (i === -1) {
      // From the sheet itself or a control Tab skips: the next one after it in the page's order.
      const after = at && box.contains(at) ? list.findIndex((el) => at.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING) : -1;
      i = e.shiftKey ? (after === -1 ? list.length : after) : (after === -1 ? -1 : after - 1);
    }
    list[(i + (e.shiftKey ? -1 : 1) + list.length) % list.length]?.focus();
  }

  // #662, AC-2: focus that falls to the page while this sheet is on top goes back into it, once
  // the page has had its turn to place it (its effects run before a timer).
  // It goes back to the control that lost it while that is still in the sheet (a focus given
  // while the sheet mounts is never seen as `last`; #1050), else to `last`.
  function fell(e: FocusEvent) {
    if (e.relatedTarget !== null || !onTop()) return;
    const lost = e.target;
    setTimeout(() => {
      if (!onTop() || !box) return;
      const now = document.activeElement;
      if (now !== null && now !== document.body && now !== document.documentElement) return;
      // A control that is gone or hidden takes no focus: then the next, and last the sheet's first.
      // The one that lost it is where the user is: nothing scrolls (a text area given its focus back
      // would scroll to the end of its selection). `last` is brought into view, as before.
      for (const [el, preventScroll] of [[lost, true], [last, false]] as const) {
        if (!(el instanceof HTMLElement) || !el.isConnected || !box.contains(el)) continue;
        // A control turned off under the user, as Play when a meeting is recorded: the sheet itself has
        // the focus, since the key meant for that control would press any other one (#1293).
        const to: HTMLElement = el.matches(':disabled') ? box : el;
        if (to === box) box.tabIndex = -1;
        to.focus({ preventScroll });
        if (box.contains(document.activeElement)) return;
      }
      controls()[0]?.focus();
    });
  }

  $effect(() => {
    if (!open) return;
    depth = (stack.at(-1)?.depth ?? -1) + 1;
    stack.push({ id: me, depth, box: () => box });
    return () => {
      const at = stack.findIndex((s) => s.id === me);
      if (at !== -1) stack.splice(at, 1);
    };
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.defaultPrevented || !onTop()) return;
    if (e.key === 'Tab' && !e.metaKey && !e.ctrlKey && !e.altKey && !e.isComposing) return tab(e);
    if (e.key !== 'Escape') return;
    // Handled here, even when the page keeps the sheet open to ask first.
    e.preventDefault();
    close();
  }}
/>

<svelte:document
  onfocusin={(e) => {
    if (!box || !(e.target instanceof HTMLElement) || e.target === box) return;
    // The sheet can have the focus only until something else does, or a click on its text would give it
    // the focus. Not on `blur`: another app in front is one too, and WebKit would drop the focus.
    box.removeAttribute('tabindex');
    if (box.contains(e.target)) last = e.target;
  }}
  onfocusout={fell}
/>

{#if open}
  <!-- A click on the dim moves no focus: a question it opens keeps its default button focused. -->
  <div
    class="dim"
    style:z-index={20 + 2 * depth}
    role="presentation"
    onmousedown={(e) => {
      e.preventDefault();
      close();
    }}
  ></div>
  <div bind:this={box} class="sheet" style:z-index={21 + 2 * depth} class:alert={size === 'alert'} class:medium={size === 'medium'} role="dialog" aria-modal="true" aria-label={label}>{@render children()}</div>
{/if}

<style>
  .dim { position: fixed; inset: 0; background: var(--color-scrim); z-index: 20; }
  .sheet {
    position: fixed; z-index: 21; left: 50%; top: calc(50% + var(--title-bar-height) / 2); transform: translate(-50%, -50%);
    width: clamp(640px, calc(100vw - 2 * var(--space-8)), 1040px);
    height: clamp(420px, calc(100vh - var(--title-bar-height) - 2 * var(--space-8)), 760px);
    border-radius: var(--radius-sheet); overflow: hidden; box-shadow: var(--shadow-sheet); background: var(--color-content-bg);
  }
  .sheet:focus { outline: none; }
  .sheet.medium { width: min(600px, calc(100vw - 2 * var(--space-8))); height: auto; max-height: calc(100vh - var(--title-bar-height) - 2 * var(--space-8)); overflow-y: auto; padding: var(--space-5); }
  .sheet.alert { width: min(420px, calc(100vw - 2 * var(--space-8))); height: auto; padding: var(--space-5); }
</style>
