// Document-start, named non-universal isolated world. The host only consumes
// receipts from the unique context of the proven root.
(() => {
  if (self !== top || Object.hasOwn(globalThis, 'noivardMainSelectionV1')) return;
  let receipt = null, serial = 0;
  const forget = () => { receipt = null; };
  const supportedFocus = () => document.hasFocus() && window.length === 0 &&
    !!document.body && !document.body.isContentEditable &&
    (document.activeElement === document.body || document.activeElement === document.documentElement) &&
    !document.querySelector('iframe,frame,object,embed,portal,fencedframe');
  const excerpt = () => { return /* SELECTION */; };
  for (const type of ['blur','focusin','pagehide','popstate','hashchange','visibilitychange',
                      'pointerdown','wheel','beforeinput','compositionstart']) {
    addEventListener(type, e => { if (e.isTrusted) forget(); }, true);
  }
  addEventListener('keydown', e => {
    if (!e.isTrusted) return;
    forget();
    if (e.repeat || e.isComposing || e.code !== 'KeyY' || !e.ctrlKey || !e.altKey ||
        e.shiftKey || e.metaKey || e.getModifierState('AltGraph') ||
        (e.target !== document.body && e.target !== document.documentElement) ||
        !supportedFocus() || serial === Number.MAX_SAFE_INTEGER) return;
    const wall = Date.now(), monotonic = performance.now(), source = location.href;
    // Synchronously capture at the trusted chord, not during asynchronous
    // retrieval, when even this same page may have replaced the selection.
    const selection = excerpt();
    if (selection) {
      receipt = Object.freeze({serial: ++serial, wall, monotonic, source,
                               selection: Object.freeze(selection)});
      const expires = serial; // Timer retains only an integer, never text.
      setTimeout(() => { if (receipt?.serial === expires) forget(); }, 500);
    }
    e.preventDefault();
  }, true);
  Object.defineProperty(globalThis, 'noivardMainSelectionV1', {value: Object.freeze({
    async take(source, after) {
      for (let i = 0; !receipt && i < 12; i++) {
        await new Promise(resolve => setTimeout(resolve, 15));
      }
      const captured = receipt;
      forget();
      if (!captured) return null;
      const age = performance.now() - captured.monotonic;
      const now = Date.now();
      if (!(age >= 0 && age <= 500) || captured.wall < after || captured.wall > after + 500 ||
          now < captured.wall || now - captured.wall > 500 || captured.source !== source ||
          location.href !== source || !supportedFocus()) return null;
      return {receipt: captured.serial, selection: captured.selection};
    }
  })});
})();
