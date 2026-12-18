// A text area that fits its text (#1050): never under `min` lines, growing with the text up to
// `max` lines, then it scrolls. A height the user gives it by hand, with its resize handle, stays.
// macOS 13's web view has no CSS `field-sizing`, so the height is set here. Chat's field grows
// the same way with code of its own (L-5); it can move to this one.

export interface FitText {
  min: number;
  max: number;
  /** The text: the box fits again when it changes, typed or set by code. */
  text: string;
}

export function fitText(node: HTMLTextAreaElement, options: FitText) {
  let current = options;
  let given = 0; // the height this last gave the box; any other is the user's own

  function fit() {
    if (given && Math.abs(node.offsetHeight - given) > 1) return;
    const s = getComputedStyle(node);
    const line = parseFloat(s.lineHeight);
    const pad = parseFloat(s.paddingTop) + parseFloat(s.paddingBottom);
    const border = parseFloat(s.borderTopWidth) + parseFloat(s.borderBottomWidth);
    // Measuring shrinks the box for a moment, which would scroll whatever holds it back up:
    // every scrolled ancestor keeps its place (review of #1066).
    const kept: [Element, number][] = [];
    for (let a = node.parentElement; a; a = a.parentElement) if (a.scrollTop) kept.push([a, a.scrollTop]);
    node.style.height = 'auto';
    const content = Math.min(Math.max(node.scrollHeight - pad, current.min * line), current.max * line);
    node.style.height = `${content + pad + border}px`;
    for (const [a, top] of kept) a.scrollTop = top;
    given = node.offsetHeight;
  }

  fit();
  // A narrower window wraps the same text onto more lines.
  addEventListener('resize', fit);
  return {
    update(next: FitText) {
      const changed = next.text !== current.text || next.min !== current.min || next.max !== current.max;
      current = next;
      if (changed) fit();
    },
    destroy() {
      removeEventListener('resize', fit);
    },
  };
}
