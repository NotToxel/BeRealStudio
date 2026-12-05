const dialogs: HTMLElement[] = [];
const focusable = 'button:not([disabled]), a[href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex="0"]';

export function dialogFocus(node: HTMLElement) {
  const previous = document.activeElement;
  dialogs.push(node);

  function controls() {
    return [...node.querySelectorAll<HTMLElement>(focusable)].filter(element => element.getClientRects().length);
  }

  queueMicrotask(() => {
    if (dialogs.at(-1) === node) (controls()[0] ?? node).focus();
  });

  function contain(event: KeyboardEvent) {
    if (event.key !== 'Tab' || dialogs.at(-1) !== node) return;
    const items = controls();
    const active = document.activeElement as HTMLElement | null;
    const edge = event.shiftKey ? items[0] : items.at(-1);
    if (!active || active === edge || !items.includes(active)) {
      event.preventDefault();
      (event.shiftKey ? items.at(-1) ?? node : items[0] ?? node).focus();
    }
  }

  document.addEventListener('keydown', contain);
  return {
    destroy() {
      const top = dialogs.at(-1) === node;
      dialogs.splice(dialogs.indexOf(node), 1);
      document.removeEventListener('keydown', contain);
      if (top && previous instanceof HTMLElement && previous.isConnected) previous.focus();
    },
  };
}
