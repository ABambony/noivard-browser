// Only in the named, non-universal isolated world. CDP runs installers in
// every frame; the host can only read the unique context of the proven root.
(() => {
  if (self !== top || Object.hasOwn(globalThis, 'noivardMainSelectionV1')) return;
  let observed = 0;
  const supportedFocus = () => document.hasFocus() && window.length === 0 &&
    !!document.body && !document.body.isContentEditable &&
    (document.activeElement === document.body || document.activeElement === document.documentElement) &&
    !document.querySelector('iframe,frame,object,embed,portal,fencedframe');
  addEventListener('blur', () => { observed = 0; }, true);
  addEventListener('focusin', () => { observed = 0; }, true);
  addEventListener('pagehide', () => { observed = 0; }, true);
  addEventListener('keydown', e => {
    if (!e.isTrusted) return; // Synthetic site events cannot arm or cancel a receipt.
    observed = 0;
    if (e.repeat || e.isComposing || e.code !== 'KeyY' || !e.ctrlKey || !e.altKey ||
        e.shiftKey || e.metaKey || e.getModifierState('AltGraph') ||
        (e.target !== document.body && e.target !== document.documentElement) || !supportedFocus()) return;
    observed = Date.now();
    e.preventDefault();
  }, true);
  // Never read selected text in the passive listener. Only the explicit
  // native accelerator can invoke take() over CDP; it consumes one receipt.
  Object.defineProperty(globalThis, 'noivardMainSelectionV1', {value: Object.freeze({
    async take(source, after) {
      for (let i = 0; !observed && i < 12; i++) {
        await new Promise(resolve => setTimeout(resolve, 15));
      }
      const then = observed;
      observed = 0;
      if (then < after || then > after + 500 || Date.now() - then > 500 ||
          location.href !== source || !supportedFocus()) return null;
      return /* SELECTION */;
    }
  })});
})();
