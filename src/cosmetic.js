((expectedOrigin, css, sequence) => {
    "use strict";
    if (window.top !== window || window.location.origin !== expectedOrigin) return;
    const key = Symbol.for("noivard.browser.cosmetic-sheet");
    // An asynchronous older request must not undo a newer disable/reload.
    const last = window[key];
    if (last && last.sequence >= sequence) return;
    const state = {sequence, style: last && last.style};
    window[key] = state;
    const apply = () => {
        if (window[key] !== state || window.top !== window ||
            window.location.origin !== expectedOrigin) return;
        const sensitive = /(?:^|\/)(?:account|accounts|auth|billing|captcha|challenge|checkout|login|oauth|pay|payment|security|sign-in|signin|verify)(?:$|\/)/i;
        if (!css || sensitive.test(window.location.pathname)) {
            if (state.style) state.style.remove();
            state.style = null;
            return;
        }
        if (!document.head) return;
        if (state.style && state.style.isConnected && state.style.textContent === css) return;
        if (state.style) state.style.remove();
        const style = document.createElement("style");
        // No nonce, CSSOM bypass, external URLs or changes to the site's policy.
        style.textContent = css;
        document.head.append(style);
        state.style = style;
    };
    // Let the page parse any meta CSP before adding a normal stylesheet.
    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", apply, {once: true});
    } else {
        apply();
    }
})
