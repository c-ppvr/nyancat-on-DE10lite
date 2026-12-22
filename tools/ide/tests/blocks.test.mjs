// Tests of the block editor's Lisp generator (web/blocks.js), run with
//   node --test tools/ide/tests/blocks.test.mjs
// The end-to-end tests also need web/ide.wasm (tools/ide/build.sh): they
// send the generated Lisp through the same `build` request the page uses
// (lispc, then the assembler) and run it on the emulator. They are skipped
// when ide.wasm has not been built.
//
// What the Lisp means is the compiler's business; these check what the
// generator decides: the text each block becomes, the problems it reports
// before compiling, and the line-to-block map used to point at errors.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { readFileSync, existsSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const web = join(here, "..", "web");
const C = createRequire(import.meta.url)(join(web, "blocks.js"));

// A workspace from plain block objects; blocks get their default fields.
const B = (t, f = {}, ins = {}, st = {}, n) => ({ t, f, in: ins, st, ...(n !== undefined ? { n } : {}) });
const ws = (...stacks) => ({ version: 1, stacks: stacks.map((blocks, i) => ({ x: 0, y: i * 100, blocks })) });
const main = (...body) => B("main", {}, {}, { body });
const gen = (...stacks) => C.generate(ws(...stacks));
// The program text without the comment line and blank lines, for comparing.
const body = (g) => g.code.split("\n").filter((l) => l && !l.startsWith(";;")).join("\n");

// ===== the text blocks become =====

test("main with nothing in it gives back #nil", () => {
  const g = gen([main()]);
  assert.equal(body(g), "(define (main)\n  #nil)");
  assert.deepEqual(g.problems, []);
});

test("a number field is the literal; hex input stays hex", () => {
  assert.equal(body(gen([main(B("result", {}, { v: B("num", { v: "42" }) }))])), "(define (main)\n  42)");
  assert.equal(body(gen([main(B("result", {}, { v: B("num", { v: "0x1f" }) }))])), "(define (main)\n  #x1F)");
});

test("a number outside 29 bits is a problem", () => {
  const g = gen([main(B("result", {}, { v: B("num", { v: "268435456" }) }))]);
  assert.match(g.problems[0].text, /29 bits/);
});

