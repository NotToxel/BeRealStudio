// Recreate the sentinel with a keyed block when the visible count changes.
// This keeps filling a tall viewport until the next batch is off screen.
export function loadMore(node: HTMLElement, next: () => void) {
  const observer = new IntersectionObserver(entries => {
    if (!entries.some(entry => entry.isIntersecting) || !node.isConnected) return;
    observer.disconnect();
    next();
  }, { root: node.closest('.strip, #people-scroll'), rootMargin: '400px' });
  observer.observe(node);
  return { destroy: () => observer.disconnect() };
}
