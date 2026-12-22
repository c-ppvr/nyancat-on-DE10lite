// SLM32 IDE: the page. It edits files (assembly, Lisp, blocks), calls the
// Lisp compiler, the assembler and the emulator (compiled to WebAssembly from
// tools/ide, tools/lispc, tools/asm and tools/emu) and draws what the machine
// holds. All the compiling and running is done in Rust; this file only sends
// requests (see tools/ide/src/lib.rs) and draws the answers. Blocks turn into
// Lisp text in blocks.js before they are sent.
"use strict";

// ===== WebAssembly =====

const wasm = {
  module: null,
  inst: null,
  async init() {
    let bytes;
    if (window.IDE_WASM_BASE64) {
      bytes = Uint8Array.from(atob(window.IDE_WASM_BASE64), (c) => c.charCodeAt(0));
    } else {
      const res = await fetch("ide.wasm");
      if (!res.ok) throw new Error(`cannot fetch ide.wasm (${res.status}); build it with tools/ide/build.sh`);
      bytes = await res.arrayBuffer();
    }
    this.module = await WebAssembly.compile(bytes);
    await this.instantiate();
  },
  async instantiate() {
    // The Rust side imports nothing it needs; give a stub for anything listed.
    const imports = {};
    for (const imp of WebAssembly.Module.imports(this.module)) {
      imports[imp.module] ??= {};
      imports[imp.module][imp.name] = () => { throw new Error(`wasm import ${imp.module}.${imp.name} called`); };
    }
    this.inst = await WebAssembly.instantiate(this.module, imports);
    this.inst.exports.ide_init();
  },
  get x() { return this.inst.exports; },
  // One JSON request -> one JSON answer. Throws WasmCrash after a Rust panic.
  call(req) {
    const bytes = new TextEncoder().encode(JSON.stringify(req));
    const x = this.x;
    try {
      const ptr = x.ide_alloc(bytes.length);
      new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
      x.ide_call(ptr, bytes.length);
      x.ide_free(ptr, bytes.length);
      const out = new Uint8Array(x.memory.buffer, x.ide_result_ptr(), x.ide_result_len());
      return JSON.parse(new TextDecoder().decode(out));
    } catch (e) {
      throw new WasmCrash(this.panicMessage() || String(e));
    }
  },
  frame(task, back) {
    const x = this.x;
    try {
      const ptr = x.ide_frame(task, back ? 1 : 0);
      if (!ptr) return null;
      return new Uint8ClampedArray(x.memory.buffer, ptr, 160 * 120 * 4);
    } catch (e) {
      throw new WasmCrash(this.panicMessage() || String(e));
    }
  },
  panicMessage() {
    try {
      const x = this.x;
      const len = x.ide_panic_len();
      if (!len) return "";
      return new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.ide_panic_ptr(), len));
    } catch { return ""; }
  },
};

class WasmCrash extends Error {}

// ===== small helpers =====

const $ = (id) => document.getElementById(id);
const hex = (v, w = 8) => (v === null || v === undefined) ? "-".repeat(w) : (v >>> 0).toString(16).padStart(w, "0");
const hex0x = (v, w = 8) => (v === null || v === undefined) ? "-" : "0x" + hex(v, w);
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
const parseNum = (s) => { s = s.trim().replace(/_/g, ""); const v = /^0x/i.test(s) ? parseInt(s, 16) : parseInt(s, 10); return Number.isNaN(v) ? null : v >>> 0; };

// The Lisp heap the IDE gives a Lisp program when "Lisp heap" is on: the
// last 16 KiB of main memory, the same as tools/lispc/tests/e2e.rs.
const HEAP = { hp: 0x14000, hl: 0x18000 };

// ===== options =====

const OPT_KEY = "slm32-ide-options-v1";
function loadOptions() {
  try {
    const o = JSON.parse(localStorage.getItem(OPT_KEY) || "{}");
    if (o.speed) $("speed").value = o.speed;
    if (typeof o.heap === "boolean") $("opt-heap").checked = o.heap;
    if (typeof o.min === "boolean") $("opt-min").checked = o.min;
    if (typeof o.preview === "boolean") $("opt-preview").checked = o.preview;
    if (o.debugW) document.documentElement.style.setProperty("--debug-w", o.debugW + "px");
  } catch { /* ignore */ }
}
function saveOptions() {
  // Only a width set with the resizer (inline), not the stylesheet default.
  const w = parseInt(document.documentElement.style.getPropertyValue("--debug-w"), 10);
  try {
    localStorage.setItem(OPT_KEY, JSON.stringify({
      speed: $("speed").value, heap: $("opt-heap").checked, min: $("opt-min").checked,
      preview: $("opt-preview").checked, debugW: w || undefined,
    }));
  } catch { /* full or blocked */ }
}

// ===== files =====

const STORE_KEY = "slm32-ide-files-v1";
const files = { list: [], active: 0 };
const langOf = (name) => /\.blocks$/i.test(name) ? "blocks" : /\.(lisp|scm)$/i.test(name) ? "lisp" : "asm";
const LANG_ICON = { asm: "≡", lisp: "λ", blocks: "▦" };
const langBadge = (lang) => { const s = el("span", "lang lang-" + lang, LANG_ICON[lang]); s.title = { asm: "Assembly", lisp: "Lisp", blocks: "Blocks" }[lang]; return s; };
const activeFile = () => files.list[files.active];

const EXAMPLES = [
  { file: "rainbow.blocks", note: "Blocks: moving color stripes on the screen" },
  { file: "counter.blocks", note: "Blocks: LEDs count, switches set the speed" },
  { file: "sum.blocks", note: "Blocks: a function, main returns 55" },
  { file: "sum.lisp", note: "Lisp: while loop, main returns 55" },
  { file: "lists.lisp", note: "Lisp: cons lists on the heap" },
  { file: "board.lisp", note: "Lisp: LEDs, HEX and switches" },
  { file: "stripes.lisp", note: "Lisp: drawing frames on the screen" },
  { file: "demo.asm", note: "Assembly: out, calls and the stack" },
];

function saveFiles() {
  try { localStorage.setItem(STORE_KEY, JSON.stringify({ list: files.list, active: files.active })); } catch { /* full or blocked */ }
}

