/** Whether a scroller holds more than it shows: none, more under what is in view, or its end is. */
export type Below = 'none' | 'more' | 'end';

/** Svelte action: tells `tell` which, now and on each change. macOS hides a scroll bar until it is used. */
export function moreBelow(node: HTMLElement, tell: (below: Below) => void) {
  const look = () => {
    const left = node.scrollHeight - node.clientHeight;
    tell(left <= 1 ? 'none' : left - node.scrollTop <= 1 ? 'end' : 'more');
  };
  const size = new ResizeObserver(look);
  size.observe(node);
  // New words in a box of the same size.
  const words = new MutationObserver(look);
  words.observe(node, { childList: true, characterData: true, subtree: true });
  node.addEventListener('scroll', look, { passive: true });
  return {
    destroy() {
      size.disconnect();
      words.disconnect();
      node.removeEventListener('scroll', look);
    },
  };
}
