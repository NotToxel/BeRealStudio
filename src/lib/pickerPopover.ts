// Keep the menu in the top layer without changing the editor's scroll position.
export function pickerPopover(panel: HTMLElement, options: {
  trigger: HTMLButtonElement;
  close: () => void;
  alignEnd?: boolean;
  rowPicker?: boolean;
}) {
  let { trigger, close, alignEnd, rowPicker } = options;

  function position(event?: Event) {
    if (event?.target instanceof Node && panel.contains(event.target)) return;
    const rect = trigger.getBoundingClientRect();
    let top = 8, bottom = innerHeight - 8, left = 8, right = innerWidth - 8;
    for (let parent = trigger.parentElement; parent; parent = parent.parentElement) {
      if (!/(auto|scroll|hidden|clip)/.test(getComputedStyle(parent).overflowY)) continue;
      const bounds = parent.getBoundingClientRect();
      if (rect.bottom <= bounds.top || rect.top >= bounds.bottom) return close();
      // A row picker needs to extend beyond its own short scrolling list.
      if (rowPicker && parent.matches('.saved-list')) continue;
      top = Math.max(top, bounds.top);
      bottom = Math.min(bottom, bounds.bottom);
      left = Math.max(left, bounds.left);
      right = Math.min(right, bounds.right);
    }
    const above = rect.top - top - 6;
    const below = bottom - rect.bottom - 6;
    const flip = below < 340 && above > below;
    panel.style.maxWidth = Math.max(0, right - left) + 'px';
    const x = alignEnd ? rect.right - panel.offsetWidth : rect.left;
    panel.style.left = Math.max(left, Math.min(x, right - panel.offsetWidth)) + 'px';
    panel.style.top = flip ? 'auto' : rect.bottom + 6 + 'px';
    panel.style.bottom = flip ? innerHeight - rect.top + 6 + 'px' : 'auto';
    panel.style.maxHeight = Math.max(0, flip ? above : below) + 'px';
  }

  panel.showPopover();
  position();
  panel.querySelector<HTMLElement>('input, button:not(:disabled)')?.focus({ preventScroll: true });
  window.addEventListener('scroll', position, true);
  window.addEventListener('resize', position);
  return {
    update(next: typeof options) {
      ({ trigger, close, alignEnd, rowPicker } = next);
      position();
    },
    destroy() {
      window.removeEventListener('scroll', position, true);
      window.removeEventListener('resize', position);
      queueMicrotask(() => {
        if (document.activeElement === document.body && trigger.isConnected) {
          trigger.focus({ preventScroll: true });
        }
      });
    }
  };
}