async function exampleText(file) {
  if (window.IDE_EXAMPLES && file in window.IDE_EXAMPLES) return window.IDE_EXAMPLES[file];
  try {
    const res = await fetch("examples/" + file);
    if (res.ok) return await res.text();
  } catch { /* offline */ }
  return langOf(file) === "asm" ? `; examples/${file} was not found\n        pushi 1\n        out\n        halt\n`
    : langOf(file) === "lisp" ? `; examples/${file} was not found\n(define (main) 1)\n` : "";
}

async function loadFiles() {
  try {
    const saved = JSON.parse(localStorage.getItem(STORE_KEY) || "null");
    if (saved && saved.list && saved.list.length) {
      files.list = saved.list;
      files.active = Math.min(saved.active || 0, saved.list.length - 1);
      return;
    }
  } catch { /* ignore */ }
  files.list = [
    { name: "rainbow.blocks", text: await exampleText("rainbow.blocks") },
    { name: "demo.asm", text: await exampleText("demo.asm"), excluded: true },
  ];
  files.active = 0;
}

function uniqueName(name) {
  let n = name, i = 2;
  while (files.list.some((f) => f.name === n)) n = name.replace(/(\.[^.]*)?$/, `_${i++}$1`);
  return n;
}

// A new file is the one built: the others are left out (○), since two
// programs that each start at address 0 cannot be built together.
// Click ○ on a file to build several files as one program (for example a
// Lisp file and an .asm file with the labels its `extern`s name).
function addFile(name, text) {
  for (const f of files.list) f.excluded = true;
  files.list.push({ name: uniqueName(name), text });
  files.active = files.list.length - 1;
  saveFiles();
  renderFiles();
  showActiveFile();
}

function selectFile(i) {
  if (i === files.active) return;
  files.active = i;
  saveFiles();
  renderFiles();
  showActiveFile();
}

function renderFiles() {
  const box = $("file-list");
  box.replaceChildren();
  files.list.forEach((f, i) => {
    const d = el("div", "file" + (i === files.active ? " active" : "") + (f.excluded ? " excluded" : ""));
    d.title = "Files with ● are built together, in this order. Double-click to rename.";
    const inc = el("span", "inc", f.excluded ? "○" : "●");
    inc.title = f.excluded ? "Not built. Click to include this file." : "Built. Click to leave this file out.";
    inc.onclick = (ev) => { ev.stopPropagation(); f.excluded = !f.excluded; saveFiles(); renderFiles(); renderTitle(); };
    const x = el("span", "x", "×");
    x.title = "Close";
    x.onclick = (ev) => {
      ev.stopPropagation();
      if (!confirm(`Close ${f.name}? Its text is not kept.`)) return;
      files.list.splice(i, 1);
      if (!files.list.length) files.list.push({ name: "program.blocks", text: "" });
      files.active = Math.min(files.active, files.list.length - 1);
      saveFiles(); renderFiles(); showActiveFile();
    };
    d.append(inc, langBadge(langOf(f.name)), el("span", "fname", f.name), x);
    d.onclick = () => selectFile(i);
    d.ondblclick = () => {
      const name = prompt("File name (.blocks, .lisp or .asm)", f.name);
      if (name && name.trim() && name.trim() !== f.name) {
        f.name = uniqueName(name.trim());
        saveFiles(); renderFiles(); showActiveFile(); renderProblems();
      }
    };
    box.append(d);
  });
}

function renderExamples() {
  const box = $("example-list");
  box.replaceChildren();
  for (const ex of EXAMPLES) {
    const d = el("div", "file");
    d.title = ex.note + " — click to open a copy";
    d.append(langBadge(langOf(ex.file)), el("span", "fname", ex.file));
    d.onclick = async () => addFile(ex.file, await exampleText(ex.file));
    box.append(d);
  }
}

// ===== text editor =====

const code = $("code");
let blockEditor = null;

const LISP_KW = new Set(["define", "extern", "set!", "if", "while", "and", "or", "begin", "let", "let-word", "lambda"]);
const LISP_BUILTIN = new Set(["+", "-", "*", "/", "mod", "=", "<", "<=", ">", ">=", "eq?", "not", "null?",
  "logand", "logior", "logxor", "shl", "shr", "cons", "car", "cdr", "set-car!", "set-cdr!", "pair?", "fixnum?",
  "char?", "procedure?", "vector-ref", "vector-set!", "vector-length", "char->integer",
  "integer->char", "mem-ref", "mem-set!", "mem-set2!", "mem-hi", "mem-lo"]);

function highlightAsm(line) {
  let comment = "";
  const semi = line.indexOf(";");
  if (semi >= 0) { comment = line.slice(semi); line = line.slice(0, semi); }
  let out = "";
  let rest = line;
  // labels at the start: "name:"
  let m;
  while ((m = /^(\s*)([A-Za-z_][\w.]*)(:)/.exec(rest))) {
    out += esc(m[1]) + `<span class="hl-label">${esc(m[2])}</span>${m[3]}`;
    rest = rest.slice(m[0].length);
  }
  // directive or mnemonic
  if ((m = /^(\s*)(\.[A-Za-z]+|[A-Za-z_][\w.]*)/.exec(rest))) {
    const cls = m[2].startsWith(".") ? "hl-dir" : "hl-op";
    out += esc(m[1]) + `<span class="${cls}">${esc(m[2])}</span>`;
    rest = rest.slice(m[0].length);
  }
  out += esc(rest).replace(/(^|[\s,])(-?(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|\d+))\b/g, '$1<span class="hl-num">$2</span>');
  if (comment) out += `<span class="hl-comment">${esc(comment)}</span>`;
  return out;
}

