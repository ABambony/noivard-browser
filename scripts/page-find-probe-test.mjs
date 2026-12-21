// Synthetic DOM assertions; no page, network, browser profile or user data.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const expression = fs.readFileSync(new URL("../src/page_find_probe.js", import.meta.url), "utf8");
const rect = (left, top, width, height) => ({ left, top, right:left+width, bottom:top+height, width,height });
const box = rect(15, 12, 55, 18);
const defaults = {
    display:"block", visibility:"visible", opacity:"1", contentVisibility:"visible",
    webkitTextSecurity:"none", clip:"auto", clipPath:"none", maskImage:"none",
    filter:"none", textIndent:"0px", color:"rgb(0, 0, 0)", overflowX:"visible", overflowY:"visible",
};
function txt(value, forbidden=false) {
    return {
        nodeType:3, length:value.length, rectangle:box, reads:0,
        get textContent(){throw Error("Text.get textContent was called");},
        get data(){throw Error("Text.get data was called");},
        substringData(i,n){
            ++this.reads;
            if(forbidden) throw Error("protected text was accessed");
            return value.slice(i,i+n);
        },
    };
}
function el(tag,children=[],opts={}) {
    const e = {
        nodeType:1, tagName:tag.toUpperCase(),
        childNodes:{ item:i=>children[i]??null, get length(){return children.length;} },
        style:{...defaults,...opts.style}, attrs:new Set(opts.attrs), isContentEditable:!!opts.editable,
        open:!!opts.open, rectangle:opts.rect??rect(0,0,100,80),
        clientLeft:0, clientTop:0, clientWidth:opts.rect?.width??100, clientHeight:opts.rect?.height??80,
        hasAttribute(n){return this.attrs.has(n);},
        matches(){return !!opts.roleHidden;},
        querySelector(s){assert.equal(s,":scope > summary");return children.find(c=>c.tagName==="SUMMARY")??null;},
        getBoundingClientRect(){return this.rectangle;},
        scrollIntoView(){this.scrolled=true;},
        get innerText(){throw Error("Element.get innerText was called");},
        get textContent(){throw Error("Element.get textContent was called");},
    };
    for (const c of children) c.parentElement=e;
    return e;
}
function setup(children,options={}) {
    const body=el("body",children), html=el("html",[body]);
    let selected=null;
    const selection={
        addCount:0, removeCount:0,
        removeAllRanges(){++this.removeCount;selected=null;},
        addRange(r){++this.addCount;selected={...r.start,to:r.end};},
    };
    const topWindow={getSelection:()=>selection, scrollBy(){++topWindow.scrollCount;},innerHeight:800, scrollCount:0};
    topWindow.top=options.frame?{}:topWindow;
    const context=vm.createContext({
        window:topWindow, document:{
            body,documentElement:html,
            createRange:()=>({
                setStart(n,i){this.start={n,i};},
                setEnd(n,i){assert.equal(n,this.start.n);this.end=i;},
                getClientRects(){return this.start.n.rectangle?[this.start.n.rectangle]:[];},
                getBoundingClientRect(){return this.start.n.rectangle??rect(0,0,0,0);},
            }),
        },
        performance:{timeOrigin:1234567.25,now:options.now??(()=>0)},
        getComputedStyle:n=>n.style,
        fetch:()=>{throw Error("network called");},
    });
    const invoke=vm.runInContext(expression,context);
    return { run:args=>JSON.parse(JSON.stringify(invoke(args))), body,selection,topWindow,selected:()=>selected };
}

const visibleText=txt("Alpha 🙂 Ночная карта Beta");
const hidden=[txt("form secret",true),txt("editable secret",true),txt("hidden evaluator",true),
    txt("css secret",true),txt("aria secret",true),txt("iframe secret",true),txt("details secret",true),
    txt("masked secret",true),txt("inert secret",true),txt("clipped secret",true)];
