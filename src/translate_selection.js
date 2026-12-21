(() => {
  // No page inputs, parameters, text elsewhere, clipboard, or network.
  // Inspect the exact selection shape before calling Range::toString.
  const s = window.getSelection();
  if (!s || s.rangeCount !== 1 || s.isCollapsed) return null;
  const r = s.getRangeAt(0), boundary = r.startContainer;
  if (!boundary || boundary !== r.endContainer) return null;
  let n = boundary, len = r.endOffset - r.startOffset;
  // DOM's select-all-children of a plain span uses element boundaries. It is
  // equivalent to a text range only when exactly one direct Text child lies
  // between the two offsets; a tagged or multi-node range stays rejected.
  if (boundary.nodeType === 1 && len === 1) {
    n = boundary.childNodes[r.startOffset];
    if (!n || n.nodeType !== 3) return null;
    len = n.length;
  }
  if (!n || n.nodeType !== 3 || !n.isConnected || n.ownerDocument !== document) return null;
  if (len < 1) return null;
  if (len > 600) return {status: "long"};
  const excluded = 'form,input,textarea,select,option,button,[contenteditable],[role="textbox"],' +
    '[role="searchbox"],[aria-hidden="true"],[hidden],[inert],script,style,noscript,template,svg,iframe';
  let p = n.parentElement;
  if (!p || !document.body || !document.body.contains(p)) return null;
  const constraints = [];
  let ancestry = 0;
  for (; p; p = p.parentElement) {
    if (++ancestry > 72 || p.isContentEditable || p.matches(excluded)) return null;
    const v = window.getComputedStyle(p);
    if (!v || v.display === 'none' || v.visibility !== 'visible' || v.contentVisibility === 'hidden' ||
        !(Number(v.opacity) > 0)) return null;
    if (p !== document.body && p !== document.documentElement &&
        (v.overflowX !== 'visible' || v.overflowY !== 'visible')) {
      constraints.push([p.getBoundingClientRect(), v.overflowX !== 'visible', v.overflowY !== 'visible']);
    }
  }
  const rects = r.getClientRects();
  if (!rects || rects.length < 1 || rects.length > 80) return null;
  // Overflow wrappers use current client geometry; clipping vetoes the whole
  // selection rather than copying hidden parts of the line.
  let visible = false;
  for (const box of rects) {
    if (!(box.width > 0 && box.height > 0)) continue;
    if (!(box.left >= -0.5 && box.top >= -0.5 &&
          box.right <= window.innerWidth + 0.5 && box.bottom <= window.innerHeight + 0.5)) return null;
    for (const [limit, horizontal, vertical] of constraints) {
      if (horizontal && (box.left < limit.left - 0.5 || box.right > limit.right + 0.5)) return null;
      if (vertical && (box.top < limit.top - 0.5 || box.bottom > limit.bottom + 0.5)) return null;
    }
    visible = true;
  }
  if (!visible) return null;
  const text = r.toString();
  return typeof text === 'string' && text.length === len ? {status: "ok", text} : null;
})()