test("an empty slot without a default is #nil and a problem on its block", () => {
  const ifb = B("if", {}, {}, { then: [] });
  const w = C.parseWorkspace(ws([main(ifb)]));
  const g = C.generate(w);
  assert.match(body(g), /\(if #nil #nil\)/);
  assert.equal(g.problems.length, 1);
  assert.equal(g.problems[0].id, w.stacks[0].blocks[0].st.body[0].id);
});

test("a slot with a number default uses the field", () => {
  const g = gen([main(B("set", { name: "x", v: "7" }))]);
  assert.match(body(g), /\(set! x 7\)/);
});

test("≠ is (not (= a b))", () => {
  const g = gen([main(B("result", {}, { v: B("compare", { op: "!=", a: "1", b: "2" }) }))]);
  assert.match(body(g), /\(not \(= 1 2\)\)/);
});

test("list is a chain of cons ending in #nil", () => {
  const g = gen([main(B("result", {}, { v: B("list", {}, { a0: B("num", { v: "1" }), a1: B("num", { v: "2" }) }, {}, 2) }))]);
  assert.match(body(g), /\(cons 1 \(cons 2 #nil\)\)/);
});

test("nested repeats get counters of their own", () => {
  const inner = B("repeat", { n: "2" }, {}, { body: [] });
  const g = gen([main(B("repeat", { n: "3" }, {}, { body: [inner] }))]);
  const names = new Set(body(g).match(/_n\d+/g));
  assert.equal(names.size, 2);
});

test("count from a to b includes b", () => {
  const g = gen([main(B("for", { var: "i", a: "1", b: "5" }, {}, { body: [] }))]);
  assert.match(body(g), /\(while \(<= i 5\)/);
});

test("a function's inputs come from the names field", () => {
  const g = gen([B("defun", { name: "add3", params: "a b  c" }, {}, { body: [] })], [main()]);
  assert.match(body(g), /\(define \(add3 a b c\)/);
});

test("LEDs, switches and HEX use the I/O addresses of docs/interfaces.md", () => {
  const g = gen([main(
    B("setleds", { v: "5" }),
    B("sethex", { k: "2", seg: "1" }),          // only segment a lit -> bit 0 is 0
    B("result", {}, { v: B("switches") }),
  )]);
  const t = body(g);
  assert.match(t, /\(mem-set! #xFF08 5\)/);
  assert.match(t, /\(mem-set! #xFF18 #xFE\)/);
  assert.match(t, /\(mem-ref #xFF00\)/);
});

test("screen blocks add their helpers once, only when used", () => {
  const g1 = gen([main()]);
  assert.doesNotMatch(g1.code, /_fill-rect/);
  const g2 = gen([main(B("clear", { c: "3" }), B("rect", {}), B("show"))]);
  assert.equal(g2.code.match(/\(define \(_fill-rect/g).length, 1);
  assert.equal(g2.code.match(/\(define \(_clamp/g).length, 1);
  assert.match(g2.code, /\(_fill-rect 0 0 20 120 3\)/);
  assert.match(g2.code, /\(_show-frame\)/);
});

// ===== problems found before compiling =====

test("names the compiler keeps for itself are problems", () => {
  for (const name of ["car", "while", "a.b", "12", "", "_tmp"]) {
    const g = gen([main(B("set", { name, v: "0" }))]);
    assert.ok(g.problems.length >= 1, `${JSON.stringify(name)} should be a problem`);
  }
  assert.equal(C.nameProblem("frame-count"), null);
  assert.equal(C.nameProblem("done?"), null);
});

test("no main block is a problem; two are too", () => {
  assert.match(gen([B("defun", { name: "f" }, {}, { body: [] })]).problems[0].text, /no "when the program starts"/);
  assert.match(gen([main()], [main()]).problems[0].text, /more than one/);
});

test("loose blocks outside a program block are left out", () => {
  const g = gen([main()], [B("setleds", { v: "1" })]);
  assert.doesNotMatch(g.code, /FF08/);
});

// ===== the line-to-block map =====

test("each block's lines are known, children inside their parent", () => {
  const w = C.parseWorkspace(ws([main(B("forever", {}, {}, { body: [B("setleds", { v: "1" })] }))]));
  const g = C.generate(w);
  const m = w.stacks[0].blocks[0];
  const forever = m.st.body[0];
  const leds = forever.st.body[0];
  const lineOf = (id) => g.ranges[id];
  assert.ok(lineOf(m.id)[0] <= lineOf(forever.id)[0]);
  assert.ok(lineOf(forever.id)[1] >= lineOf(leds.id)[1]);
  assert.equal(g.lines[lineOf(leds.id)[0] - 1], leds.id);
  assert.match(g.code.split("\n")[lineOf(leds.id)[0] - 1], /mem-set! #xFF08 1/);
});

test("a file saved and read again gives the same Lisp", () => {
  const w = C.parseWorkspace(ws([main(B("let", { name: "x", v: "3" }, {}, { body: [B("change", { name: "x", v: "2" })] }))]));
  const text = C.serialize(w);
  assert.equal(C.generate(text).code, C.generate(w).code);
});

// ===== the runtime (tools/lispc/rt/): call blocks that add an extern =====

// A runtime list like the one the wasm gives (src/rt.rs). setRuntime is
// global, so each test puts the list back to empty when it is done.
const RT = [
  { name: "make-vector", params: ["n", "x"], label: "rt.make_vector", file: "rt/make_vector.asm", decl: "(extern (make-vector n x) rt.make_vector)" },
  { name: "rt-two", params: [], label: "rt.two", file: "rt/other.asm", decl: "(extern (rt-two) rt.two)" },
];
const withRt = (fn) => { C.setRuntime(RT); try { fn(); } finally { C.setRuntime([]); } };
const callB = (name, ...args) => B("call", { name }, Object.fromEntries(args.map((a, i) => ["a" + i, a])), {}, args.length);

test("a call to a runtime function puts its extern at the top, once, and asks for its file", () => withRt(() => {
  const mv = () => callB("make-vector", B("num", { v: "3" }), B("num", { v: "0" }));
  const g = gen([main(B("let", { name: "v" }, { v: mv() }, { body: [B("result", {}, { v: mv() })] }))]);
  assert.deepEqual(g.problems, []);
  assert.equal(g.code.split("\n").filter((l) => l === "(extern (make-vector n x) rt.make_vector)").length, 1);
  assert.ok(g.code.indexOf("(extern (make-vector") < g.code.indexOf("(define (main)"));
  assert.deepEqual(g.runtime, ["rt/make_vector.asm"]);
}));

test("runtime functions that are not called add nothing", () => withRt(() => {
  const g = gen([main(B("result", {}, { v: B("num", { v: "1" }) }))]);
  assert.ok(!g.code.includes("extern"));
  assert.deepEqual(g.runtime, []);
}));

test("two runtime functions in two files: both externs, both files, in list order", () => withRt(() => {
  const g = gen([main(callB("rt-two"), B("result", {}, { v: callB("make-vector", B("num", { v: "1" }), B("num", { v: "2" })) }))]);
  const lines = g.code.split("\n");
  assert.ok(lines.indexOf("(extern (make-vector n x) rt.make_vector)") < lines.indexOf("(extern (rt-two) rt.two)"));
  assert.deepEqual(g.runtime, ["rt/make_vector.asm", "rt/other.asm"]);
}));

test("the program's own function of the same name wins over the runtime", () => withRt(() => {
  const own = B("defun", { name: "make-vector", params: "n x" }, {}, { body: [] });
  const g = gen([main(B("result", {}, { v: callB("make-vector", B("num", { v: "1" }), B("num", { v: "2" })) }))], [own]);
  assert.ok(!g.code.includes("rt.make_vector"));
  assert.deepEqual(g.runtime, []);
}));

test("the line-to-block map skips the extern lines", () => withRt(() => {
  const g = gen([main(B("result", {}, { v: callB("make-vector", B("num", { v: "1" }), B("num", { v: "2" })) }))]);
  const i = g.code.split("\n").indexOf("(extern (make-vector n x) rt.make_vector)");
  assert.equal(g.lines[i], null);
}));

test("the Runtime palette has a call block per function, set to its name and inputs", () => withRt(() => {
  const items = C.paletteItems("rt");
  assert.equal(items.length, 2);
  const b = C.makeFromPalette(items[0]);
  assert.equal(b.t, "call");
  assert.equal(b.f.name, "make-vector");
  assert.equal(b.n, 2);
  assert.deepEqual(C.paletteItems("rt").map((x) => x.t), ["call", "call"]);
  // Saved as a plain call block: a file does not depend on the runtime list.
  assert.ok(!C.serialize({ stacks: [{ x: 0, y: 0, blocks: [b] }] }).includes("rt."));
}));

// os/ functions (docs/os.md item 9e) come in the same list, with file "os/...".
const OSF = { name: "saved-ref", params: ["i"], label: "os.saved_ref", file: "os/sys.asm", decl: "(extern (saved-ref i) os.saved_ref)" };

test("os/ functions go in the OS palette, not Runtime", () => {
  C.setRuntime([...RT, OSF]);
  try {
    assert.deepEqual(C.paletteItems("rt").map((x) => x.f.name), ["make-vector", "rt-two"]);
    assert.deepEqual(C.paletteItems("os").map((x) => x.f.name), ["saved-ref"]);
    assert.ok(C.CATS.some((c) => c.id === "os"));
  } finally { C.setRuntime([]); }
});

test("a call to an os/ function puts its extern at the top and asks for its file", () => {
  C.setRuntime([...RT, OSF]);
  try {
    const g = gen([main(B("result", {}, { v: callB("saved-ref", B("num", { v: "0" })) }))]);
    assert.deepEqual(g.problems, []);
    assert.ok(g.code.includes("(extern (saved-ref i) os.saved_ref)"));
    assert.deepEqual(g.runtime, ["os/sys.asm"]);
  } finally { C.setRuntime([]); }
});

test("without a runtime list the palette is empty and a call is a plain call", () => {
  assert.deepEqual(C.paletteItems("rt"), []);
  assert.deepEqual(C.paletteItems("os"), []);
  const g = gen([main(B("result", {}, { v: callB("make-vector", B("num", { v: "1" }), B("num", { v: "2" })) }))]);
  assert.ok(!g.code.includes("extern"));
  assert.deepEqual(g.runtime, []);
});

// ===== end to end: the examples, through lispc and the emulator =====

const wasmPath = join(web, "ide.wasm");
const haveWasm = existsSync(wasmPath);

async function ide() {
  const mod = await WebAssembly.compile(readFileSync(wasmPath));
  const imports = {};
  for (const imp of WebAssembly.Module.imports(mod)) {
    imports[imp.module] ??= {};
    imports[imp.module][imp.name] = () => { throw new Error(`wasm import ${imp.module}.${imp.name}`); };
  }
  const x = (await WebAssembly.instantiate(mod, imports)).exports;
  x.ide_init();
  return (req) => {
    const bytes = new TextEncoder().encode(JSON.stringify(req));
    const ptr = x.ide_alloc(bytes.length);
    new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
    x.ide_call(ptr, bytes.length);
    x.ide_free(ptr, bytes.length);
    return JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.ide_result_ptr(), x.ide_result_len())));
  };
}

// Builds a .blocks example as the page does and loads it with a heap.
async function loadExample(name) {
  const call = await ide();
  const g = C.generate(readFileSync(join(web, "examples", name), "utf8"));
  assert.deepEqual(g.problems, [], `${name} has problems`);
  const built = call({ cmd: "build", files: [{ name, text: g.code, lang: "lisp" }] });
  assert.equal(built.ok, true, JSON.stringify(built.diagnostics));
  const loaded = call({ cmd: "load", words: built.words, labels: built.labels, min: false, regs: { hp: 0x14000, hl: 0x18000, env: 0 } });
  assert.equal(loaded.error, undefined);
  return call;
}

test("every example .blocks file compiles", { skip: !haveWasm && "web/ide.wasm not built" }, async () => {
  const call = await ide();
  for (const name of readdirSync(join(web, "examples")).filter((n) => n.endsWith(".blocks"))) {
    const g = C.generate(readFileSync(join(web, "examples", name), "utf8"));
    assert.deepEqual(g.problems, [], name);
    const built = call({ cmd: "build", files: [{ name, text: g.code, lang: "lisp" }] });
    assert.equal(built.ok, true, `${name}: ${JSON.stringify(built.diagnostics)}`);
  }
});

test("sum.blocks: main returns 55", { skip: !haveWasm && "web/ide.wasm not built" }, async () => {
  const call = await loadExample("sum.blocks");
  const r = call({ cmd: "run", max: 100000, until: null });
  assert.equal(r.state.stopped?.kind, "halt");
  assert.equal(r.state.status.in_trap, false);
  assert.equal(r.state.top.desc, "fix 55");
});

test("counter.blocks: the LEDs count and HEX0 is set", { skip: !haveWasm && "web/ide.wasm not built" }, async () => {
  const call = await loadExample("counter.blocks");
  const r = call({ cmd: "run", max: 20000, until: null });
  assert.equal(r.pause, "budget", JSON.stringify(r.state.stopped));
  assert.ok(r.state.io.led > 0);
  assert.notEqual(r.state.io.hex[0], 0);
});

test("rainbow.blocks: draws and swaps frames", { skip: !haveWasm && "web/ide.wasm not built" }, async () => {
  const call = await loadExample("rainbow.blocks");
  const r = call({ cmd: "run", max: 2_000_000, until: null });
  assert.equal(r.pause, "budget", JSON.stringify(r.state.stopped));
  assert.ok(r.state.frames_shown >= 2, `frames ${r.state.frames_shown}`);
});

test("a compile error in generated Lisp maps back to a block", { skip: !haveWasm && "web/ide.wasm not built" }, async () => {
  // `car` as a variable name: the generator reports it, and the compiler
  // also refuses it; its line points at the block.
  const w = C.parseWorkspace(ws([main(B("let", { name: "car", v: "1" }, {}, { body: [] }))]));
  const g = C.generate(w);
  const call = await ide();
  const built = call({ cmd: "build", files: [{ name: "t.blocks", text: g.code, lang: "lisp" }] });
  assert.equal(built.ok, false);
  const line = built.diagnostics[0].line;
  const id = g.lines[line - 1];
  const letBlock = w.stacks[0].blocks[0].st.body[0];
  assert.ok(id === letBlock.id || id === w.stacks[0].blocks[0].id, `line ${line} -> ${id}`);
});

test("every block type compiles without crashing the compiler", { skip: !haveWasm && "web/ide.wasm not built" }, async () => {
  // lispc still has todo!() arms; a panic in wasm is a trap here. Each block,
  // with its default fields, alone in a small program: it must build or come
  // back with diagnostics, never panic.
  for (const [t, def] of Object.entries(C.DEFS)) {
    let stacks;
    if (def.kind === "hat") stacks = [[B(t)], ...(t === "main" ? [] : [[main()]])];
    else if (def.kind === "stmt") stacks = [[main(B(t))]];
    else stacks = [[main(B("result", {}, { v: B(t) }))]];
    if (t === "call") stacks.push([B("defun", { name: "draw", params: "" }, {}, { body: [] })]);
    if (t !== "global") stacks.push([B("global", { name: "x", value: "0" })]); // for set, change, var
    const g = C.generate(ws(...stacks));
    const call = await ide();
    let built;
    assert.doesNotThrow(() => { built = call({ cmd: "build", files: [{ name: "t.blocks", text: g.code, lang: "lisp" }] }); }, `block ${t} crashed lispc:\n${g.code}`);
    assert.ok(built.ok || built.diagnostics.length, `block ${t}: ${JSON.stringify(built)}`);
    // Everything but the assembly function (its label is not defined here) builds.
    if (t !== "extern") assert.equal(built.ok, true, `block ${t}: ${JSON.stringify(built.diagnostics)}\n${g.code}`);
  }
});

test("screen blocks run on the minimal CPU (--min): no [opt] instruction", { skip: !haveWasm && "web/ide.wasm not built" }, async () => {
  // main ends with a value, not a call: a call in the last place is a tail
  // call, which is [opt] itself.
  const g = gen([main(B("clear", { c: "9" }), B("rect", { x: "2", y: "10", w: "3", h: "5", c: "12" }), B("show"), B("result", { v: "0" }))]);
  const call = await ide();
  const built = call({ cmd: "build", files: [{ name: "t.blocks", text: g.code, lang: "lisp" }] });
  assert.equal(built.ok, true, JSON.stringify(built.diagnostics));
  call({ cmd: "load", words: built.words, labels: built.labels, min: true, regs: { hp: 0, hl: 0, env: 0 } });
  const r = call({ cmd: "run", max: 500000, until: null });
  assert.equal(r.state.stopped?.kind, "halt", JSON.stringify(r.state.stopped));
  assert.equal(r.state.status.in_trap, false, `trapped: ${r.state.cause_name}`);
  assert.equal(r.state.frames_shown, 1);
});

test("a make-vector block builds (the build adds rt/make_vector.asm) and runs", { skip: !haveWasm && "web/ide.wasm not built" }, async () => {
  const call = await ide();
  const rt = call({ cmd: "runtime" });
  C.setRuntime(rt.funcs);
  try {
    // main gives back (make-vector 3 7); a vector has no block that reads
    // it, so the test looks at the object main leaves on the stack.
    const g = gen([main(B("result", {}, { v: callB("make-vector", B("num", { v: "3" }), B("num", { v: "7" })) }))]);
    assert.deepEqual(g.problems, []);
    assert.deepEqual(g.runtime, ["rt/make_vector.asm"]);
    // Sent as the page does: only the Lisp; the build adds the runtime file.
    const built = call({ cmd: "build", files: [{ name: "t.blocks", text: g.code, lang: "lisp" }] });
    assert.deepEqual(built.generated.filter((x) => x.runtime && !x.trap_table && !x.for_handlers).map((x) => x.name), ["rt/make_vector.asm"]);
    // The trap table goes first in every Lisp build, also without a call to it.
    assert.deepEqual(built.generated.filter((x) => x.trap_table).map((x) => x.name), ["rt/handlers.asm"]);
    assert.equal(built.ok, true, JSON.stringify(built.diagnostics) + "\n" + g.code);
    call({ cmd: "load", words: built.words, labels: built.labels, min: false, regs: { hp: 0x14000, hl: 0x18000, env: 0 } });
    const r = call({ cmd: "run", max: 200000, until: null });
    assert.equal(r.state.stopped?.kind, "halt", JSON.stringify(r.state.stopped));
    assert.equal(r.state.status.in_trap, false, `trapped: ${r.state.cause_name}`);
    const obj = call({ cmd: "inspect", word: r.state.top.value });
    assert.equal(obj.kind, "object", JSON.stringify(obj));
    assert.match(obj.fields[0].desc, /^vector, .* 3 words$/);
    assert.deepEqual(obj.fields.slice(1).map((f) => f.desc), ["fix 7", "fix 7", "fix 7"]);
  } finally { C.setRuntime([]); }
});
