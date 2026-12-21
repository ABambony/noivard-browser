import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';

const script = fs.readFileSync(new URL('../src/translate_selection.js', import.meta.url), 'utf8');
const viewport = {left: 8, top: 20, right: 130, bottom: 40, width: 122, height: 20};
function fixture(options = {}) {
  let reads = 0;
  const style = {display: 'block', visibility: 'visible', contentVisibility: 'visible', opacity: '1',
    overflowX: 'visible', overflowY: 'visible'};
  const html = {matches: () => false, parentElement: null, style};
  const body = {matches: () => false, parentElement: html, contains: () => true, style};
  const doc = {documentElement: html, body};
  const ancestor = {matches: s => options.form && s.includes('form'),
    parentElement: body, isContentEditable: options.editable, style};
  const el = {matches: () => false, parentElement: ancestor, style: {...style, ...options.style},
    getBoundingClientRect: () => ({left: 0, top: 19, right: 90, bottom: 55})};
  const text = 'One ordinary visible selection 😀';
  const node = {nodeType: 3, ownerDocument: doc, isConnected: true, parentElement: el, length: text.length};
  const boundary = options.element ? {nodeType: 1, childNodes: [options.element === 'tag' ? el : node]} : node;
  const range = {
    startContainer: boundary, endContainer: options.cross ? {...boundary} : boundary,
    startOffset: 0, endOffset: options.size ?? (options.element ? 1 : text.length),
    getClientRects: () => options.rects ?? [viewport],
    toString: () => { reads++; return text; },
  };
  const selected = {rangeCount: options.count ?? 1, isCollapsed: false, getRangeAt: () => range};
  const value = vm.runInNewContext(script, {
    window: {getSelection: () => selected, getComputedStyle: e => e.style, innerWidth: 320, innerHeight: 200},
    document: doc,
  });
  return {value: JSON.parse(JSON.stringify(value)), reads, text};
}
const safe = fixture();
assert.deepEqual(safe.value, {status: 'ok', text: safe.text});
assert.equal(safe.reads, 1);
assert.deepEqual(fixture({element: true}), safe);
for (const guard of [
  {form: true}, {editable: true}, {cross: true}, {element: 'tag'}, {element: true, size: 2}, {count: 2}, {rects: []},
  {style: {visibility: 'hidden'}}, {style: {opacity: '0'}}, {style: {overflowX: 'hidden'}},
  {rects: [{...viewport, bottom: 205}]},
]) {
  const denied = fixture(guard);
  assert.equal(denied.value, null, JSON.stringify(guard));
  assert.equal(denied.reads, 0, JSON.stringify(guard));
}
const max = fixture({size: 601});
assert.deepEqual(max.value, {status: 'long'});
assert.equal(max.reads, 0);
console.log('selected text read only once, after visible single noneditable text checks');
