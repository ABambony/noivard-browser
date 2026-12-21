// Deterministic offline test of the exact WebView2 script's DOM lifecycle.
// Node provides a minimal DOM fixture, not a browser or CSP implementation.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createContext, runInContext} from 'node:vm';

const js = readFileSync(new URL('../src/cosmetic.js', import.meta.url), 'utf8');
const origin = 'https://example.test';
const css = ':is(.ad-spot):where(div,aside,section,ins,span){display:none!important}';
function fixture({inFrame=false, ready='loading'}={}) {
    const elements = [];
    const events = [];
    const document = {
        readyState: ready,
        head: {append(node) {node.isConnected = true; elements.push(node);}},
        createElement(tag) {
            assert.equal(tag,'style');
            return {textContent:'', isConnected:false, remove() {this.isConnected = false;}};
        },
        addEventListener(type, callback, opts) {
            assert.equal(type, 'DOMContentLoaded');
            assert.equal(opts.once, true);
            events.push(callback);
        },
    };
    const context = createContext({window:{location:{origin,pathname:'/story'}}, document});
    context.window.top = inFrame ? {} : context.window;
    const handler = runInContext(js, context);
    return {handler,context,elements,loaded() {
        document.readyState = 'interactive';
        for (const fn of events.splice(0)) fn();
    }};
}
const main = fixture();
main.handler(origin, css, 1);
assert.equal(main.elements.length, 0);
main.loaded();
assert.equal(main.elements[0].textContent, css);
assert.equal(main.elements[0].isConnected, true);
main.handler(origin, css, 2);
assert.equal(main.elements.length, 1); // avoids reattaching an identical stylesheet
main.handler(origin, '', 3);
main.handler(origin, css, 2); // stale callback cannot undo the opt-out
assert.equal(main.elements[0].isConnected, false);
assert.equal(main.elements.length, 1);
main.handler(origin, css, 4);
assert.equal(main.elements[1].isConnected, true);
main.context.window.location.pathname='/checkout/payment';
main.handler(origin, css, 5);
assert.equal(main.elements[1].isConnected, false);
const disableBeforeLoad=fixture();
disableBeforeLoad.handler(origin, css, 1);
disableBeforeLoad.handler(origin, '', 2);
disableBeforeLoad.loaded();
assert.equal(disableBeforeLoad.elements.length, 0);
const wrongSite = fixture({ready:'complete'});
wrongSite.handler('https://another.test', css, 1);
assert.equal(wrongSite.elements.length, 0);
const frame = fixture({inFrame:true,ready:'complete'});
frame.handler(origin, css, 1);
assert.equal(frame.elements.length, 0);
console.log('Cosmetic apply, same-origin/top-level scope, allow removal, sensitive route, and stale lifecycle checks passed.');