// Only colors; the compiler decides what is valid.
function highlightLisp(line) {
  const re = /(#\\(?:space|newline|tab|[\x21-\x7e])|#t\b|#nil\b|#x[0-9a-fA-F]+)|(;.*$)|([()])|([A-Za-z0-9+\-*/<>=?!_.]+)|(\s+)|(.)/g;
  let out = "", m, afterDefine = false;
  while ((m = re.exec(line))) {
    const [t, konst, comment, paren, word] = m;
    if (konst) out += `<span class="hl-const">${esc(t)}</span>`;
    else if (comment) out += `<span class="hl-comment">${esc(t)}</span>`;
    else if (paren) out += `<span class="hl-paren">${t}</span>`;
    else if (word) {
      let cls = "";
      if (/^-?\d+$/.test(word)) cls = "hl-num";
      else if (afterDefine) { cls = "hl-def"; afterDefine = false; }
      else if (LISP_KW.has(word)) { cls = "hl-kw"; afterDefine = word === "define" || word === "extern"; }
      else if (LISP_BUILTIN.has(word)) cls = "hl-builtin";
      out += cls ? `<span class="${cls}">${esc(word)}</span>` : esc(word);
    } else out += esc(t);
  }
  return out;
}

function refreshEditor() {
  const f = activeFile();
  if (langOf(f.name) === "blocks" && blockEditor) return;
  const text = code.value;
  const lines = text.split("\n");
  const hl = langOf(f.name) === "lisp" ? highlightLisp : highlightAsm;
  const errLines = new Set(problems.filter((p) => p.file === f.name && p.line && !p.warn).map((p) => p.line));
  $("highlight").innerHTML = lines.map((l, i) => {
    const h = hl(l);
    return errLines.has(i + 1) ? `<span class="hl-err">${h || " "}</span>` : h;
  }).join("\n") + "\n";
  const g = $("gutter");
  if (g.childElementCount !== lines.length || errLines.size || g.dataset.errs) {
    g.replaceChildren(...lines.map((_, i) => el("div", errLines.has(i + 1) ? "err" : "", String(i + 1))));
    g.dataset.errs = errLines.size ? "1" : "";
  }
}

let saveTimer = 0;
const saveSoon = () => { clearTimeout(saveTimer); saveTimer = setTimeout(saveFiles, 400); };
code.addEventListener("input", () => {
  activeFile().text = code.value;
  refreshEditor();
  saveSoon();
});
code.addEventListener("keydown", (ev) => {
  if (ev.key === "Tab" && !ev.ctrlKey && !ev.metaKey) {
    ev.preventDefault();
    document.execCommand("insertText", false, langOf(activeFile().name) === "lisp" ? "  " : "        ");
  }
});

function renderTitle() {
  const f = activeFile();
  $("file-title").replaceChildren(langBadge(langOf(f.name)), el("span", "", f.name));
  if (f.excluded) {
    const nb = el("span", "not-built", "○ not built");
    nb.title = "Build & load builds only the files with ● in Files. Click ○ there to include this one.";
    $("file-title").append(nb);
  }
}

function showActiveFile() {
  const f = activeFile();
  const lang = langOf(f.name);
  renderTitle();
  const isBlocks = lang === "blocks";
  let blocksOk = isBlocks;
  if (isBlocks) {
    if (!blockEditor) {
      blockEditor = new BlockEditor($("blocks-host"), {
        onChange: (text) => { activeFile().text = text; saveSoon(); updatePreviewSoon(); },
        onSelect: (id) => selectPreview(id),
      });
    }
    try {
      blockEditor.load(f.text);
    } catch (e) {
      // Not JSON: show the text so it can be fixed by hand.
      blocksOk = false;
      blockWarnings = [{ text: `${f.name} is not a blocks file (${e.message}); showing it as text`, file: f.name, warn: true }];
    }
  }
  $("blocks-area").classList.toggle("hidden", !blocksOk);
  $("blocks-actions").classList.toggle("hidden", !blocksOk);
  $("editor").classList.toggle("hidden", blocksOk);
  if (blocksOk) {
    updatePreview();
  } else {
    if (!isBlocks) blockWarnings = [];
    code.value = f.text;
    refreshEditor();
    renderProblems();
  }
}

// ===== blocks: the Lisp preview =====

let lastGen = null;
let blockWarnings = [];
let previewTimer = 0;
const updatePreviewSoon = () => { clearTimeout(previewTimer); previewTimer = setTimeout(updatePreview, 120); };

function updatePreview() {
  if (!blockEditor || langOf(activeFile().name) !== "blocks") return;
  lastGen = BlocksCore.generate(blockEditor.ws);
  const f = activeFile();
  blockWarnings = lastGen.problems.map((p) => ({ text: `${f.name}: ${p.text}`, file: f.name, block: p.id, warn: true }));
  blockEditor.markProblems(lastGen.problems.map((p) => p.id).filter(Boolean));
  $("preview").classList.toggle("hidden", !$("opt-preview").checked);
  const errLines = new Set(problems.filter((p) => p.file === f.name && p.genLine).map((p) => p.genLine));
  const box = $("preview-code");
  box.replaceChildren(...lastGen.code.replace(/\n$/, "").split("\n").map((line, i) => {
    const d = el("div", "pl" + (errLines.has(i + 1) ? " err" : ""));
    d.innerHTML = highlightLisp(line) || " ";
    d.dataset.line = i + 1;
    const id = lastGen.lines[i];
    if (id) d.onclick = () => blockEditor.reveal(id);
    return d;
  }));
  selectPreview(blockEditor.selected);
  renderProblems();
}

function selectPreview(id) {
  const box = $("preview-code");
  for (const d of box.querySelectorAll(".pl.sel")) d.classList.remove("sel");
  const r = id && lastGen?.ranges[id];
  if (!r) return;
  for (let l = r[0]; l <= r[1]; l++) box.children[l - 1]?.classList.add("sel");
  box.children[r[0] - 1]?.scrollIntoView({ block: "nearest" });
}

// ===== problems, output, compiled assembly, history =====

let problems = [];      // from the last build
let generated = [];     // [{file, name, asm}] from the last build

function renderProblems() {
  const pane = $("pane-problems");
  pane.replaceChildren();
  const all = [...problems, ...blockWarnings];
  const errors = problems.length;
  $("problem-count").textContent = all.length ? `(${errors}${blockWarnings.length ? " + " + blockWarnings.length + " ⚠" : ""})` : "";
  if (!all.length) { pane.append(el("div", "muted", "No problems.")); return; }
  for (const p of all) {
    const d = el("div", "problem" + (p.warn ? " warn" : ""));
    const where = p.file ? `${p.file}${p.genLine ? ` (Lisp line ${p.genLine})` : p.line ? ":" + p.line : ""}` : "";
    if (p.multiline) {
      d.append(el("div", "", (p.warn ? "⚠ " : "") + (where || "error")));
      d.append(el("pre", "", p.text));
    } else {
      d.textContent = (p.warn ? "⚠ " : "") + p.text;
    }
    d.onclick = () => gotoProblem(p);
    pane.append(d);
  }
}

function gotoProblem(p) {
  if (p.asm) { showPane("generated"); renderGenerated(p.asm, p.line); return; }
  if (!p.file) return;
  const i = files.list.findIndex((f) => f.name === p.file);
  if (i < 0) return;
  selectFile(i);
  if (langOf(p.file) === "blocks" && blockEditor) {
    if (p.block) blockEditor.reveal(p.block);
    if (p.genLine) $("preview-code").children[p.genLine - 1]?.scrollIntoView({ block: "center" });
    return;
  }
  if (p.line) gotoLine(p.line, p.col);
}

function gotoLine(line, col) {
  const lines = code.value.split("\n");
  let pos = 0;
  for (let k = 0; k < Math.min(line - 1, lines.length); k++) pos += lines[k].length + 1;
  pos += Math.max(0, (col || 1) - 1);
  code.focus();
  code.setSelectionRange(pos, pos);
  const lineH = 19;
  const ed = $("editor");
  const y = (line - 1) * lineH;
  if (y < ed.scrollTop || y > ed.scrollTop + ed.clientHeight - 3 * lineH) ed.scrollTop = Math.max(0, y - ed.clientHeight / 3);
}

let outShown = 0;
function consoleLine(text, cls = "") {
  const pane = $("pane-console");
  pane.append(el("div", "console-line " + cls, text));
  while (pane.childElementCount > 3000) pane.firstChild.remove();
  pane.scrollTop = pane.scrollHeight;
}

// The compiler's output of the last build; `hitLine` marks an assembler error.
function renderGenerated(name, hitLine) {
  const pane = $("pane-generated");
  pane.replaceChildren();
  if (!generated.length) { pane.append(el("div", "muted", "Build a Lisp or blocks file to see what lispc makes of it.")); return; }
  for (const g of generated) {
    if (name && g.name !== name) continue;
    const note = g.trap_table ? `; ${g.name} — Lisp runtime: the trap table and rt.dispatch, put first in every Lisp build`
      : g.for_handlers ? `; ${g.name} — Lisp runtime: used by handlers.asm, added to every Lisp build`
      : g.runtime && String(g.name).startsWith("os/") ? `; ${g.name} — OS file, added because the program calls it`
      : g.runtime ? `; ${g.name} — Lisp runtime, added because the program calls it`
      : `; ${g.name} — lispc's output for ${g.file}`;
    pane.append(el("div", "muted", note));
    g.asm.split("\n").forEach((line, i) => {
      const d = el("div", "gen-line" + (hitLine === i + 1 ? " hit" : ""));
      d.innerHTML = `<span class="hl-paren">${String(i + 1).padStart(4)}  </span>` + (highlightAsm(line) || " ");
      pane.append(d);
      if (hitLine === i + 1) setTimeout(() => d.scrollIntoView({ block: "center" }), 0);
    });
  }
}

function showPane(name) {
  for (const b of document.querySelectorAll(".dtab")) b.classList.toggle("active", b.dataset.pane === name);
  for (const p of ["problems", "console", "generated", "history"]) $("pane-" + p).classList.toggle("hidden", p !== name);
  if (name === "history" && state) renderHistory(state);
}
for (const b of document.querySelectorAll(".dtab")) b.onclick = () => showPane(b.dataset.pane);

// ===== building =====

let program = null;          // { words, labels, name, lisp }
let listingRows = new Map(); // addr -> row element
let breakpoints = new Set();
let state = null;
let prevState = null;
let running = false;

function buildAndLoad() {
  stopRunning();
  const included = files.list.filter((f) => !f.excluded);
  if (!included.length) { setStatus("Nothing to build: every file is left out (○)", "stopped"); return; }
  // Blocks become Lisp text here; the compiler gets them as Lisp files.
  const gens = {};
  const sent = [];
  for (const f of included) {
    const lang = langOf(f.name);
    if (lang === "blocks") {
      try { gens[f.name] = BlocksCore.generate(f.text); } catch (e) {
        problems = [{ text: `${f.name} is not a blocks file: ${e.message}`, file: f.name }];
        renderProblems(); showPane("problems");
        return;
      }
      sent.push({ name: f.name, text: gens[f.name].code, lang: "lisp" });
    } else {
      sent.push({ name: f.name, text: f.text, lang: lang === "lisp" ? "lisp" : "asm" });
    }
  }
  const r = guarded(() => wasm.call({ cmd: "build", files: sent }));
  if (!r) return;
  if (r.error) { problems = [{ text: r.error }]; renderProblems(); showPane("problems"); return; }
  generated = r.generated || [];
  renderGenerated();
  if (!r.ok) {
    problems = r.diagnostics.map((d) => {
      const p = { text: d.text, file: d.file, line: d.line, col: d.col, multiline: d.text.includes("\n") };
      if (d.file && gens[d.file] && d.line) { // a blocks file: the line is in the Lisp made from it
        p.genLine = d.line;
        p.block = gens[d.file].lines[d.line - 1] || null;
        p.line = null;
      }
      if (d.file && generated.some((g) => g.name === d.file)) p.asm = d.file;
      return p;
    });
    renderProblems();
    refreshEditor();
    updatePreview();
    showPane("problems");
    const where = r.stage === "compile" ? "Compiling" : "Assembling";
    setStatus(`${where} failed: ${problems.length} problem(s)`, "stopped");
    const first = problems.find((p) => p.block);
    if (first && langOf(activeFile().name) === "blocks" && activeFile().name === first.file) blockEditor?.reveal(first.block);
    return;
  }
  problems = [];
  renderProblems();
  refreshEditor();
  updatePreview();
  program = { words: r.words, labels: r.labels, name: included.map((f) => f.name).join(" + "), lisp: !!r.lisp };
  loadProgram();
  if (activeFile().excluded) {
    consoleLine(`note: the open file ${activeFile().name} is not built (○); click ○ in Files to build it`, "sys");
    showPane("console");
  }
}

// The registers a Lisp program needs, set in place of the OS (docs/os.md
// 3a: HP, HL and ENV), and the heap when "Lisp heap" is on.
function lispRegs() {
  return $("opt-heap").checked ? { hp: HEAP.hp, hl: HEAP.hl, env: 0 } : { hp: 0, hl: 0, env: 0 };
}

function loadProgram() {
  if (!program) return;
  stopRunning();
  const req = { cmd: "load", words: program.words, labels: program.labels, min: $("opt-min").checked };
  if (program.lisp) req.regs = lispRegs();
  const r = guarded(() => wasm.call(req));
  if (!r) return;
  if (r.error) { setStatus(r.error, "stopped"); consoleLine(r.error, "err"); return; }
  renderListing(r.listing);
  // Keep the breakpoints that still point into the program.
  breakpoints = new Set([...breakpoints].filter((a) => listingRows.has(a)));
  sendBreakpoints();
  outShown = 0;
  $("pane-console").replaceChildren();
  const notes = [];
  if ($("opt-min").checked) notes.push("--min");
  if (program.lisp) notes.push($("opt-heap").checked ? `Lisp heap ${hex0x(HEAP.hp, 5)}–${hex0x(HEAP.hl, 5)}` : "no Lisp heap (HP = HL = 0)");
  consoleLine(`loaded ${program.name}: ${program.words.length} words${notes.length ? " (" + notes.join(", ") + ")" : ""}`, "sys");
  prevState = null;
  render(r.state, "loaded");
}

function renderListing(listing) {
  const box = $("listing");
  box.replaceChildren();
  listingRows = new Map();
  const frag = document.createDocumentFragment();
  for (const l of listing) {
    for (const name of l.labels) frag.append(el("div", "lrow label-row", name + ":"));
    const row = el("div", "lrow");
    const bp = el("span", "bp", "●");
    const addr = el("span", "addr", hex(l.addr, 4));
    bp.onclick = addr.onclick = () => toggleBreakpoint(l.addr);
    bp.title = addr.title = "Toggle breakpoint";
    row.append(bp, addr, el("span", "raw", hex(l.raw)), el("span", "text", l.text));
    if (breakpoints.has(l.addr)) row.classList.add("has-bp");
    listingRows.set(l.addr, row);
    frag.append(row);
  }
  box.append(frag);
}

function toggleBreakpoint(addr) {
  if (breakpoints.has(addr)) breakpoints.delete(addr); else breakpoints.add(addr);
  listingRows.get(addr)?.classList.toggle("has-bp", breakpoints.has(addr));
  sendBreakpoints();
}

function sendBreakpoints() {
  if (!state && !program) return;
  guarded(() => wasm.call({ cmd: "breakpoints", addrs: [...breakpoints] }));
}

function scrollListingTo(addr) {
  showGpane("listing");
  listingRows.get(addr)?.scrollIntoView({ block: "nearest" });
}

// ===== running =====

function setStatus(text, cls = "") {
  const s = $("status");
  s.textContent = text;
  s.className = "status " + cls;
}

function updateButtons() {
  const loaded = !!state;
  const stopped = !!(state && state.stopped);
  $("btn-run").textContent = running ? "❚❚ Pause" : "▶ Run";
  $("btn-run").disabled = !loaded || (stopped && !running);
  for (const id of ["btn-step", "btn-over", "btn-out"]) $(id).disabled = !loaded || stopped || running;
  $("btn-reset").disabled = !program;
}

function stopRunning() { running = false; updateButtons(); }

// Runs until a pause other than "budget": a breakpoint, `until`, or a stop.
function runLoop(until, chunk) {
  if (!state || state.stopped) return;
  running = true;
  updateButtons();
  const tick = () => {
    if (!running) { render(state, "paused"); return; }
    const r = guarded(() => wasm.call({ cmd: "run", max: chunk ?? Number($("speed").value), until: until ?? null }));
    if (!r) return;
    if (r.error) { stopRunning(); setStatus(r.error, "stopped"); return; }
    if (r.pause === "budget") {
      render(r.state, "running");
      requestAnimationFrame(tick);
    } else {
      running = false;
      render(r.state, r.pause);
    }
  };
  tick();
}

function step() {
  if (!state || state.stopped || running) return;
  const r = guarded(() => wasm.call({ cmd: "run", max: 1, until: null }));
  if (r && !r.error) render(r.state, r.pause === "budget" ? "step" : r.pause);
}

function stepOver() {
  if (!state || state.stopped || running) return;
  if (!state.at_call) { step(); return; }
  const fp = regValue(state, "fp");
  runLoop({ pc: state.pc + 4, fp }, 1000000);
}

function stepOut() {
  if (!state || state.stopped || running) return;
  const f = state.frames[0];
  if (!f || f.return_pc === null || f.saved_fp === null) {
    consoleLine("step out: no frame (FP = 0), so there is nothing to return to", "sys");
    return;
  }
  runLoop({ pc: f.return_pc, fp: f.saved_fp }, 1000000);
}

// Calls `f`; after a Rust panic, shows it and starts a new instance.
function guarded(f) {
  try {
    return f();
  } catch (e) {
    if (!(e instanceof WasmCrash)) throw e;
    running = false;
    state = null;
    showCrash(e.message);
    wasm.instantiate().then(() => { setStatus("The WebAssembly side crashed; press Build or Reset to load again.", "stopped"); updateButtons(); });
    return null;
  }
}

function showCrash(msg) {
  let box = $("crash");
  if (!box) { box = el("div"); box.id = "crash"; document.body.append(box); box.onclick = () => box.remove(); }
  box.textContent = "Rust panicked (a bug in tools/lispc, tools/asm, tools/emu or tools/ide; please report it with the program):\n\n" + msg + "\n\n(click to close)";
  consoleLine("panic: " + msg, "err");
}

// ===== drawing the state =====

const regValue = (st, name) => st.regs.find((r) => r.name === name)?.value ?? null;

// What a stop means, in words: a Lisp program's result, or a trap.
function stopMessage(st) {
  const s = st.stopped;
  if (s.kind === "halt" && st.status.in_trap) {
    const where = program?.lisp ? "no handler set: halted in rt.trap.halt" : "halted in the trap table: there is no OS";
    let msg = `trap ${st.cause_name ?? "?"} at ${hex0x(regValue(st, "epc"), 4)} (${where})`;
    if (st.cause_name === "heap_full" && program?.lisp && !$("opt-heap").checked) msg += " — turn on \"Lisp heap\" in Options";
    else if (st.cause_name === "heap_full") msg += " — the heap is full";
    else if (st.cause_name === "unimpl" && st.min) msg += " — an [opt] instruction on the minimal CPU (--min)";
    return { text: msg, cls: "err" };
  }
  if (s.kind === "halt" && program?.lisp) return { text: `main returned ${st.top ? st.top.desc : "(nothing)"}`, cls: "ok" };
  return { text: `${s.message} at ${hex0x(s.pc)}`, cls: s.kind === "halt" ? "sys" : "err" };
}

function render(st, why) {
  prevState = state;
  state = st;
  updateButtons();

  const where = `PC ${hex0x(st.pc, 4)}${st.pc_label ? " (" + st.pc_label + ")" : ""}`;
  const counts = `steps ${st.steps.toLocaleString()} · frames ${st.frames_shown}`;
  if (st.stopped) {
    const m = stopMessage(st);
    setStatus(`${m.text} · ${counts}`, m.cls === "ok" ? "done" : "stopped");
  } else if (why === "running") {
    setStatus(`running… ${where} · ${counts}`, "running");
  } else {
    const label = { breakpoint: "breakpoint", reached: "returned", step: "stepped", loaded: "ready", paused: "paused", stopped: "stopped" }[why] || why;
    setStatus(`${label} · ${where} · next: ${st.next ?? "?"} · ${counts}`, "paused");
  }
  // `out` lines first: the program printed them before it stopped
  renderOut(st);
  if (st.stopped && (!prevState || !prevState.stopped)) {
    const m = stopMessage(st);
    consoleLine(m.text, m.cls);
    showPane("console");
  }

  // listing
  if (prevState) listingRows.get(prevState.pc)?.classList.remove("pc");
  const row = listingRows.get(st.pc);
  if (row) { row.classList.add("pc"); if (why !== "running" || $("speed").value <= 2000) row.scrollIntoView({ block: "nearest" }); }

  renderRegs(st);
  renderFrames(st);
  renderStack(st);
  if (!$("pane-history").classList.contains("hidden")) renderHistory(st);
  renderScreen(st);
  renderBoard(st);
  if (!$("gpane-memory").classList.contains("hidden")) renderMemory();
}

function renderRegs(st) {
  const box = $("regs");
  box.replaceChildren();
  const add = (name, value, changed) => {
    const r = el("div", "reg");
    r.append(el("span", "name", name));
    r.append(el("span", "val" + (value === null ? " unset" : "") + (changed ? " changed" : ""), value === null ? "unset" : hex0x(value)));
    box.append(r);
  };
  add("pc", st.pc, false);
  for (const r of st.regs) {
    const before = prevState ? regValue(prevState, r.name) : r.value;
    add(r.name, r.value, before !== r.value);
  }
  box.append(el("div", "reg-extra",
    `IE ${st.status.ie ? 1 : 0} · in_trap ${st.status.in_trap ? 1 : 0}` +
    (st.cause_name ? ` · cause ${st.cause_name}` : "") +
    ` · vblank in ${(84000 - st.vblank_counter).toLocaleString()} steps · interrupts ${st.interrupts}` +
    (st.min ? " · --min" : "")));
}

function renderFrames(st) {
  const box = $("frames");
  box.replaceChildren();
  if (!st.frames.length) { box.append(el("div", "empty", "no frame (FP = 0)")); return; }
  st.frames.forEach((f, i) => {
    const d = el("div", "frame");
    d.innerHTML = `#${i} <span class="fn">${esc(f.function ?? "?")}</span> fp=${hex0x(f.fp, 5)} argc=${f.argc ?? "?"}` +
      ` <span class="muted">→ returns to ${esc(f.return_label ?? hex0x(f.return_pc, 4))}</span>`;
    d.title = "Show in listing";
    d.onclick = () => scrollListingTo(i === 0 ? st.pc : st.frames[i - 1].return_pc);
    box.append(d);
  });
}

function valueCell(w, cls = "d") {
  const d = el("span", cls, w.desc ?? (w.value === null ? "(not written)" : ""));
  if (w.desc && /^(cons|object|closure) @/.test(w.desc)) {
    d.classList.add("ptr");
    d.title = "Inspect";
    d.onclick = () => inspect(w.value);
  }
  return d;
}

function renderStack(st) {
  const box = $("stack");
  box.replaceChildren();
  const sp = regValue(st, "sp");
  const top = el("div", "word sp-mark");
  top.append(el("span", "a", hex(sp, 5)), el("span", "n", "← SP"));
  box.append(top);
  if (!st.stack.length) { box.append(el("div", "empty", "(empty)")); return; }
  for (const w of st.stack) {
    const r = el("div", "word");
    r.append(el("span", "a", hex(w.addr, 5)), el("span", "", hex(w.value)), valueCell(w), el("span", "n", w.note ?? ""));
    box.append(r);
  }
  if (st.stack_cut) box.append(el("div", "empty", "… (more below)"));
}

function renderOut(st) {
  const fresh = st.out_total - outShown;
  if (fresh > 0) {
    const items = st.out.slice(Math.max(0, st.out.length - fresh));
    if (fresh > items.length) consoleLine(`(${fresh - items.length} older out lines skipped)`, "sys");
    for (const o of items) consoleLine(`out ${hex0x(o.value)}   ${o.desc}`);
    outShown = st.out_total;
  }
  $("out-count").textContent = st.out_total ? `(${st.out_total})` : "";
}

function renderHistory(st) {
  const pane = $("pane-history");
  pane.replaceChildren(...st.history.map((h) =>
    el("div", "hist-line" + (h.interrupt ? " int" : ""), `${hex(h.pc, 4)}  ${hex(h.raw)}  ${h.text}`)));
  pane.scrollTop = pane.scrollHeight;
}

const screenCtx = $("screen").getContext("2d");
const screenImage = screenCtx.createImageData(160, 120);
function renderScreen(st) {
  const sel = $("fb-select").value;
  const task = sel === "display" ? st.io.display_task : Number(sel[0]);
  const back = sel !== "display" && sel[1] === "b";
  const px = guarded(() => wasm.frame(task, back));
  if (!px) return;
  screenImage.data.set(px);
  screenCtx.putImageData(screenImage, 0, 0);
  $("screen-info").textContent = `task ${task} ${back ? "back" : "front"} · ${st.frames_shown} swaps`;
  $("screen-info").title = `display task ${st.io.display_task}, current task ${st.io.current_task}`;
}

// ===== board =====

const SEGMENTS = { // bit: polygon (in a 30 × 50 box)
  0: "6,2 24,2 21,6 9,6", 1: "25,3 28,6 27,23 23,21 24,7", 2: "27,27 28,44 25,47 23,43 23,29",
  3: "6,48 24,48 21,44 9,44", 4: "3,27 7,29 7,43 5,47 2,44", 5: "2,6 5,3 7,7 7,21 3,23", 6: "6,25 9,22 21,22 24,25 21,28 9,28",
};
function buildBoard() {
  const hexes = $("hexes");
  for (let i = 0; i < 6; i++) {
    const c = el("div", "cell");
    c.innerHTML = `<svg class="seg7" viewBox="0 0 32 50">${Object.entries(SEGMENTS).map(([b, p]) => `<polygon data-b="${b}" points="${p}"/>`).join("")}<circle data-b="7" cx="30" cy="47" r="2"/></svg>`;
    c.append(el("div", "idx", "HEX" + i));
    hexes.append(c);
  }
  const leds = $("leds"), sws = $("switches");
  for (let i = 0; i < 10; i++) {
    const lc = el("div", "cell"); lc.append(el("div", "led"), el("div", "idx", String(i))); leds.append(lc);
    const sc = el("div", "cell"); const sw = el("div", "sw"); sw.title = `SW${i}`;
    sw.onclick = () => setSwitch(i);
    sc.append(sw, el("div", "idx", "SW" + i)); sws.append(sc);
  }
  renderBoard(null);
}

function renderBoard(st) {
  const io = st ? st.io : { hex: [0, 0, 0, 0, 0, 0].map(() => 0xFF), led: 0, switch: 0 };
  [...$("hexes").children].forEach((c, i) => {
    const v = io.hex[i];
    for (const s of c.querySelectorAll("[data-b]")) {
      const lit = ((v >> Number(s.dataset.b)) & 1) === 0; // 0 is lit (docs/interfaces.md)
      s.setAttribute("fill", lit ? "#ff3b30" : "#2e1a1a");
    }
  });
  [...$("leds").children].forEach((c, i) => c.firstChild.classList.toggle("on", ((io.led >> i) & 1) === 1));
  [...$("switches").children].forEach((c, i) => c.firstChild.classList.toggle("on", ((io.switch >> i) & 1) === 1));
}

function setSwitch(i) {
  if (!state) return;
  const v = state.io.switch ^ (1 << i);
  const r = guarded(() => wasm.call({ cmd: "switch", value: v }));
  if (r && !r.error) { state.io.switch = r.switch; renderBoard(state); }
}

// ===== debug tabs =====

function showGpane(name) {
  // In the wide layout the listing is always shown, next to the other pane.
  if (name === "listing" && isWide()) name = "state";
  for (const b of document.querySelectorAll(".gtab")) b.classList.toggle("active", b.dataset.pane === name);
  for (const p of ["listing", "state", "memory"]) $("gpane-" + p).classList.toggle("hidden", p !== name);
  if (name === "memory") renderMemory();
}
const isWide = () => $("debug-panel").clientWidth >= 760;
for (const b of document.querySelectorAll(".gtab")) b.onclick = () => showGpane(b.dataset.pane);
new ResizeObserver(() => {
  if (isWide() && !$("gpane-listing").classList.contains("hidden")) showGpane("state");
}).observe($("debug-panel"));

// Dragging the left edge of the debug panel.
$("resizer").addEventListener("pointerdown", (ev) => {
  ev.preventDefault();
  const r = $("resizer");
  r.classList.add("active");
  r.setPointerCapture(ev.pointerId);
  const move = (e) => {
    const w = Math.min(Math.max(320, window.innerWidth - e.clientX), window.innerWidth - 600);
    document.documentElement.style.setProperty("--debug-w", w + "px");
  };
  const up = () => {
    r.classList.remove("active");
    r.removeEventListener("pointermove", move);
    r.removeEventListener("pointerup", up);
    saveOptions();
  };
  r.addEventListener("pointermove", move);
  r.addEventListener("pointerup", up);
});

// ===== memory and inspector =====

let memAddr = 0;
const MEM_ROWS = 16;
function renderMemory() {
  if (!state) return;
  const r = guarded(() => wasm.call({ cmd: "mem", addr: memAddr, count: MEM_ROWS * 4 }));
  if (!r || r.error) return;
  const box = $("memory");
  box.replaceChildren();
  const sp = regValue(state, "sp");
  for (let row = 0; row < MEM_ROWS; row++) {
    const d = el("div", "mrow");
    const ws = r.words.slice(row * 4, row * 4 + 4);
    d.append(el("span", "a", hex(ws[0].addr, 5)));
    for (const w of ws) {
      const text = w.value !== null ? hex(w.value) : (w.region === "main" ? "········" : w.region);
      const v = el("span", "v" + (w.value === null ? " unset" : ""), text);
      v.title = `${hex0x(w.addr)}  ${w.desc ?? (w.region === "main" ? "not written" : w.region + " (not readable here)")}`;
      if (w.addr === state.pc) v.classList.add("pc");
      if (w.addr === sp) v.classList.add("sp");
      if (w.desc && /^(cons|object|closure) @/.test(w.desc)) { v.classList.add("ptr"); v.onclick = () => inspect(w.value); }
      d.append(v);
    }
    box.append(d);
  }
}

function memGoto(addr) {
  if (addr === null) return;
  memAddr = addr & ~3;
  $("mem-addr").value = hex0x(memAddr, 4);
  showGpane("memory");
}
$("mem-go").onclick = () => memGoto(parseNum($("mem-addr").value));
$("mem-addr").onkeydown = (ev) => { if (ev.key === "Enter") memGoto(parseNum($("mem-addr").value)); };
$("mem-sp").onclick = () => state && memGoto(Math.max(0, regValue(state, "sp") - 4 * 4 * (MEM_ROWS - 2)));
$("mem-heap").onclick = () => memGoto(HEAP.hp);
$("mem-prev").onclick = () => memGoto(Math.max(0, memAddr - MEM_ROWS * 16));
$("mem-next").onclick = () => memGoto(memAddr + MEM_ROWS * 16);

function inspect(word) {
  const r = guarded(() => wasm.call({ cmd: "inspect", word }));
  if (!r || r.error) return;
  const box = $("inspector");
  box.classList.remove("muted");
  box.replaceChildren();
  showGpane("state");
  $("inspect-box").scrollIntoView({ block: "nearest" });
  const head = el("div", "", `${r.kind} at ${hex0x(r.addr, 5)}`);
  head.style.color = "var(--accent)";
  box.append(head);
  if (r.error) { box.append(el("div", "empty", r.error)); return; }
  for (const f of r.fields ?? []) {
    const d = el("div", "ifield");
    d.append(el("span", "a", f.name), el("span", "", hex(f.value)), valueCell(f));
    box.append(d);
  }
  const mem = el("button", "", "Show in memory");
  mem.onclick = () => memGoto(r.addr);
  box.append(mem);
}

// ===== toolbar, files, keys =====

$("btn-build").onclick = buildAndLoad;
$("btn-reset").onclick = loadProgram;
$("btn-run").onclick = () => { if (running) stopRunning(); else runLoop(null); };
$("btn-step").onclick = step;
$("btn-over").onclick = stepOver;
$("btn-out").onclick = stepOut;
$("opt-min").onchange = () => { saveOptions(); if (program) loadProgram(); };
$("opt-heap").onchange = () => { saveOptions(); if (program?.lisp) loadProgram(); };
$("speed").onchange = saveOptions;
$("opt-preview").onchange = () => { saveOptions(); $("preview").classList.toggle("hidden", !$("opt-preview").checked); };
$("fb-select").onchange = () => state && renderScreen(state);

$("btn-new").onclick = (ev) => { ev.stopPropagation(); $("new-menu").classList.toggle("hidden"); };
document.addEventListener("pointerdown", (ev) => { if (!ev.target.closest("#new-menu, #btn-new")) $("new-menu").classList.add("hidden"); });
for (const b of document.querySelectorAll("#new-menu [data-new]")) {
  b.onclick = () => {
    $("new-menu").classList.add("hidden");
    const lang = b.dataset.new;
    if (lang === "blocks") addFile("program.blocks", "");
    else if (lang === "lisp") addFile("program.lisp", "(define (main)\n  0)\n");
    else addFile("untitled.asm", "");
  };
}
$("btn-open").onclick = () => $("file-open").click();
$("file-open").onchange = async (ev) => {
  for (const f of ev.target.files) addFile(f.name, await f.text());
  ev.target.value = "";
};
$("btn-save").onclick = () => {
  const f = activeFile();
  const a = el("a");
  a.href = URL.createObjectURL(new Blob([f.text], { type: langOf(f.name) === "blocks" ? "application/json" : "text/plain" }));
  a.download = f.name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
};
$("btn-load-hex").onclick = () => $("file-hex").click();
$("file-hex").onchange = async (ev) => {
  const f = ev.target.files[0];
  ev.target.value = "";
  if (!f) return;
  const words = [];
  for (const raw of (await f.text()).split("\n")) {
    const line = raw.split("//")[0].trim();
    if (!line) continue;
    if (!/^[0-9a-fA-F]{1,8}$/.test(line)) { consoleLine(`${f.name}: not a hex word: ${line}`, "err"); showPane("console"); return; }
    words.push(parseInt(line, 16) >>> 0);
  }
  program = { words, labels: {}, name: f.name, lisp: false };
  loadProgram();
};

$("btn-undo").onclick = () => blockEditor?.undo();
$("btn-redo").onclick = () => blockEditor?.redo();
$("btn-cleanup").onclick = () => blockEditor?.cleanUp();
$("btn-to-lisp").onclick = () => {
  const f = activeFile();
  if (!blockEditor || langOf(f.name) !== "blocks") return;
  const gen = BlocksCore.generate(blockEditor.ws);
  const text = gen.code.replace(/^;;.*\n/, `;; Made from ${f.name}. From here on, edit this text; the blocks do not change with it.\n`);
  addFile(f.name.replace(/\.blocks$/i, "") + ".lisp", text);
};

document.addEventListener("keydown", (ev) => {
  const mod = ev.ctrlKey || ev.metaKey;
  if (mod && ev.key === "Enter") { ev.preventDefault(); buildAndLoad(); }
  else if (mod && ev.key.toLowerCase() === "s") { ev.preventDefault(); saveFiles(); $("btn-save").click(); }
  else if (ev.key === "F5") { ev.preventDefault(); $("btn-run").click(); }
  else if (ev.key === "F10") { ev.preventDefault(); stepOver(); }
  else if (ev.key === "F11" && ev.shiftKey) { ev.preventDefault(); stepOut(); }
  else if (ev.key === "F11") { ev.preventDefault(); step(); }
});

// ===== start =====

(async function start() {
  loadOptions();
  buildBoard();
  renderExamples();
  await loadFiles();
  renderFiles();
  showActiveFile();
  renderProblems();
  updateButtons();
  try {
    await wasm.init();
    const rt = wasm.call({ cmd: "runtime" });
    if (rt && !rt.error) {
      BlocksCore.setRuntime(rt.funcs);
      blockEditor?.renderPalette();
      blockEditor?.updateDatalists();
      updatePreview();
    }
    setStatus("Ready. Ctrl+Enter builds and loads.", "");
  } catch (e) {
    setStatus(String(e.message || e), "stopped");
    consoleLine(String(e.message || e) + "\nServe this folder over http (see tools/ide/README.md); browsers do not load .wasm from file://.", "err");
    showPane("console");
  }
})();
