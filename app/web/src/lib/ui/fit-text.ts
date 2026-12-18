// A text area that fits its text (#1050): never under `min` lines, growing with the text up to
// `max` lines, then it scrolls. A height the user gives it by hand, with its resize handle, stays.
// macOS 13's web view has no CSS `field-sizing`, so the height is set here. Chat's field grows
// the same way with code of its own (L-5); it can move to this one.

export interface FitText {
  min: number;
  max: number;
  /** The text, so the box fits again when it changes without typing. */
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
    const { min, max } = current;
    node.style.height = 'auto';
    const content = Math.min(Math.max(node.scrollHeight - pad, min * line), max * line);
    node.style.height = `${content + pad + border}px`;
    given = node.offsetHeight;
  }

  fit();
  node.addEventListener('input', fit);
  return {
    update(next: FitText) {
      current = next;
      fit();
    },
    destroy() {
      node.removeEventListener('input', fit);
    },
  };
}
