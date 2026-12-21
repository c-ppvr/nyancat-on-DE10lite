// SLM32 IDE: the block editor. Blocks are a way to write Lisp source without
// typing it: each block turns into a piece of Lisp text, and the IDE hands
// that text to the Lisp compiler (lispc) like any .lisp file. Nothing here
// compiles; the compiler decides what the Lisp means.
//
// Two halves:
//   BlocksCore    the block types and the Lisp generator. No DOM, so node
//                 can run it (tests/blocks.test.mjs).
//   BlockEditor   the editor on the page: palette, canvas, drag and drop.
//
// A .blocks file is JSON:
//   { "version": 1, "stacks": [ { "x": 20, "y": 20, "blocks": [Block, ...] } ] }
//   Block = { "t": type, "f": { field: value }, "in": { slot: Block },
//             "st": { list: [Block, ...] }, "n": count of a variable input list }
"use strict";

(function (root) {

// ===== Lisp names =====
// From docs/lispc/language.md 「詞法」 and the builtin table in
// tools/lispc/src/backend/hir.rs, so a block cannot name a variable with a
// word the compiler keeps for itself.

const RESERVED = ["define", "extern", "set!", "if", "while", "and", "or", "begin", "let", "let-word", "lambda"];
const BUILTINS = ["+", "-", "*", "/", "mod", "=", "<", "<=", ">", ">=", "eq?", "not", "null?",
  "logand", "logior", "logxor", "shl", "shr", "cons", "car", "cdr", "set-car!", "set-cdr!",
  "pair?", "fixnum?", "char?", "procedure?", "vector-ref", "vector-set!",
  "vector-length", "char->integer", "integer->char", "mem-ref", "mem-set!", "mem-set2!",
  "mem-hi", "mem-lo"];
const FIX_MIN = -268435456, FIX_MAX = 268435455; // FIXNUM, 29 bits

// Why `name` cannot be a Lisp name, or null when it can.
function nameProblem(name) {
  if (!name) return "a name is empty";
  if (!/^[A-Za-z0-9+\-*/<>=?!_]+$/.test(name)) return `"${name}" may only use letters, digits and + - * / < > = ? ! _`;
  if (/^-?\d+$/.test(name)) return `"${name}" is a number, not a name`;
  if (RESERVED.includes(name)) return `"${name}" is a Lisp keyword`;
  if (BUILTINS.includes(name)) return `"${name}" is a builtin operation`;
  if (name.startsWith("_")) return `names starting with _ are kept for the blocks' own helpers`;
  return null;
}

// "x y z" -> ["x", "y", "z"]
const splitNames = (s) => String(s ?? "").trim().split(/[\s,]+/).filter(Boolean);

// A number field's text -> { text: Lisp literal } or { error }.
function numberLiteral(raw) {
  const s = String(raw ?? "").trim().replace(/_/g, "");
  let v, hexOut = false;
  if (/^(0x|#x)[0-9a-f]+$/i.test(s)) { v = parseInt(s.slice(2), 16); hexOut = true; }
  else if (/^-?\d+$/.test(s)) v = parseInt(s, 10);
  else return { error: `"${raw}" is not a number`, text: "0" };
  if (v < FIX_MIN || v > FIX_MAX) return { error: `${s} does not fit in 29 bits (${FIX_MIN} to ${FIX_MAX})`, text: "0" };
  return { text: hexOut ? "#x" + v.toString(16).toUpperCase() : String(v), value: v };
}

function charLiteral(raw) {
  const s = String(raw ?? "");
  if (s === " " || s === "space") return { text: "#\\space" };
  if (s === "newline" || s === "\\n") return { text: "#\\newline" };
  if (s === "tab" || s === "\\t") return { text: "#\\tab" };
  if (s.length === 1 && s.charCodeAt(0) >= 33 && s.charCodeAt(0) <= 126) return { text: "#\\" + s };
  return { error: `"${s}" is not one visible ASCII character (or space, newline, tab)`, text: "#\\?" };
}

// ===== S-expressions for the generator =====
// An atom is a string; a list is { l: [items], id, style }.

const L = (items, style) => ({ l: items, style: style || "call", id: null });

// The 16 colors (docs/emulator.md 「畫面」, tools/emu/src/output.rs).
const PALETTE = [
  ["black", "#000"], ["dark blue", "#00a"], ["dark green", "#0a0"], ["dark cyan", "#0aa"],
  ["dark red", "#a00"], ["dark purple", "#a0a"], ["brown", "#a50"], ["light grey", "#aaa"],
  ["dark grey", "#555"], ["blue", "#55f"], ["green", "#5f5"], ["cyan", "#5ff"],
  ["red", "#f55"], ["magenta", "#f5f"], ["yellow", "#ff5"], ["white", "#fff"],
];

// I/O addresses (docs/interfaces.md, I/O registers).
const IO = { SW: 0xFF00, LEDR: 0xFF08, HEX0: 0xFF10, SWAP: 0xFF48 };
const FB = 0x100000;

// Helper functions the screen blocks call; put at the top of the program
// when used. Plain Lisp, the same as a person would write.
const HELPERS = {
  "_clamp": `(define (_clamp v lo hi)
  (if (< v lo) lo (if (> v hi) hi v)))`,
  // A color (0–15) repeated 4 times: 16 bits, 4 pixels. Shifts and ors,
  // not (* c #x1111): `*` is [opt] and traps UNIMPL on the minimal CPU.
  "_color-word": `(define (_color-word color)
  (let ((c (logand color 15)))
    (logior (logior c (shl c 4)) (logior (shl c 8) (shl c 12)))))`,
  // x and w count 8-pixel columns (0–20); y and h count rows (0–120).
  // Each word is 8 pixels, written as two 16-bit halves (mem-set2!).
  // A row is 20 words = 80 bytes: row × 80 = (row << 6) + (row << 4).
  "_fill-rect": `(define (_fill-rect x y w h color)
  (let ((c (_color-word color))
        (x0 (_clamp x 0 20))
        (x1 (_clamp (+ x w) 0 20))
        (row (_clamp y 0 120))
        (y1 (_clamp (+ y h) 0 120)))
    (while (< row y1)
      (let ((addr (+ ${hexLit(FB)} (shl row 6) (shl row 4) (shl x0 2)))
            (end (+ ${hexLit(FB)} (shl row 6) (shl row 4) (shl x1 2))))
        (while (< addr end)
          (mem-set2! addr c c)
          (set! addr (+ addr 4))))
      (set! row (+ row 1)))))`,
  // Ask for a swap at the next vblank (0xFF48), then wait until it is done.
  "_show-frame": `(define (_show-frame)
  (mem-set! ${hexLit(IO.SWAP)} 0)
  (while (= (logand (mem-ref ${hexLit(IO.SWAP)}) 1) 1)
    #nil))`,
};
const HELPER_NEEDS = { "_fill-rect": ["_clamp", "_color-word"] };

// The Lisp runtime and the OS: assembly functions in tools/lispc/rt/ and
// os/, found when the IDE is built (tools/ide/src/rt.rs) and handed over by
// setRuntime(). Those in os/ (file "os/...") go in the OS category, the
// rest in Runtime.
// Each is { name, params, label, file, decl }, decl being the `extern` line
// the file gives. A call block whose name is one of them, when no function,
// assembly function or global of the program has that name, makes the
// generator put the `extern` at the top (generate().runtime names its
// file); the build request adds the file (tools/ide/src/rt.rs).
let RUNTIME = [];
function setRuntime(funcs) { RUNTIME = Array.isArray(funcs) ? funcs : []; }
const runtimeFunc = (name) => RUNTIME.find((f) => f.name === name) || null;

// ===== block types =====
// parts: strings are labels; {f: name, type, def} a field; {in: name,
// shadow, def} a value slot; {st: name} a list of blocks; {args: true} a
// variable number of value slots (a0, a1, ...).

const CATS = [
  { id: "program", name: "Program", color: "#8e6cd8" },
  { id: "control", name: "Control", color: "#e09a3a" },
  { id: "vars", name: "Variables", color: "#e0663a" },
  { id: "math", name: "Math", color: "#47a868" },
  { id: "logic", name: "Logic", color: "#3a9fa6" },
  { id: "lists", name: "Lists", color: "#c25a9a" },
  { id: "funcs", name: "Functions", color: "#d65577" },
  { id: "rt", name: "Runtime", color: "#6d7a8c" },
  { id: "os", name: "OS", color: "#5b6b9a" },
  { id: "board", name: "Board", color: "#b8962a" },
  { id: "screen", name: "Screen", color: "#4a8fe0" },
];

const num = (name, def) => ({ in: name, shadow: "num", def: String(def) });
const SEL = (name, options, def) => ({ f: name, type: "select", options, def: def ?? options[0][0] });
const NAME = (name, def) => ({ f: name, type: "name", def });

const DEFS = {
  // ---- program ----
  main: { cat: "program", kind: "hat", parts: ["when the program starts", { st: "body" }],
    tip: "(define (main) ...) — the program starts here. The value of the last block is main's result, shown in Output when the program halts.",
    gen: (b, g) => L(["define", L(["main"]), ...g.body(b, "body")], "define") },
  defun: { cat: "program", kind: "hat", parts: ["function", NAME("name", "draw"), "inputs", { f: "params", type: "names", def: "" }, { st: "body" }],
    tip: "(define (name a b ...) ...) — a function. Inputs are names separated by spaces. The value of the last block is what the function gives back.",
    gen: (b, g) => L(["define", L([g.name(b, "name"), ...g.names(b, "params")]), ...g.body(b, "body")], "define") },
  global: { cat: "program", kind: "hat", parts: ["global variable", NAME("name", "score"), "=", num("value", 0)],
    tip: "(define name value) — a variable every function can use and change.",
    gen: (b, g) => L(["define", g.name(b, "name"), g.val(b, "value")], "define") },
  extern: { cat: "program", kind: "hat", parts: ["assembly function", NAME("name", "draw-tile"), "inputs", { f: "params", type: "names", def: "x y" }, "at label", { f: "label", type: "label", def: "io.draw_tile" }],
    tip: "(extern (name a b) label) — call a function written in assembly (another .asm file built with this one). See docs/lispc/interop.md.",
    gen: (b, g) => L(["extern", L([g.name(b, "name"), ...g.names(b, "params")]), g.label(b, "label")], "flat") },
  result: { cat: "program", kind: "stmt", parts: ["result", { in: "v" }],
    tip: "The value given back. Put it last in a function or in main.",
    gen: (b, g) => g.val(b, "v") },

  // ---- control ----
  if: { cat: "control", kind: "stmt", parts: ["if", { in: "c" }, "then", { st: "then" }],
    tip: "(if cond (begin ...)) — runs the blocks inside when the condition is true (anything but #nil).",
    gen: (b, g) => L(["if", g.val(b, "c"), g.seq(b, "then")], "if") },
  ifelse: { cat: "control", kind: "stmt", parts: ["if", { in: "c" }, "then", { st: "then" }, "else", { st: "else" }],
    tip: "(if cond (begin ...) (begin ...))",
    gen: (b, g) => L(["if", g.val(b, "c"), g.seq(b, "then"), g.seq(b, "else")], "if") },
  while: { cat: "control", kind: "stmt", parts: ["repeat while", { in: "c" }, { st: "body" }],
    tip: "(while cond ...) — checks the condition, runs the blocks, and again, until the condition is false.",
    gen: (b, g) => L(["while", g.val(b, "c"), ...g.body(b, "body")], "while") },
  repeat: { cat: "control", kind: "stmt", parts: ["repeat", num("n", 10), "times", { st: "body" }],
    tip: "Runs the blocks n times. Made of let, while and set! with a counter of its own.",
    gen: (b, g) => {
      const i = g.tmp("n");
      return L(["let", L([L([i, "0"], "flat")], "bindings"),
        L(["while", L(["<", i, g.val(b, "n")]), ...g.body(b, "body", true), L(["set!", i, L(["+", i, "1"])])], "while")], "let");
    } },
  for: { cat: "control", kind: "stmt", parts: ["count", NAME("var", "i"), "from", num("a", 0), "to", num("b", 9), { st: "body" }],
    tip: "(let ((i a)) (while (<= i b) ... (set! i (+ i 1)))) — i goes from a up to b, both included.",
    gen: (b, g) => {
      const i = g.name(b, "var");
      return L(["let", L([L([i, g.val(b, "a")], "flat")], "bindings"),
        L(["while", L(["<=", i, g.val(b, "b")]), ...g.body(b, "body", true), L(["set!", i, L(["+", i, "1"])])], "while")], "let");
    } },
  forever: { cat: "control", kind: "stmt", parts: ["forever", { st: "body" }],
    tip: "(while #t ...) — runs the blocks again and again, never stops.",
    gen: (b, g) => L(["while", "#t", ...g.body(b, "body")], "while") },
  ifexpr: { cat: "control", kind: "value", parts: ["if", { in: "c" }, "then", num("a", 1), "else", num("b", 0)],
    tip: "(if cond a b) — the value a when the condition is true, else b.",
    gen: (b, g) => L(["if", g.val(b, "c"), g.val(b, "a"), g.val(b, "b")], "if") },

  // ---- variables ----
  let: { cat: "vars", kind: "stmt", parts: ["with local", NAME("name", "x"), "=", num("v", 0), { st: "body" }],
    tip: "(let ((x v)) ...) — a variable only the blocks inside can use.",
    gen: (b, g) => L(["let", L([L([g.name(b, "name"), g.val(b, "v")], "flat")], "bindings"), ...g.body(b, "body")], "let") },
  set: { cat: "vars", kind: "stmt", parts: ["set", NAME("name", "x"), "to", num("v", 0)],
    tip: "(set! x v) — change a variable, an input or a global.",
    gen: (b, g) => L(["set!", g.name(b, "name"), g.val(b, "v")]) },
  change: { cat: "vars", kind: "stmt", parts: ["change", NAME("name", "x"), "by", num("v", 1)],
    tip: "(set! x (+ x v))",
    gen: (b, g) => { const n = g.name(b, "name"); return L(["set!", n, L(["+", n, g.val(b, "v")])]); } },
  var: { cat: "vars", kind: "value", parts: [NAME("name", "x")],
    tip: "The value of a variable, input or global.",
    gen: (b, g) => g.name(b, "name") },

  // ---- math ----
  num: { cat: "math", kind: "value", parts: [{ f: "v", type: "num", def: "0" }],
    tip: "A whole number, −268435456 to 268435455. 0x1F is hexadecimal.",
    gen: (b, g) => g.number(b, "v") },
  arith: { cat: "math", kind: "value", parts: [num("a", 0), SEL("op", [["+", "+"], ["-", "−"], ["*", "×"], ["/", "÷"], ["mod", "mod"]]), num("b", 0)],
    tip: "(+ a b), (- a b), (* a b), (/ a b), (mod a b). × and ÷ trap UNIMPL with --min.",
    gen: (b, g) => L([g.field(b, "op"), g.val(b, "a"), g.val(b, "b")]) },
  neg: { cat: "math", kind: "value", parts: ["−", num("a", 0)], tip: "(- a)", gen: (b, g) => L(["-", g.val(b, "a")]) },
  bits: { cat: "math", kind: "value", parts: [num("a", 0), SEL("op", [["logand", "bit and"], ["logior", "bit or"], ["logxor", "bit xor"], ["shl", "shift left"], ["shr", "shift right"]]), num("b", 0)],
    tip: "(logand a b), (logior a b), (logxor a b), (shl a n), (shr a n)",
    gen: (b, g) => L([g.field(b, "op"), g.val(b, "a"), g.val(b, "b")]) },
  char: { cat: "math", kind: "value", parts: ["char", { f: "ch", type: "char", def: "A" }],
    tip: "#\\A — a character. Write space, newline or tab for those.",
    gen: (b, g) => g.char(b, "ch") },
  charcode: { cat: "math", kind: "value", parts: ["code of", { in: "c" }], tip: "(char->integer c)", gen: (b, g) => L(["char->integer", g.val(b, "c")]) },
  codechar: { cat: "math", kind: "value", parts: ["char with code", num("n", 65)], tip: "(integer->char n)", gen: (b, g) => L(["integer->char", g.val(b, "n")]) },

  // ---- logic ----
  compare: { cat: "logic", kind: "value", parts: [num("a", 0), SEL("op", [["=", "="], ["!=", "≠"], ["<", "<"], ["<=", "≤"], [">", ">"], [">=", "≥"]]), num("b", 0)],
    tip: "(= a b), (< a b) ... ≠ is (not (= a b)).",
    gen: (b, g) => {
      const op = g.field(b, "op");
      return op === "!=" ? L(["not", L(["=", g.val(b, "a"), g.val(b, "b")])]) : L([op, g.val(b, "a"), g.val(b, "b")]);
    } },
  andor: { cat: "logic", kind: "value", parts: [{ in: "a" }, SEL("op", [["and", "and"], ["or", "or"]]), { in: "b" }],
    tip: "(and a b), (or a b)", gen: (b, g) => L([g.field(b, "op"), g.val(b, "a"), g.val(b, "b")]) },
  not: { cat: "logic", kind: "value", parts: ["not", { in: "a" }], tip: "(not a)", gen: (b, g) => L(["not", g.val(b, "a")]) },
  bool: { cat: "logic", kind: "value", parts: [SEL("v", [["#t", "true"], ["#nil", "false / empty"]])],
    tip: "#t is true. #nil is false, and also the empty list.", gen: (b, g) => g.field(b, "v") },

  // ---- lists ----
  list: { cat: "lists", kind: "value", parts: ["list", { args: true }], defN: 3,
    tip: "(cons a (cons b (cons c #nil))) — a list. Needs the Lisp heap (on by default).",
    gen: (b, g) => g.args(b).reduceRight((rest, x) => L(["cons", x, rest]), "#nil") },
  cons: { cat: "lists", kind: "value", parts: ["pair", { in: "a" }, "and", { in: "b" }], tip: "(cons a b)", gen: (b, g) => L(["cons", g.val(b, "a"), g.val(b, "b")]) },
  car: { cat: "lists", kind: "value", parts: ["first of", { in: "x" }], tip: "(car x)", gen: (b, g) => L(["car", g.val(b, "x")]) },
  cdr: { cat: "lists", kind: "value", parts: ["rest of", { in: "x" }], tip: "(cdr x)", gen: (b, g) => L(["cdr", g.val(b, "x")]) },
  isempty: { cat: "lists", kind: "value", parts: [{ in: "x" }, "is empty?"], tip: "(null? x)", gen: (b, g) => L(["null?", g.val(b, "x")]) },
  // make-vector is not a builtin: it is rt.make_vector in the Runtime
  // category, a call block (see RUNTIME). vector-ref and friends have no
  // blocks yet.

  // ---- functions ----
  call: { cat: "funcs", kind: "value", parts: ["call", { f: "name", type: "func", def: "draw" }, { args: true }], defN: 0,
    tip: "(name a b ...) — call a function. Its value is what the function gives back. It can also stand alone as a step.",
    gen: (b, g) => { const n = g.name(b, "name"); g.runtime(n); return L([n, ...g.args(b)]); } },

  // ---- board ----
  setleds: { cat: "board", kind: "stmt", parts: ["set LEDs to", num("v", 0)],
    tip: `(mem-set! #xFF08 v) — LEDR9–LEDR0 show the low 10 bits of v.`,
    gen: (b, g) => L(["mem-set!", hexLit(IO.LEDR), g.val(b, "v")]) },
  switches: { cat: "board", kind: "value", parts: ["switches"],
    tip: "(mem-ref #xFF00) — SW9–SW0 as a number (0–1023).", gen: () => L(["mem-ref", hexLit(IO.SW)]) },
  switch: { cat: "board", kind: "value", parts: ["switch SW", SEL("k", [...Array(10).keys()].map((k) => [String(k), String(k)])), "is on?"],
    tip: "(not (= (logand (mem-ref #xFF00) mask) 0))",
    gen: (b, g) => L(["not", L(["=", L(["logand", L(["mem-ref", hexLit(IO.SW)]), String(1 << Number(g.field(b, "k")))]), "0"])]) },
  sethex: { cat: "board", kind: "stmt", parts: ["set HEX", SEL("k", [...Array(6).keys()].map((k) => [String(k), String(k)])), "to", { f: "seg", type: "segments", def: "63" }],
    tip: "(mem-set! #xFF10 bits) — click the segments to light them. The register bit is 0 for a lit segment.",
    gen: (b, g) => L(["mem-set!", hexLit(IO.HEX0 + 4 * Number(g.field(b, "k"))), hexLit(0xFF & ~Number(g.field(b, "seg")))]) },
  sethexraw: { cat: "board", kind: "stmt", parts: ["set HEX", SEL("k", [...Array(6).keys()].map((k) => [String(k), String(k)])), "to bits", num("v", "0xFF")],
    tip: "(mem-set! #xFF10 v) — bit 0 is segment a … bit 6 is g, bit 7 the dot; 0 lights it.",
    gen: (b, g) => L(["mem-set!", hexLit(IO.HEX0 + 4 * Number(g.field(b, "k"))), g.val(b, "v")]) },
  wait: { cat: "board", kind: "stmt", parts: ["wait", num("n", 1000), "loops"],
    tip: "Counts to n doing nothing, to slow a program down.",
    gen: (b, g) => {
      const i = g.tmp("w");
      return L(["let", L([L([i, "0"], "flat")], "bindings"),
        L(["while", L(["<", i, g.val(b, "n")]), L(["set!", i, L(["+", i, "1"])])], "while")], "let");
    } },

  // ---- screen ----
  color: { cat: "screen", kind: "value", parts: [{ f: "c", type: "color", def: "12" }],
    tip: "A color of the 16-color palette (0–15).", gen: (b, g) => String(Number(g.field(b, "c"))) },
  clear: { cat: "screen", kind: "stmt", parts: ["fill screen with", { in: "c", shadow: "color", def: "0" }],
    tip: "Paints the whole screen one color.",
    gen: (b, g) => { g.helper("_fill-rect"); return L(["_fill-rect", "0", "0", "20", "120", g.val(b, "c")]); } },
  rect: { cat: "screen", kind: "stmt", parts: ["fill rect at column", num("x", 0), "row", num("y", 0), "width", num("w", 4), "height", num("h", 16), "with", { in: "c", shadow: "color", def: "12" }],
    tip: "Columns are 8 pixels wide: x and width count columns (the screen is 20 across); row and height count pixels (120 down). The screen can only be painted 8 pixels at a time.",
    gen: (b, g) => { g.helper("_fill-rect"); return L(["_fill-rect", g.val(b, "x"), g.val(b, "y"), g.val(b, "w"), g.val(b, "h"), g.val(b, "c")]); } },
  show: { cat: "screen", kind: "stmt", parts: ["show frame"],
    tip: "Swaps the picture you drew onto the screen at the next vblank, and waits for it. Drawing goes to the hidden picture, so draw a whole frame, then show it.",
    gen: (b, g) => { g.helper("_show-frame"); return L(["_show-frame"]); } },
};

function hexLit(v) { return "#x" + v.toString(16).toUpperCase(); }

// The palette, in order, by category.
const PALETTE_ORDER = {
  program: ["main", "defun", "result", "global", "extern"],
  control: ["if", "ifelse", "repeat", "for", "while", "forever", "ifexpr"],
  vars: ["let", "set", "change", "var"],
  math: ["num", "arith", "neg", "bits", "char", "charcode", "codechar"],
  logic: ["compare", "andor", "not", "bool"],
  lists: ["list", "cons", "car", "cdr", "isempty"],
  funcs: ["call"],
  rt: [], // filled from RUNTIME, see paletteItems
  os: [], // likewise, the functions in os/
  board: ["setleds", "switches", "switch", "sethex", "sethexraw", "wait"],
  screen: ["clear", "rect", "show", "color"],
};

// What the palette shows for category `cat`: block types, or for the
// runtime (rt) and the OS (os) a call block already set to each function
// of that folder, as { t, f, n, tip }.
const isOsFunc = (fn) => String(fn.file).startsWith("os/");
function paletteItems(cat) {
  if (cat !== "rt" && cat !== "os") return PALETTE_ORDER[cat];
  return RUNTIME.filter((fn) => isOsFunc(fn) === (cat === "os")).map((fn) => ({
    t: "call", f: { name: fn.name }, n: fn.params.length,
    tip: `${fn.decl} — in ${fn.file}. Using it adds this extern and the file to the build.`,
  }));
}

// A new block for a palette item (a type, or a preset from paletteItems).
function makeFromPalette(item) {
  if (typeof item === "string") return makeBlock(item);
  const b = makeBlock(item.t);
  Object.assign(b.f, item.f || {});
  if (item.n !== undefined) b.n = item.n;
  return b;
}

// ===== blocks as data =====

let nextId = 1;
const newId = () => "b" + (nextId++);

function makeBlock(t) {
  const def = DEFS[t];
  const b = { id: newId(), t, f: {}, in: {}, st: {} };
  for (const p of def.parts) {
    if (p.f) b.f[p.f] = p.def;
    if (p.in && p.shadow) b.f[p.in] = p.def;
    if (p.st) b.st[p.st] = [];
    if (p.args) b.n = def.defN ?? 0;
  }
  return b;
}

// Gives every block an id (blocks from a file have none) and fills in what
// an older file may lack.
function normalize(b) {
  if (!b || !DEFS[b.t]) return null;
  const fresh = makeBlock(b.t);
  const out = { id: newId(), t: b.t, f: { ...fresh.f, ...(b.f || {}) }, in: {}, st: {}, n: b.n ?? fresh.n };
  if (out.n === undefined) delete out.n;
  for (const [k, v] of Object.entries(b.in || {})) { const c = normalize(v); if (c) out.in[k] = c; }
  for (const k of Object.keys(fresh.st)) out.st[k] = (b.st?.[k] || []).map(normalize).filter(Boolean);
  return out;
}

function parseWorkspace(text) {
  let data = {};
  if (typeof text === "string") {
    if (text.trim()) data = JSON.parse(text);
  } else if (text) data = text;
  const stacks = (data.stacks || []).map((s) => ({
    x: Number(s.x) || 0, y: Number(s.y) || 0,
    blocks: (s.blocks || []).map(normalize).filter(Boolean),
  })).filter((s) => s.blocks.length);
  return { version: 1, stacks };
}

// The workspace as a file: no ids, fields kept.
function serialize(ws) {
  const strip = (b) => {
    const o = { t: b.t };
    if (Object.keys(b.f).length) o.f = b.f;
    const ins = Object.entries(b.in).filter(([, v]) => v);
    if (ins.length) o.in = Object.fromEntries(ins.map(([k, v]) => [k, strip(v)]));
    const sts = Object.entries(b.st).filter(([, v]) => v.length);
    if (sts.length) o.st = Object.fromEntries(sts.map(([k, v]) => [k, v.map(strip)]));
    if (b.n !== undefined) o.n = b.n;
    return o;
  };
  return JSON.stringify({ version: 1, stacks: ws.stacks.map((s) => ({ x: Math.round(s.x), y: Math.round(s.y), blocks: s.blocks.map(strip) })) }, null, 1);
}

function walk(b, fn) {
  fn(b);
  for (const c of Object.values(b.in)) if (c) walk(c, fn);
  for (const list of Object.values(b.st)) for (const c of list) walk(c, fn);
}

// ===== generator =====

// Workspace -> { code, lines: [block id or null per line], ranges: {id: [first, last]},
//                problems: [{ id, text }] }. Lines count from 1.
function generate(wsOrText) {
  const ws = (wsOrText && wsOrText.stacks && wsOrText.stacks.every((s) => s.blocks.every((b) => b.id)))
    ? wsOrText : parseWorkspace(wsOrText);
  const problems = [];
  const helpers = new Set();
  const usedRuntime = new Set();
  let tmpCount = 0;
  // Top-level names the program defines itself: a call to one of them is
  // not a runtime call, even when a runtime function has the same name.
  const ownNames = new Set();
  for (const s of ws.stacks) {
    const b = s.blocks[0];
    if (b && (b.t === "defun" || b.t === "extern" || b.t === "global")) ownNames.add(String(b.f.name ?? "").trim());
  }

  const g = {
    gen(b) {
      const n = DEFS[b.t].gen(b, g);
      if (n && typeof n === "object" && !n.id) n.id = b.id;
      return n;
    },
    val(b, slot) {
      const c = b.in[slot];
      if (c) {
        if (DEFS[c.t].kind !== "value") problems.push({ id: c.id, text: "this block gives no value here" });
        return g.gen(c);
      }
      const p = DEFS[b.t].parts.find((x) => x.in === slot);
      if (p && p.shadow === "num") return g.number(b, slot);
      if (p && p.shadow === "color") return String(Number(b.f[slot]) & 15);
      problems.push({ id: b.id, text: `"${DEFS[b.t].parts.filter((x) => typeof x === "string")[0] || b.t}" has an empty input; #nil is used` });
      return "#nil";
    },
    // The blocks of a list as body forms; at least one.
    body(b, list, allowEmpty) {
      const items = (b.st[list] || []).map((c) => g.gen(c));
      if (!items.length && !allowEmpty) return ["#nil"];
      return items;
    },
    // The blocks of a list as one form: (begin ...) when more than one.
    seq(b, list) {
      const items = g.body(b, list);
      return items.length === 1 ? items[0] : L(["begin", ...items], "begin");
    },
    args(b) { return [...Array(b.n || 0).keys()].map((i) => g.val(b, "a" + i)); },
    field(b, f) { return String(b.f[f]); },
    name(b, f) {
      const s = String(b.f[f] ?? "").trim();
      const why = nameProblem(s);
      if (why) problems.push({ id: b.id, text: why });
      return s || "_";
    },
    names(b, f) {
      const list = splitNames(b.f[f]);
      for (const s of list) { const why = nameProblem(s); if (why) problems.push({ id: b.id, text: why }); }
      if (new Set(list).size !== list.length) problems.push({ id: b.id, text: "two inputs have the same name" });
      return list;
    },
    label(b, f) {
      const s = String(b.f[f] ?? "").trim();
      if (!/^[A-Za-z_][A-Za-z0-9_.]*$/.test(s)) problems.push({ id: b.id, text: `"${s}" is not an assembly label` });
      return s;
    },
    number(b, f) {
      const r = numberLiteral(b.f[f]);
      if (r.error) problems.push({ id: b.id, text: r.error });
      return r.text;
    },
    char(b, f) {
      const r = charLiteral(b.f[f]);
      if (r.error) problems.push({ id: b.id, text: r.error });
      return r.text;
    },
    tmp(prefix) { return `_${prefix}${++tmpCount}`; },
    helper(name) { helpers.add(name); for (const n of HELPER_NEEDS[name] || []) helpers.add(n); },
    runtime(name) { if (!ownNames.has(name) && runtimeFunc(name)) usedRuntime.add(name); },
  };

  // Top-level forms in reading order (top to bottom, then left to right).
  const order = [...ws.stacks].sort((a, b) => (a.y - b.y) || (a.x - b.x));
  const tops = [];
  let hasMain = false;
  for (const s of order) {
    const first = s.blocks[0];
    if (DEFS[first.t].kind !== "hat") continue; // loose blocks are not part of the program
    if (first.t === "main") {
      if (hasMain) problems.push({ id: first.id, text: "there is more than one \"when the program starts\" block" });
      hasMain = true;
    }
    tops.push(g.gen(first));
  }
  if (!hasMain) problems.push({ id: null, text: "there is no \"when the program starts\" block (Program), so there is no main" });

  const lines = [";; Made from blocks by the SLM32 IDE. Change the blocks, not this text."];
  const ids = [null];
  const runtime = RUNTIME.filter((fn) => usedRuntime.has(fn.name));
  if (runtime.length) {
    lines.push("");
    ids.push(null);
    for (const fn of runtime) { lines.push(fn.decl); ids.push(null); }
  }
  const order2 = ["_clamp", "_color-word", "_fill-rect", "_show-frame"].filter((h) => helpers.has(h));
  for (const h of order2) {
    lines.push("");
    ids.push(null);
    for (const l of HELPERS[h].split("\n")) { lines.push(l); ids.push(null); }
  }
  for (const t of tops) {
    lines.push("");
    ids.push(null);
    for (const l of fmt(t, 0)) { lines.push(l.text); ids.push(l.id); }
  }
  const ranges = {};
  ids.forEach((id, i) => {
    if (!id) return;
    const r = ranges[id];
    if (!r) ranges[id] = [i + 1, i + 1]; else r[1] = i + 1;
  });
  // A block's range covers its children's lines too.
  for (const s of ws.stacks) for (const b of s.blocks) spanRanges(b, ranges);
  return { code: lines.join("\n") + "\n", lines: ids, ranges, problems, runtime: [...new Set(runtime.map((fn) => fn.file))] };
}

function spanRanges(b, ranges) {
  let r = ranges[b.id] ? [...ranges[b.id]] : null;
  const kids = [...Object.values(b.in).filter(Boolean), ...Object.values(b.st).flat()];
  for (const c of kids) {
    const cr = spanRanges(c, ranges);
    if (cr) r = r ? [Math.min(r[0], cr[0]), Math.max(r[1], cr[1])] : [...cr];
  }
  if (r) ranges[b.id] = r;
  return r;
}

// ===== pretty printer =====

const WIDTH = 72;
const STYLE = { // header items kept on the first line, indent of the rest, always broken
  define: { head: 1, indent: 2, brk: true },
  let: { head: 1, indent: 2, brk: true },
  while: { head: 1, indent: 2, brk: true },
  begin: { head: 0, indent: 2, brk: true },
  if: { head: 1, indent: 4, brk: false },
};

const flat = (n) => typeof n === "string" ? n : "(" + n.l.map(flat).join(" ") + ")";
function mustBreak(n) {
  if (typeof n === "string") return false;
  const st = STYLE[n.style];
  if (st && st.brk && n.l.length > 1 + st.head) return true;
  return n.l.some(mustBreak);
}

// -> [{ text, id }]; the first line starts at column `col`, later lines
// carry their own indentation.
function fmt(n, col) {
  if (typeof n === "string") return [{ text: n, id: null }];
  const f = flat(n);
  if (n.style === "flat" || (!mustBreak(n) && col + f.length <= WIDTH)) return [{ text: f, id: n.id }];
  if (n.style === "bindings") {
    // ((a 1)
    //  (b 2))
    const out = [];
    n.l.forEach((item, i) => {
      const lines = fmt(item, col + 1);
      const pad = i === 0 ? "(" : " ".repeat(col + 1);
      out.push({ text: pad + lines[0].text, id: lines[0].id }, ...lines.slice(1));
    });
    out[out.length - 1].text += ")";
    return out.length ? out : [{ text: "()", id: n.id }];
  }
  const st = STYLE[n.style] || { head: 1, indent: null };
  const head = n.l.slice(0, 1 + st.head);
  const rest = n.l.slice(1 + st.head);
  // first line: "(" + head items, where an item may itself span lines
  const out = [{ text: "(", id: n.id }];
  let c = col + 1;
  head.forEach((item, i) => {
    if (i > 0) { out[out.length - 1].text += " "; c += 1; }
    const lines = fmt(item, c);
    out[out.length - 1].text += lines[0].text;
    out.push(...lines.slice(1));
    c = out.length === 1 ? col + out[0].text.length : out[out.length - 1].text.length;
  });
  // Calls line their arguments up under the first one.
  const ind = st.indent !== null ? col + st.indent : col + 2 + flat(n.l[0]).length;
  for (const item of rest) {
    const lines = fmt(item, ind);
    out.push({ text: " ".repeat(ind) + lines[0].text, id: lines[0].id ?? n.id }, ...lines.slice(1));
  }
  out[out.length - 1].text += ")";
  return out;
}

const BlocksCore = { DEFS, CATS, PALETTE, PALETTE_ORDER, paletteItems, makeFromPalette, setRuntime, makeBlock, parseWorkspace, serialize, generate, nameProblem, walk, splitNames };
root.BlocksCore = BlocksCore;
if (typeof module !== "undefined") module.exports = BlocksCore;

// ===== the editor =====

if (typeof document === "undefined") return;

const h = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
const catColor = (id) => CATS.find((c) => c.id === id).color;

// Segment polygons of the 7-segment picker (bit 0 = a … bit 6 = g, bit 7 = dot).
const SEG = {
  0: "4,1 14,1 12,3 6,3", 1: "15,2 16,3 16,10 14,9 14,4", 2: "16,12 16,19 15,20 14,18 14,13",
  3: "4,21 14,21 12,19 6,19", 4: "2,12 4,13 4,18 3,20 2,19", 5: "2,3 3,2 4,4 4,9 2,10", 6: "4,11 6,10 12,10 14,11 12,12 6,12",
};

class BlockEditor {
  // opts.onChange(text) is called after every change, with the file text.
  // opts.onSelect(id) when a block is selected.
  constructor(container, opts = {}) {
    this.opts = opts;
    this.root = h("div", "blk-root");
    this.palette = h("div", "blk-palette");
    this.cats = h("div", "blk-cats");
    this.pblocks = h("div", "blk-pblocks");
    this.palette.append(this.cats, this.pblocks);
    this.canvasWrap = h("div", "blk-canvas-wrap");
    this.canvas = h("div", "blk-canvas");
    this.canvasWrap.append(this.canvas);
    this.root.append(this.palette, this.canvasWrap);
    container.append(this.root);
    this.marker = h("div", "blk-marker hidden");
    document.body.append(this.marker);
    this.ws = { version: 1, stacks: [] };
    this.undoStack = [];
    this.redoStack = [];
    this.selected = null;
    this.problemIds = new Set();
    this.cat = "program";
    this.datalists = { names: h("datalist"), funcs: h("datalist") };
    this.datalists.names.id = "blk-dl-names-" + Math.random().toString(36).slice(2);
    this.datalists.funcs.id = "blk-dl-funcs-" + Math.random().toString(36).slice(2);
    this.root.append(this.datalists.names, this.datalists.funcs);
    this.renderPalette();
    this.canvas.addEventListener("pointerdown", (ev) => { if (ev.target === this.canvas) this.select(null); });
    this.root.addEventListener("keydown", (ev) => this.onKey(ev));
    this.root.tabIndex = 0;
    this.onContext = (ev) => this.contextMenu(ev);
    this.root.addEventListener("contextmenu", this.onContext);
  }

  destroy() { this.marker.remove(); this.root.remove(); this.closeMenu(); }

  load(text) {
    this.ws = parseWorkspace(text);
    this.undoStack = [];
    this.redoStack = [];
    this.render();
  }

  text() { return serialize(this.ws); }

  // Record the state before a change, for undo.
  snapshot() {
    this.undoStack.push(serialize(this.ws));
    if (this.undoStack.length > 100) this.undoStack.shift();
    this.redoStack = [];
  }
  changed() {
    this.render();
    this.opts.onChange?.(this.text());
  }
  undo() {
    if (!this.undoStack.length) return;
    this.redoStack.push(serialize(this.ws));
    this.ws = parseWorkspace(this.undoStack.pop());
    this.changed();
  }
  redo() {
    if (!this.redoStack.length) return;
    this.undoStack.push(serialize(this.ws));
    this.ws = parseWorkspace(this.redoStack.pop());
    this.changed();
  }

  // Lines the stacks up in one column.
  cleanUp() {
    this.snapshot();
    let y = 16;
    const order = [...this.ws.stacks].sort((a, b) => (a.y - b.y) || (a.x - b.x));
    for (const s of order) {
      s.x = 16; s.y = y;
      const el = this.canvas.querySelector(`[data-stack="${this.ws.stacks.indexOf(s)}"]`);
      y += (el ? el.offsetHeight : 60) + 20;
    }
    this.changed();
  }

  // ----- palette -----

  renderPalette() {
    this.cats.replaceChildren();
    for (const c of CATS) {
      const b = h("button", "blk-cat" + (c.id === this.cat ? " active" : ""));
      b.append(h("span", "blk-cat-dot"), h("span", "", c.name));
      b.style.setProperty("--c", c.color);
      b.onclick = () => { this.cat = c.id; this.renderPalette(); };
      this.cats.append(b);
    }
    this.pblocks.replaceChildren();
    const note = { rt: "Assembly functions from tools/lispc/rt/. Using one adds its extern and its .asm file to the build. Most need the Lisp heap.", os: "The OS's assembly functions from os/ (those with a ;! line). Using one adds its extern and its .asm file to the build.", lists: "Lists need the Lisp heap (on by default).", screen: "Draw on the hidden picture, then \"show frame\".", board: "SW, LEDR and HEX are on the Board panel." }[this.cat];
    if (note) this.pblocks.append(h("div", "blk-note", note));
    const items = paletteItems(this.cat);
    if (this.cat === "rt" && !items.length) this.pblocks.append(h("div", "blk-note", "No runtime functions were found in tools/lispc/rt/ (or the IDE's wasm is not loaded yet)."));
    if (this.cat === "os" && !items.length) this.pblocks.append(h("div", "blk-note", "No OS functions were found in os/ (or the IDE's wasm is not loaded yet)."));
    for (const item of items) {
      const b = makeFromPalette(item);
      const el = this.renderBlock(b, true);
      el.title = typeof item === "string" ? DEFS[item].tip : item.tip;
      el.addEventListener("pointerdown", (ev) => this.startDrag(ev, { fromPalette: item }, el));
      const wrap = h("div", "blk-pitem");
      wrap.append(el);
      this.pblocks.append(wrap);
    }
  }

  // ----- drawing -----

  render() {
    const scroll = [this.canvasWrap.scrollLeft, this.canvasWrap.scrollTop];
    this.canvas.replaceChildren();
    let maxX = 0, maxY = 0;
    this.ws.stacks.forEach((s, i) => {
      const el = h("div", "blk-stack");
      el.dataset.stack = i;
      el.style.left = s.x + "px";
      el.style.top = s.y + "px";
      const hat = DEFS[s.blocks[0].t].kind === "hat";
      if (!hat) { el.classList.add("loose"); el.title = "Not part of the program: only blocks inside a Program block (purple) run."; }
      for (const b of s.blocks) el.append(this.renderBlock(b));
      if (!hat && DEFS[s.blocks[0].t].kind !== "value") el.append(h("div", "blk-end"));
      this.canvas.append(el);
      maxX = Math.max(maxX, s.x + 400);
      maxY = Math.max(maxY, s.y + 300);
    });
    this.canvas.style.width = Math.max(maxX, this.canvasWrap.clientWidth) + "px";
    this.canvas.style.height = Math.max(maxY, this.canvasWrap.clientHeight) + "px";
    if (!this.ws.stacks.length) {
      const hint = h("div", "blk-hint");
      hint.innerHTML = "Drag blocks here from the left.<br>Start with <b>when the program starts</b> in <b>Program</b>.";
      this.canvas.append(hint);
    }
    [this.canvasWrap.scrollLeft, this.canvasWrap.scrollTop] = scroll;
    this.updateDatalists();
    this.markProblems(this.problemIds);
    if (this.selected) this.canvas.querySelector(`[data-id="${this.selected}"]`)?.classList.add("selected");
  }

  updateDatalists() {
    const names = new Set(), funcs = new Set();
    for (const s of this.ws.stacks) for (const b of s.blocks) walk(b, (x) => {
      if (x.t === "defun" || x.t === "extern") { funcs.add(x.f.name); splitNames(x.f.params).forEach((p) => names.add(p)); }
      if (x.t === "global" || x.t === "let" || x.t === "set") names.add(x.f.name);
      if (x.t === "for") names.add(x.f.var);
    });
    for (const fn of RUNTIME) funcs.add(fn.name);
    this.datalists.names.replaceChildren(...[...names].filter(Boolean).sort().map((n) => { const o = h("option"); o.value = n; return o; }));
    this.datalists.funcs.replaceChildren(...[...funcs].filter(Boolean).sort().map((n) => { const o = h("option"); o.value = n; return o; }));
  }

  // The parameter count of function `name` in the workspace, or null.
  arity(name) {
    for (const s of this.ws.stacks) {
      const b = s.blocks[0];
      if ((b.t === "defun" || b.t === "extern") && b.f.name === name) return splitNames(b.f.params).length;
    }
    const fn = runtimeFunc(name);
    return fn ? fn.params.length : null;
  }

  renderBlock(b, inPalette = false) {
    const def = DEFS[b.t];
    const el = h("div", `blk k-${def.kind}`);
    el.dataset.id = b.id;
    el.style.setProperty("--c", catColor(def.cat));
    if (!inPalette) el.title = def.tip;
    let row = null;
    const newRow = () => { row = h("div", "blk-row"); el.append(row); return row; };
    for (const p of def.parts) {
      if (p.st) {
        row = null;
        const mouth = h("div", "blk-mouth");
        mouth.dataset.parent = b.id;
        mouth.dataset.list = p.st;
        for (const c of b.st[p.st]) mouth.append(this.renderBlock(c, inPalette));
        el.append(mouth);
        continue;
      }
      if (!row) newRow();
      if (typeof p === "string") row.append(h("span", "blk-label", p));
      else if (p.f) row.append(this.renderField(b, p, inPalette));
      else if (p.in) row.append(this.renderSlot(b, p.in, p, inPalette));
      else if (p.args) {
        for (let i = 0; i < (b.n || 0); i++) row.append(this.renderSlot(b, "a" + i, {}, inPalette));
        if (!inPalette) {
          const plus = h("button", "blk-mini", "+"), minus = h("button", "blk-mini", "−");
          plus.title = "One more input"; minus.title = "One input less";
          plus.onclick = () => { this.snapshot(); b.n = (b.n || 0) + 1; this.changed(); };
          minus.onclick = () => {
            if (!b.n) return;
            this.snapshot();
            b.n -= 1;
            const gone = b.in["a" + b.n];
            delete b.in["a" + b.n];
            if (gone) this.dropLoose([gone], this.posOf(el, 40));
            this.changed();
          };
          for (const m of [plus, minus]) m.addEventListener("pointerdown", (ev) => ev.stopPropagation());
          row.append(minus, plus);
        }
      }
    }
    if (def.kind === "hat" && !el.querySelector(".blk-mouth") && def.parts.some((p) => p.st)) newRow();
    if (!inPalette) {
      el.addEventListener("pointerdown", (ev) => {
        if (ev.button !== 0 || ev.target.closest("input, select, button, .blk-seg")) return;
        if (ev.target.closest(".blk") !== el) return;
        this.select(b.id);
        this.startDrag(ev, { id: b.id }, el);
      });
    }
    return el;
  }

  renderField(b, p, inPalette) {
    const set = (v) => {
      if (b.f[p.f] === v) return;
      if (!this.fieldSnap) { this.snapshot(); this.fieldSnap = true; }
      b.f[p.f] = v;
      this.opts.onChange?.(this.text());
    };
    const stop = (e) => e.addEventListener("pointerdown", (ev) => ev.stopPropagation());
    const done = () => { this.fieldSnap = false; this.updateDatalists(); };
    if (p.type === "select") {
      const s = h("select", "blk-select");
      for (const [v, label] of p.options) { const o = h("option", "", label); o.value = v; s.append(o); }
      s.value = b.f[p.f];
      s.disabled = inPalette;
      s.onchange = () => { set(s.value); done(); };
      stop(s);
      return s;
    }
    if (p.type === "color") {
      const s = h("select", "blk-select blk-color");
      PALETTE.forEach(([name, css], i) => { const o = h("option", "", `${i} ${name}`); o.value = String(i); o.style.background = css; o.style.color = i === 0 || (i >= 1 && i <= 6) || i === 8 ? "#fff" : "#000"; s.append(o); });
      s.value = String(b.f[p.f]);
      const paint = () => { const [, css] = PALETTE[Number(s.value)] || PALETTE[0]; s.style.background = css; s.style.color = [0, 1, 2, 3, 4, 5, 6, 8].includes(Number(s.value)) ? "#fff" : "#000"; };
      paint();
      s.disabled = inPalette;
      s.onchange = () => { set(s.value); paint(); done(); };
      stop(s);
      return s;
    }
    if (p.type === "segments") {
      const NS = "http://www.w3.org/2000/svg";
      const svg = document.createElementNS(NS, "svg");
      svg.setAttribute("viewBox", "0 0 20 23");
      svg.setAttribute("class", "blk-seg");
      const draw = () => {
        const v = Number(b.f[p.f]);
        for (const poly of svg.querySelectorAll("[data-b]")) poly.classList.toggle("on", ((v >> Number(poly.dataset.b)) & 1) === 1);
      };
      for (const [bit, pts] of Object.entries(SEG)) {
        const poly = document.createElementNS(NS, "polygon");
        poly.setAttribute("points", pts);
        poly.dataset.b = bit;
        svg.append(poly);
      }
      const dot = document.createElementNS(NS, "circle");
      dot.setAttribute("cx", "18.5"); dot.setAttribute("cy", "21"); dot.setAttribute("r", "1.2"); dot.dataset.b = "7";
      svg.append(dot);
      if (!inPalette) {
        svg.addEventListener("pointerdown", (ev) => {
          ev.stopPropagation();
          const bit = ev.target.dataset?.b;
          if (bit === undefined) return;
          this.snapshot();
          b.f[p.f] = String(Number(b.f[p.f]) ^ (1 << Number(bit)));
          draw();
          this.opts.onChange?.(this.text());
        });
      }
      draw();
      return svg;
    }
    const inp = h("input", "blk-input");
    inp.value = b.f[p.f] ?? "";
    inp.spellcheck = false;
    inp.disabled = inPalette;
    if (p.type === "name") inp.setAttribute("list", this.datalists.names.id);
    if (p.type === "func") inp.setAttribute("list", this.datalists.funcs.id);
    const fit = () => { inp.style.width = `calc(${Math.max(p.type === "num" ? 1 : 2, inp.value.length)}ch + 16px)`; };
    fit();
    inp.oninput = () => { fit(); set(inp.value); };
    inp.onchange = () => {
      done();
      if (p.type === "func") {
        const n = this.arity(inp.value.trim());
        if (n !== null && n !== b.n) { b.n = n; this.render(); this.opts.onChange?.(this.text()); }
      }
    };
    inp.onblur = done;
    stop(inp);
    return inp;
  }

  renderSlot(b, name, p, inPalette) {
    const slot = h("span", "blk-slot");
    slot.dataset.parent = b.id;
    slot.dataset.slot = name;
    const child = b.in[name];
    if (child) {
      slot.append(this.renderBlock(child, inPalette));
    } else if (p.shadow === "num") {
      slot.classList.add("shadow");
      slot.append(this.renderField(b, { f: name, type: "num" }, inPalette));
    } else if (p.shadow === "color") {
      slot.classList.add("shadow");
      slot.append(this.renderField(b, { f: name, type: "color" }, inPalette));
    } else {
      slot.classList.add("empty");
    }
    return slot;
  }

  // ----- selection, problems, keys -----

  select(id) {
    this.selected = id;
    for (const e of this.canvas.querySelectorAll(".blk.selected")) e.classList.remove("selected");
    if (id) this.canvas.querySelector(`[data-id="${id}"]`)?.classList.add("selected");
    this.opts.onSelect?.(id);
  }

  // Scrolls to block `id` and flashes it.
  reveal(id) {
    const el = this.canvas.querySelector(`[data-id="${id}"]`);
    if (!el) return;
    this.select(id);
    el.scrollIntoView({ block: "nearest", inline: "nearest" });
    el.classList.remove("flash");
    void el.offsetWidth;
    el.classList.add("flash");
  }

  markProblems(ids) {
    this.problemIds = new Set(ids);
    for (const e of this.canvas.querySelectorAll(".blk.problem")) e.classList.remove("problem");
    for (const id of this.problemIds) this.canvas.querySelector(`[data-id="${id}"]`)?.classList.add("problem");
  }

  onKey(ev) {
    if (ev.target.closest("input, select")) return;
    const mod = ev.ctrlKey || ev.metaKey;
    if (mod && ev.key.toLowerCase() === "z" && !ev.shiftKey) { ev.preventDefault(); this.undo(); }
    else if (mod && (ev.key.toLowerCase() === "y" || (ev.key.toLowerCase() === "z" && ev.shiftKey))) { ev.preventDefault(); this.redo(); }
    else if ((ev.key === "Delete" || ev.key === "Backspace") && this.selected) { ev.preventDefault(); this.deleteBlock(this.selected); }
    else if (mod && ev.key.toLowerCase() === "d" && this.selected) { ev.preventDefault(); this.duplicate(this.selected); }
  }

  // ----- tree edits -----

  // Where block `id` is: { list, index } for a stack or a list of blocks,
  // { parent, slot } for a value slot.
  locate(id) {
    for (const s of this.ws.stacks) {
      const i = s.blocks.findIndex((b) => b.id === id);
      if (i >= 0) return { list: s.blocks, index: i, stack: s, block: s.blocks[i] };
      for (const b of s.blocks) {
        let found = null;
        walk(b, (x) => {
          if (found) return;
          for (const [k, c] of Object.entries(x.in)) if (c && c.id === id) found = { parent: x, slot: k, block: c };
          for (const list of Object.values(x.st)) {
            const j = list.findIndex((c) => c.id === id);
            if (j >= 0) found = { list, index: j, block: list[j] };
          }
        });
        if (found) return found;
      }
    }
    return null;
  }

  findBlock(id) { return this.locate(id)?.block ?? null; }

  // Takes block `id` out. A block in a list takes the blocks under it too,
  // as in Scratch, unless `single`. Returns the blocks taken.
  detach(id, single = false) {
    const at = this.locate(id);
    if (!at) return [];
    if (at.parent) { delete at.parent.in[at.slot]; return [at.block]; }
    const taken = at.list.splice(at.index, single ? 1 : at.list.length - at.index);
    if (at.stack && !at.stack.blocks.length) this.ws.stacks.splice(this.ws.stacks.indexOf(at.stack), 1);
    return taken;
  }

  dropLoose(blocks, pos) { this.ws.stacks.push({ x: pos.x, y: pos.y, blocks }); }

  posOf(el, dx = 0) {
    const r = el.getBoundingClientRect(), c = this.canvas.getBoundingClientRect();
    return { x: r.left - c.left + dx, y: r.bottom - c.top + 10 };
  }

  deleteBlock(id) {
    this.snapshot();
    this.detach(id, true);
    this.selected = null;
    this.changed();
  }

  duplicate(id) {
    const b = this.findBlock(id);
    if (!b) return;
    this.snapshot();
    const copy = parseWorkspace({ stacks: [{ x: 0, y: 0, blocks: [JSON.parse(serialize({ stacks: [{ x: 0, y: 0, blocks: [b] }] })).stacks[0].blocks[0]] }] }).stacks[0].blocks[0];
    const el = this.canvas.querySelector(`[data-id="${id}"]`);
    this.dropLoose([copy], el ? this.posOf(el, 20) : { x: 20, y: 20 });
    this.changed();
  }

  contextMenu(ev) {
    const el = ev.target.closest(".blk");
    if (!el || !this.canvas.contains(el)) return;
    ev.preventDefault();
    const id = el.dataset.id;
    this.select(id);
    this.closeMenu();
    const m = h("div", "blk-menu");
    const item = (text, fn) => { const b = h("button", "", text); b.onclick = () => { this.closeMenu(); fn(); }; m.append(b); };
    item("Duplicate  (Ctrl+D)", () => this.duplicate(id));
    item("Delete  (Del)", () => this.deleteBlock(id));
    item("Clean up all", () => this.cleanUp());
    m.style.left = ev.clientX + "px";
    m.style.top = ev.clientY + "px";
    document.body.append(m);
    this.menu = m;
    setTimeout(() => document.addEventListener("pointerdown", this.menuCloser = (e) => { if (!m.contains(e.target)) this.closeMenu(); }), 0);
  }
  closeMenu() {
    this.menu?.remove();
    this.menu = null;
    if (this.menuCloser) document.removeEventListener("pointerdown", this.menuCloser);
  }

  // ----- drag and drop -----

  startDrag(ev, what, el) {
    if (ev.button !== 0) return;
    ev.preventDefault();
    this.root.focus({ preventScroll: true });
    const start = { x: ev.clientX, y: ev.clientY };
    const rect = el.getBoundingClientRect();
    const grab = { x: ev.clientX - rect.left, y: ev.clientY - rect.top };
    let drag = null;

    const move = (e) => {
      if (!drag) {
        if (Math.hypot(e.clientX - start.x, e.clientY - start.y) < 4) return;
        drag = this.beginDrag(what);
        if (!drag) return;
      }
      drag.ghost.style.left = (e.clientX - grab.x) + "px";
      drag.ghost.style.top = (e.clientY - grab.y) + "px";
      drag.target = this.findTarget(e.clientX, e.clientY, drag);
      this.showTarget(drag.target);
    };
    const up = (e) => {
      document.removeEventListener("pointermove", move);
      document.removeEventListener("pointerup", up);
      if (!drag) return;
      drag.ghost.remove();
      this.marker.classList.add("hidden");
      for (const s of document.querySelectorAll(".blk-slot.target")) s.classList.remove("target");
      this.finishDrag(drag, e.clientX - grab.x, e.clientY - grab.y);
    };
    document.addEventListener("pointermove", move);
    document.addEventListener("pointerup", up);
  }

  beginDrag(what) {
    const before = serialize(this.ws);
    let blocks;
    if (what.fromPalette) blocks = [makeFromPalette(what.fromPalette)];
    else {
      blocks = this.detach(what.id);
      if (!blocks.length) return null;
      this.render();
    }
    const ghost = h("div", "blk-ghost");
    for (const b of blocks) ghost.append(this.renderBlock(b, false));
    document.body.append(ghost);
    const kind = DEFS[blocks[0].t].kind;
    return { blocks, ghost, kind, before, target: null };
  }

  // What is under the pointer: a value slot, a place in a list of blocks,
  // the palette (delete) or the canvas.
  findTarget(x, y, drag) {
    const hit = document.elementFromPoint(x, y);
    if (!hit) return null;
    if (this.palette.contains(hit)) return { kind: "trash" };
    if (!this.canvasWrap.contains(hit)) return null;
    const single = drag.blocks.length === 1;
    if (drag.kind === "value" && single) {
      const slot = hit.closest(".blk-slot");
      if (slot && !slot.querySelector(":scope > .blk")) return { kind: "slot", el: slot, parent: slot.dataset.parent, slot: slot.dataset.slot };
    }
    if (drag.kind !== "hat") {
      // a list of blocks: a mouth, or a loose stack that is not a value
      const zone = this.listZone(hit);
      if (zone) return { kind: "list", ...zone, ...this.insertIndex(zone.el, y) };
    }
    return { kind: "canvas" };
  }

  listZone(hit) {
    let el = hit;
    while (el && el !== this.canvas) {
      if (el.classList.contains("blk-mouth")) return { el, parent: el.dataset.parent, list: el.dataset.list };
      if (el.classList.contains("blk-stack")) {
        const i = Number(el.dataset.stack);
        const s = this.ws.stacks[i];
        if (s && DEFS[s.blocks[0].t].kind !== "hat" && !(s.blocks.length === 1 && DEFS[s.blocks[0].t].kind === "value")) return { el, stack: i };
        return null;
      }
      if (el.classList.contains("blk-slot")) return null; // inside a value: not a list place
      el = el.parentElement;
    }
    return null;
  }

  insertIndex(zoneEl, y) {
    const kids = [...zoneEl.children].filter((c) => c.classList.contains("blk"));
    let index = kids.length;
    for (let i = 0; i < kids.length; i++) {
      const r = kids[i].getBoundingClientRect();
      if (y < r.top + r.height / 2) { index = i; break; }
    }
    let lineY;
    const zr = zoneEl.getBoundingClientRect();
    if (!kids.length) lineY = zr.top + 4;
    else if (index < kids.length) lineY = kids[index].getBoundingClientRect().top;
    else lineY = kids[kids.length - 1].getBoundingClientRect().bottom;
    return { index, lineY, lineX: zr.left + (kids.length ? 0 : 6), lineW: Math.max(60, zr.width - 8) };
  }

  showTarget(t) {
    for (const s of document.querySelectorAll(".blk-slot.target")) s.classList.remove("target");
    this.marker.classList.add("hidden");
    this.palette.classList.toggle("trash", t?.kind === "trash");
    if (!t) return;
    if (t.kind === "slot") t.el.classList.add("target");
    if (t.kind === "list") {
      this.marker.classList.remove("hidden");
      this.marker.style.left = t.lineX + "px";
      this.marker.style.top = (t.lineY - 2) + "px";
      this.marker.style.width = t.lineW + "px";
    }
  }

  finishDrag(drag, gx, gy) {
    this.palette.classList.remove("trash");
    const t = drag.target;
    const c = this.canvas.getBoundingClientRect();
    const commit = () => {
      this.undoStack.push(drag.before);
      if (this.undoStack.length > 100) this.undoStack.shift();
      this.redoStack = [];
      this.changed();
    };
    if (!t) { // dropped outside: put it back
      this.ws = parseWorkspace(drag.before);
      this.render();
      return;
    }
    if (t.kind === "trash") { commit(); return; }
    if (t.kind === "slot") {
      const parent = this.findBlock(t.parent);
      if (parent && !parent.in[t.slot]) { parent.in[t.slot] = drag.blocks[0]; commit(); return; }
    }
    if (t.kind === "list") {
      let list = null;
      if (t.stack !== undefined) list = this.ws.stacks[t.stack]?.blocks;
      else list = this.findBlock(t.parent)?.st[t.list];
      if (list) { list.splice(t.index, 0, ...drag.blocks); commit(); return; }
    }
    this.dropLoose(drag.blocks, { x: Math.max(0, gx - c.left), y: Math.max(0, gy - c.top) });
    commit();
  }
}

root.BlockEditor = BlockEditor;

})(typeof window !== "undefined" ? window : globalThis);
