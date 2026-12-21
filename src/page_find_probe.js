// The host runs this expression only in selected, already-live ordinary
// main documents. Scan receives no user query; all matching is native.
(args) => {
    "use strict";
    const MAX_DEPTH = 24;
    const MAX_INDEX = 4096;
    const MAX_VISITS = 4096;
    const MAX_NODES = 512;
    const MAX_NODE = 4096;
    const MAX_TEXT = 36000; // UTF-16 code units, not bytes
    const MAX_RECTS = 128;
    const BUDGET_MS = 50;
    const excluded = new Set([
        "SCRIPT", "STYLE", "TEMPLATE", "NOSCRIPT", "TITLE", "FORM", "INPUT",
        "TEXTAREA", "SELECT", "OPTION", "OPTGROUP", "DATALIST", "OUTPUT",
        "BUTTON", "IFRAME", "FRAME", "FRAMESET", "OBJECT", "EMBED", "SVG",
        "MATH", "CANVAS", "VIDEO", "AUDIO",
    ]);
    const controls =
        '[role="textbox" i],[role="searchbox" i],[role="combobox" i],' +
        '[role="spinbutton" i],[role^="textbox " i],[role^="searchbox " i],' +
        '[role^="combobox " i],[role^="spinbutton " i],[aria-hidden="true" i]';
    const doc = performance.timeOrigin;
    if (!Number.isFinite(doc) || doc <= 0 || window !== window.top ||
        !document.body || !document.documentElement) {
        return args && args.mode === "reveal" ? { ok: false } : { doc: 0, nodes: [], cut: false };
    }

    // Check ancestors before traversing children or accessing any character
    // data. Receivers cannot infer hidden titles, form values or shadow DOM.
    function branch(el, inherited) {
        if (excluded.has(el.tagName.toUpperCase()) || el.hasAttribute("hidden") ||
            el.hasAttribute("inert") || el.hasAttribute("contenteditable") ||
            el.isContentEditable || el.matches(controls)) return null;
        const s = getComputedStyle(el);
        if (s.display === "none" || s.visibility === "hidden" ||
            s.visibility === "collapse" || s.opacity === "0" ||
            s.contentVisibility === "hidden" ||
            (s.webkitTextSecurity && s.webkitTextSecurity !== "none") ||
            (s.clip && s.clip !== "auto") ||
            (s.clipPath && s.clipPath !== "none") ||
            (s.maskImage && s.maskImage !== "none") ||
            /^opacity\(0(?:[.%0]*?)?\)$/.test(s.filter || "") ||
            (s.textIndent.startsWith("-") && Number.parseFloat(s.textIndent) < -64) ||
            s.color === "transparent" || s.color === "rgba(0, 0, 0, 0)") return null;
        // Scroll containers can expose text below the viewport. Content
        // irreversibly clipped by non-user-scrollable ancestors is different.
        const ox = s.overflowX === "hidden" || s.overflowX === "clip";
        const oy = s.overflowY === "hidden" || s.overflowY === "clip";
        if (!(ox || oy) || el === document.body || el === document.documentElement) return inherited;
        const r = el.getBoundingClientRect();
        return inherited.concat({
            x: ox, y: oy, l: r.left + el.clientLeft, t: r.top + el.clientTop,
            r: r.left + el.clientLeft + el.clientWidth,
            b: r.top + el.clientTop + el.clientHeight,
        });
    }
    function closedDetails(el, child) {
        if (el.tagName !== "DETAILS" || el.open) return false;
        // Only the first summary child is rendered in a closed details.
        return child.nodeType !== 1 || child.tagName !== "SUMMARY" ||
            el.querySelector(":scope > summary") !== child;
    }
    function visible(range, clips) {
        const rects = range.getClientRects();
        if (!rects.length || rects.length > MAX_RECTS) return false;
        let shown = false;
        for (let i = 0; i < rects.length; ++i) {
            const r = rects[i];
            if (r.width <= 0 || r.height <= 0) continue;
            shown = true;
            // Refuse the whole text range if an ancestor crops it; do not
            // send its clipped part or emit a misleading context snippet.
            for (const c of clips) {
                if ((c.x && (r.left < c.l - 1 || r.right > c.r + 1)) ||
                    (c.y && (r.top < c.t - 1 || r.bottom > c.b + 1))) return false;
            }
        }
        return shown;
    }
    function span(range, text, start, end, clips) {
        if (!(end > start && end <= text.length)) return false;
        range.setStart(text, start);
        range.setEnd(text, end);
        return visible(range, clips);
    }
    function validUtf16(text) {
        // Keep offsets in the DOM's UTF-16 units, but do not send unpaired
        // surrogates that a strict JSON receiver would reject.
        for (let i = 0; i < text.length; ++i) {
            const u = text.charCodeAt(i);
            if (u >= 0xd800 && u <= 0xdbff) {
                const v = text.charCodeAt(++i);
                if (!(v >= 0xdc00 && v <= 0xdfff)) return false;
            } else if (u >= 0xdc00 && u <= 0xdfff) return false;
        }
        return true;
    }
    const root = document.body;
    const readState = () => {
        const html = branch(document.documentElement, []);
        return html === null ? null : branch(root, html);
    };

    function reveal() {
        const hit = args.anchor;
        const path = hit && hit.path;
        if (args.doc !== doc || !Array.isArray(path) || !path.length ||
            path.length > MAX_DEPTH || !path.every(i => Number.isInteger(i) && i >= 0 && i <= MAX_INDEX) ||
            !Number.isInteger(hit.start) || !Number.isInteger(hit.end) ||
            hit.start < 0 || hit.end > MAX_NODE || hit.end <= hit.start ||
            typeof hit.phrase !== "string" || hit.phrase.length !== hit.end - hit.start ||
            hit.phrase.length > 320 || typeof hit.before !== "string" ||
            typeof hit.after !== "string" || hit.before.length > 64 || hit.after.length > 64)
            return { ok: false };

        let clips = readState();
        if (clips === null) return { ok: false };
        let node = root;
        for (let p = 0; p < path.length; ++p) {
            const child = node.childNodes.item(path[p]);
            if (!child || closedDetails(node, child)) return { ok: false };
            if (p + 1 < path.length) {
                if (child.nodeType !== 1) return { ok: false };
                clips = branch(child, clips);
                if (clips === null) return { ok: false };
            } else if (child.nodeType !== 3) return { ok: false };
            node = child;
        }
        const range = document.createRange();
        const start = hit.start - hit.before.length;
        const end = hit.end + hit.after.length;
        if (start < 0 || end > MAX_NODE || !span(range, node, start, end, clips) ||
            node.substringData(start, end - start) !== hit.before + hit.phrase + hit.after ||
            !span(range, node, hit.start, hit.end, clips)) return { ok: false };
        const selection = window.getSelection();
        if (!selection) return { ok: false };
        selection.removeAllRanges();
        selection.addRange(range);
        node.parentElement.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "instant" });
        const box = range.getBoundingClientRect();
        if (box.top < 0 || box.bottom > window.innerHeight) {
            window.scrollBy({ top: box.top - window.innerHeight / 3, behavior: "instant" });
        }
        return { ok: true };
    }

    function scan() {
        const nodes = [];
        const clips = readState();
        const result = { doc, nodes, cut: false };
        if (clips === null) return result;
        const range = document.createRange();
        const stack = [{ el: root, next: 0, path: [], clips }];
        const start = performance.now();
        let visits = 0;
        let read = 0;
        while (stack.length) {
            if (visits >= MAX_VISITS || nodes.length >= MAX_NODES || read >= MAX_TEXT ||
                (visits % 16 === 0 && performance.now() - start > BUDGET_MS)) {
                result.cut = true;
                break;
            }
            const f = stack[stack.length - 1];
            if (f.next >= f.el.childNodes.length) { stack.pop(); continue; }
            const i = f.next++;
            ++visits;
            if (i > MAX_INDEX) { result.cut = true; stack.pop(); continue; }
            const child = f.el.childNodes.item(i);
            if (!child || closedDetails(f.el, child)) continue;
            if (child.nodeType !== 1 && child.nodeType !== 3) continue;
            const path = f.path.concat(i);
            if (path.length > MAX_DEPTH) { result.cut = true; continue; }
            if (child.nodeType === 1) {
                const visibleChildren = branch(child, f.clips);
                if (visibleChildren !== null) {
                    stack.push({ el: child, next: 0, path, clips: visibleChildren });
                }
                continue;
            }
            const n = Math.min(child.length, MAX_NODE, MAX_TEXT - read);
            if (n < child.length) result.cut = true;
            if (!span(range, child, 0, n, f.clips)) continue;
            read += n; // Charge even when whitespace/invalid UTF-16 is discarded.
            let text = child.substringData(0, n);
            if (typeof text !== "string" || text.length !== n) continue;
            const last = text.charCodeAt(text.length - 1);
            if (n < child.length && last >= 0xd800 && last <= 0xdbff) text = text.slice(0, -1);
            if (!text.trim() || !validUtf16(text)) continue;
            nodes.push({ path, text });
        }
        return result;
    }

    // No selectors from input, network API, storage, field values, DOM
    // alterations or persistent app markers. Only explicit reveal scrolls.
    try {
        if (args && args.mode === "scan") return scan();
        return args && args.mode === "reveal" ? reveal() : { ok: false };
    } catch (_) {
        return args && args.mode === "reveal" ? { ok: false } : { doc, nodes: [], cut: true };
    }
}