const visible=el("main",[el("p",[visibleText])]);
const realSummary=txt("Visible summary");
const page=setup([
    visible,
    el("form",[el("textarea",[hidden[0]])]),
    el("div",[hidden[1]],{editable:true}),
    el("aside",[hidden[2]],{attrs:["hidden"]}),
    el("p",[hidden[3]],{style:{display:"none"}}),
    el("p",[hidden[4]],{roleHidden:true}),
    el("iframe",[hidden[5]]),
    el("details",[el("summary",[realSummary]),el("p",[hidden[6]])]),
    el("div",[el("p",[hidden[7]])],{style:{webkitTextSecurity:"disc"}}),
    el("div",[hidden[8]],{attrs:["inert"]}),
    el("p",[hidden[9]],{style:{overflowX:"hidden"},rect:rect(0,0,22,31)}),
]);
const snapshot=page.run({mode:"scan"});
assert.deepEqual(snapshot,{doc:1234567.25,nodes:[
    {path:[0,0,0],text:"Alpha 🙂 Ночная карта Beta"},{path:[7,0,0],text:"Visible summary"},
],cut:false});
assert.ok(hidden.every(n=>n.reads===0),"hidden or private field was read");
assert.equal(page.selection.addCount,0,"scan selected page text");
assert.equal(page.topWindow.scrollCount,0,"scan scrolled the page");

const text=snapshot.nodes[0].text;
const phrase="Ночная карта",start=text.indexOf(phrase),end=start+phrase.length;
const anchor={path:snapshot.nodes[0].path,start,end,phrase,before:text.slice(0,start),after:text.slice(end)};
const request={mode:"reveal",doc:snapshot.doc,anchor};
assert.deepEqual(page.run({...request,doc:0}),{ok:false});
assert.deepEqual(page.run({...request,anchor:{...anchor,before:"Old text!"}}),{ok:false});
assert.deepEqual(page.run({...request,anchor:{...anchor,path:[0,0,4]}}),{ok:false});
assert.deepEqual(page.run({...request,anchor:{...anchor,end:4097}}),{ok:false});
assert.equal(page.selection.addCount,0);
assert.deepEqual(page.run(request),{ok:true});
assert.equal(page.selected().i,start);
assert.equal(page.selected().to,end);
assert.equal(page.selected().n,visibleText);
visible.attrs.add("inert");
assert.deepEqual(page.run(request),{ok:false});
assert.equal(page.selection.addCount,1,"stale reveal changed selection");
assert.ok(hidden.every(n=>n.reads===0));
assert.deepEqual(setup([txt("untrusted",true)],{frame:true}).run({mode:"scan"}),{doc:0,nodes:[],cut:false});

const huge="a".repeat(4095)+"🙂"+"b".repeat(5000);
const forward=setup([txt(huge)]);
const partial=forward.run({mode:"scan"});
assert.equal(partial.cut,true);
assert.equal(partial.nodes[0].text,"a".repeat(4095),"cropped surrogate written");
assert.deepEqual(forward.run({mode:"reveal",doc:partial.doc,anchor:{
    path:[0],start:4093,end:4095,phrase:"aa",before:"aa",after:"",
}}),{ok:true},"cropped source suffix was mistaken for physical end");
const overNodes=setup(Array.from({length:700},()=>txt("x"))).run({mode:"scan"});
assert.equal(overNodes.nodes.length,512);
assert.equal(overNodes.cut,true);
const overText=setup(Array.from({length:20},()=>txt("z".repeat(5000)))).run({mode:"scan"});
assert.equal(overText.nodes.reduce((a,n)=>a+n.text.length,0),36000);
assert.equal(overText.cut,true);
const spaces=Array.from({length:20},()=>txt(" ".repeat(5000)));
const whitespace=setup(spaces);
assert.equal(whitespace.run({mode:"scan"}).cut,true);
assert.equal(spaces.reduce((a,n)=>a+n.reads,0),9,"filtered-out text still spends the read budget");
assert.deepEqual(whitespace.run({mode:"user-query",query:"do not run"}),{ok:false});
let visits=0;
const budget=setup(Array.from({length:100},()=>txt("x")),{
    now:()=>visits++<2?0:80,
}).run({mode:"scan"});
assert.equal(budget.cut,true);
assert.equal(budget.nodes.length,16);
console.log("PASS: visible-only snapshot, no protected reads, exact UTF-16 reveal, stale barriers and limits");
