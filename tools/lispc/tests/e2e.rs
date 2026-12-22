//! 端到端：Lisp 原始碼經過 lispc（parse → HIR → MIR → LIR → emit），
//! 接在 `tools/lispc/rt/handlers.asm`（trap 向量表）後面用 `asm::assemble` 組譯，
//! 放進模擬器從位址 0 跑到 `halt`，再讀 operand stack 頂端的值。
//! 答案照 docs/lispc/ 和 docs/slm32-v0.2.4.toml 手算，沒有拿 lispc 的輸出當答案。

use emu::machine::Machine;
use emu::run::{Step, step};
use isa::Sysreg;

/// SP 的 reset 值（docs/slm32-v0.2.4.toml「Reset」）。
const STACK_BASE: u32 = 0x0001_0000;
/// trap 向量表和 `rt.dispatch`。Lisp 程式一律把它放在組譯輸入的最前面（負責人 12/21 決定），
/// lispc 的輸出接在它後面，`lisp.start` 就是 lispc 輸出的開頭。
const RT_HANDLERS: &str = include_str!("../rt/handlers.asm");
/// handlers.asm 的 `rt.trap.halt` 查的七段碼表。組譯時放在最後面，不能緊接在 handlers.asm 後面
/// （reset 跳到 `lisp.start`，會跑進表裡）。
const RT_HEX7SEG: &str = include_str!("../rt/hex7seg.asm");
/// 最多跑幾步；超過就當成沒有停下來。
const MAX_STEPS: u32 = 100_000;

/// 沒有掛 handler 時 trap 停下來的地方：handlers.asm 的 `rt.trap.halt` 那一段。
/// 它先寫七段才 `halt`，所以 PC 落在 `rt.trap.halt` 和下一段 `rt.set_trap_handler` 之間。
/// handlers.asm 永遠在位址 0 開始，後面接什麼都不影響它，所以只組譯它和 hex7seg.asm 來找。
fn is_trap_halt(pc: u32) -> bool {
    let a = asm::assemble(&[
        ("handlers.asm".to_string(), RT_HANDLERS.to_string()),
        ("hex7seg.asm".to_string(), RT_HEX7SEG.to_string()),
    ])
    .unwrap_or_else(|_| panic!("handlers.asm does not assemble"));
    (a.labels["rt.trap.halt"][0].1..a.labels["rt.set_trap_handler"][0].1).contains(&pc)
}

/// Lisp 原始碼 → 組合語言。任何一步報錯都讓測試失敗。
fn compile(src: &str) -> String {
    let (ast, errs) = lispc::frontend::parse(src);
    assert!(errs.is_empty(), "parse errors: {errs:?}");
    let tops: Vec<_> = ast.expect("no AST").into_iter().map(|(t, _)| t).collect();
    let (hir, diags) = lispc::backend::lower_to_hir(&tops);
    assert!(diags.is_empty(), "HIR errors: {diags:?}");
    let mir = lispc::backend::lower_to_mir(hir);
    let entry = mir
        .funcs
        .iter()
        .position(|f| f.name == "main")
        .expect("no main");
    let lir = lispc::backend::lower_to_lir(mir).expect("LIR error");
    // 程式名照組譯時的檔名 e2e.s，label 是 `e2e.start`、`e2e.fnN` 這類。
    lispc::codegen::emit("e2e", &lir, entry)
}

/// 組合語言 → 機器碼 → 在模擬器上跑到 halt，回傳 stack 頂端的值。
fn run(asm_src: &str) -> u32 {
    run_with(asm_src, None)
}

/// 給要配置記憶體（closure、cons）的測試用的 heap：主記憶體最後 16 KiB（0x14000–0x18000）。
/// os.md 3a 的 `HP = HL = 0` 會讓第一次配置就 HEAP_FULL，所以這些測試另外設。
/// 不放 SDRAM：模擬器的 SDRAM 現在不能寫（`WriteSdram`）。stack 從 0x10000 往上長，
/// 測試的程式很小，碰不到 0x14000。
const HEAP: (u32, u32) = (0x0001_4000, 0x0001_8000);

/// 同 `run`；`heap` 是 `Some((HP, HL))` 時用它代替 0。
fn run_with(asm_src: &str, heap: Option<(u32, u32)>) -> u32 {
    run_machine(asm_src, heap).0
}

/// 同 `run_with`，另外回傳停下來時的機器，給要看暫存器、記憶體的測試用。
fn run_machine(asm_src: &str, heap: Option<(u32, u32)>) -> (u32, Machine) {
    run_machine_preload(asm_src, heap, &[])
}

/// 同 `run_machine`，開機前先把 `preload` 的每個 `(位址, 字)` 寫進記憶體（給 `let-word` 的測試用）。
fn run_machine_preload(
    asm_src: &str,
    heap: Option<(u32, u32)>,
    preload: &[(u32, u32)],
) -> (u32, Machine) {
    run_machine_setup(asm_src, heap, |m| preload_words(m, preload))
}

/// 同 `run_machine`，開機前先對機器做 `setup`（例如設 `SW` 的值）。
fn run_machine_setup(
    asm_src: &str,
    heap: Option<(u32, u32)>,
    setup: impl FnOnce(&mut Machine),
) -> (u32, Machine) {
    let mut m = run_to_halt_setup(asm_src, heap, setup);
    // 沒有掛 handler 的 trap 停在 handlers.asm 的 `rt.trap.halt`。正常結束的 halt 在 e2e.start 裡。
    if is_trap_halt(m.pc) {
        panic!(
            "trapped: pc={:#x} CAUSE={:?} EPC={:?}\n{asm_src}",
            m.pc,
            m.reg.read(Sysreg::Cause),
            m.reg.read(Sysreg::Epc)
        );
    }
    let sp = m.reg.read(Sysreg::Sp).expect("SP unset");
    // init 的回傳值丟掉了，stack 上只剩 main 的回傳值。
    assert_eq!(
        sp,
        STACK_BASE + 4,
        "stack should hold exactly main's result\n{asm_src}"
    );
    let top = m.mem.peek_u32(sp - 4).expect("cannot read stack top");
    (top, m)
}

/// 跑到預期的 trap：要停在 handlers.asm 的 `rt.trap.halt`，回傳 `CAUSE`。
fn run_expect_trap(asm_src: &str) -> u32 {
    let mut m = run_to_halt(asm_src, None);
    assert!(
        is_trap_halt(m.pc),
        "expected a trap, but halted at pc={:#x}\n{asm_src}",
        m.pc
    );
    m.reg.read(Sysreg::Cause).expect("CAUSE unset")
}

/// handlers.asm 接 `asm_src` 組譯、開機、跑到 `halt`，不管停在哪裡都回傳機器。
/// 沒停或模擬器出錯就讓測試失敗。
fn run_to_halt(asm_src: &str, heap: Option<(u32, u32)>) -> Machine {
    run_to_halt_preload(asm_src, heap, &[])
}

/// 同 `run_to_halt`，程式放好之後、開始跑之前先寫入 `preload`。
fn run_to_halt_preload(asm_src: &str, heap: Option<(u32, u32)>, preload: &[(u32, u32)]) -> Machine {
    run_to_halt_setup(asm_src, heap, |m| preload_words(m, preload))
}

/// 把每個 `(位址, 字)` 寫進記憶體。
fn preload_words(m: &mut Machine, preload: &[(u32, u32)]) {
    for &(addr, word) in preload {
        m.mem.write_u32(addr, word).expect("cannot preload word");
    }
}

/// 同 `run_to_halt`，程式放好之後、開始跑之前先對機器做 `setup`。
fn run_to_halt_setup(
    asm_src: &str,
    heap: Option<(u32, u32)>,
    setup: impl FnOnce(&mut Machine),
) -> Machine {
    let assembled = asm::assemble(&[
        ("handlers.asm".to_string(), RT_HANDLERS.to_string()),
        ("e2e.s".to_string(), asm_src.to_string()),
        ("hex7seg.asm".to_string(), RT_HEX7SEG.to_string()),
    ])
    .unwrap_or_else(|_| panic!("assemble failed:\n{asm_src}"));
    let program: Vec<u32> = assembled
        .hex
        .lines()
        .map(|l| l.split("//").next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(|l| u32::from_str_radix(l, 16).expect("bad hex line"))
        .collect();

    let mut m = Machine::new();
    m.mem.write_words(0, &program).expect("program too big");
    setup(&mut m);

    // 代替 OS 開機（docs/os.md 3a）：HP、HL 設成 0，ENV 設成 0（NIL）。
    // GB 照 3a 由程式自己設，harness 不設。
    for r in [Sysreg::Hp, Sysreg::Hl, Sysreg::Env] {
        m.reg.write(r, 0);
    }
    if let Some((hp, hl)) = heap {
        m.reg.write(Sysreg::Hp, hp);
        m.reg.write(Sysreg::Hl, hl);
    }

    for _ in 0..MAX_STEPS {
        let result = step(
            &mut m,
            &mut None::<std::io::Sink>,
            &mut None,
            false,
            &mut 0,
            &mut |_, _| {},
        );
        match result {
            Ok(Step::Continue) => {}
            Ok(Step::Halt) => return m,
            Ok(_) => panic!("stopped without halt at pc={:#x}\n{asm_src}", m.pc),
            Err(e) => panic!("emulator error at pc={:#x}: {e}\n{asm_src}", m.pc),
        }
    }
    panic!("no halt in {MAX_STEPS} steps\n{asm_src}");
}

fn eval(src: &str) -> u32 {
    run(&compile(src))
}

/// 有 heap 的 `eval`。
fn eval_heap(src: &str) -> u32 {
    run_with(&compile(src), Some(HEAP))
}

/// Lisp 原始碼加上手寫的組合語言函式（給 `extern` 呼叫），一起組譯。
/// 手寫的部分接在 lispc 輸出的後面。
fn eval_with_asm(src: &str, extra_asm: &str) -> u32 {
    run(&format!("{}\n{extra_asm}", compile(src)))
}

/// `(sub a b)` = a - b。`ldarg 0` 是第一個參數（`call` 最後 push 的）。
const ASM_SUB: &str = "t.sub:\n        ldarg 0\n        ldarg 1\n        fxsub\n        ret\n";
/// `(seven)` = 7，沒有參數。
const ASM_SEVEN: &str = "t.seven:\n        pushi 7\n        ret\n";

/// FIXNUM：tag 000，值放在 bit 31–3。
fn fix(n: i32) -> u32 {
    (n << 3) as u32
}

/// SPECIAL：tag 110，`#nil` 是 0，`#t` 是 1。
const NIL: u32 = 0b110;
const TRUE: u32 = (1 << 3) | 0b110;
/// SPECIAL `unbound`（`fields.special` 的 2）：全域區一開始每格的值（codegen.md，12/20）。
const UNBOUND: u32 = (2 << 3) | 0b110;

/// CHAR：tag 100，字元碼放在 bit 31–3。
fn chr(c: char) -> u32 {
    ((c as u32) << 3) | 0b100
}

// ---- 現在會過的 ----

#[test]
fn return_int() {
    assert_eq!(eval("(define (main) 42)"), fix(42));
}

#[test]
fn return_nil() {
    assert_eq!(eval("(define (main) #nil)"), NIL);
}

#[test]
fn return_true() {
    assert_eq!(eval("(define (main) #t)"), TRUE);
}

#[test]
fn add_constants() {
    assert_eq!(eval("(define (main) (+ 1 2))"), fix(3));
}

#[test]
fn sub_to_negative() {
    assert_eq!(eval("(define (main) (- 3 10))"), fix(-7));
}

#[test]
fn nested_arith() {
    assert_eq!(eval("(define (main) (+ (- 10 3) 5))"), fix(12));
}

#[test]
fn add_three_left_to_right() {
    assert_eq!(eval("(define (main) (+ 1 2 3))"), fix(6));
}

#[test]
fn int_16_bit_edges() {
    assert_eq!(eval("(define (main) (+ 32767 -32768))"), fix(-1));
}

#[test]
fn main_is_not_first_function() {
    assert_eq!(eval("(define (f) 1)\n(define (main) 2)"), fix(2));
}

// `<` 的結果是 #t 或 #nil（docs/lispc/codegen.md「內建運算」），
// 所以條件是算出來的值，不是常數。條件存進 slot 之後要再讀出來給 brnil。

#[test]
fn if_computed_true_takes_then() {
    assert_eq!(eval("(define (main) (if (< 1 2) 10 20))"), fix(10));
}

#[test]
fn if_computed_false_takes_else() {
    assert_eq!(eval("(define (main) (if (< 2 1) 10 20))"), fix(20));
}

/// `if` 不在最後一步：結果用 join block 的參數接，再拿去加。
/// 這個函式有 3 個 slot，條件沒 push 的話 brnil 會 pop 到還是 NIL 的最後一個 slot，
/// 一定走 else，得 21。
#[test]
fn if_value_used_by_add() {
    assert_eq!(eval("(define (main) (+ 1 (if (< 1 2) 10 20)))"), fix(11));
}

// 呼叫不在最後一步（MIR 的 `Inst::Call`）。在最後一步的是 `TailCall`，LIR 還沒有，
// 所以這裡的呼叫都包在別的運算裡，例如 `(+ 0 (f ...))`。
// `call` 規定最後 push 的是第 0 個參數（codegen.md「函式呼叫」）。

/// 參數順序：`a` 要是 10、`b` 要是 3。順序反了會得 -7。
#[test]
fn call_args_in_order() {
    assert_eq!(
        eval("(define (f a b) (- a b))\n(define (main) (+ 0 (f 10 3)))"),
        fix(7)
    );
}

/// 沒有參數的呼叫：`call e2e.fnN, 0`。
#[test]
fn call_no_args() {
    assert_eq!(
        eval("(define (one) 1)\n(define (main) (+ (one) 1))"),
        fix(2)
    );
}

/// 兩次呼叫：第一次的結果存在 slot 裡，要跨過第二次呼叫還在。
/// 7 - (1 - 5) = 7 - (-4) = 11。
#[test]
fn call_twice_first_result_kept() {
    assert_eq!(
        eval("(define (f a b) (- a b))\n(define (main) (- (f 10 3) (f 1 5)))"),
        fix(11)
    );
}

/// 呼叫的結果當另一個呼叫的參數：f(f(10, 3), 2) = f(7, 2) = 5。
#[test]
fn call_result_as_arg() {
    assert_eq!(
        eval("(define (f a b) (- a b))\n(define (main) (+ 0 (f (f 10 3) 2)))"),
        fix(5)
    );
}

/// 被呼叫的函式定義在後面，而且自己有 slot（`enter`）、讀兩次參數：5 + 5 + 1 = 11。
#[test]
fn call_function_defined_later() {
    assert_eq!(
        eval("(define (main) (+ 1 (g 5)))\n(define (g x) (+ x x))"),
        fix(11)
    );
}

/// 呼叫的結果當 `if` 的條件：f(1, 2) = -1 < 0，走 then。
#[test]
fn call_in_if_condition() {
    assert_eq!(
        eval("(define (f a b) (- a b))\n(define (main) (if (< (f 1 2) 0) 10 20))"),
        fix(10)
    );
}

/// 呼叫自己（`Callee::SelfFn`，emit 用目前函式的 label）。
/// 遞迴呼叫在 `+` 裡，不是最後一步。sum(4) = 4 + 3 + 2 + 1 + 0 = 10。
/// 每一層的 `n` 要在下一層回來之後還是對的。
#[test]
fn call_self_recursive() {
    assert_eq!(
        eval(
            "(define (sum n) (if (< n 1) 0 (+ n (sum (- n 1)))))\n\
             (define (main) (+ 0 (sum 4)))"
        ),
        fix(10)
    );
}

// ---- extern（MIR 的 `Callee::Extern`，emit 成 `call <label>, argc`）----
// 呼叫都包在 `+` 裡，避開還沒寫的 TailCall。

/// 參數順序：組合語言的 `ldarg 0` 要拿到 10。順序反了得 -7。
#[test]
fn extern_call_args_in_order() {
    assert_eq!(
        eval_with_asm(
            "(extern (sub a b) t.sub)\n(define (main) (+ 0 (sub 10 3)))",
            ASM_SUB
        ),
        fix(7)
    );
}

/// 沒有參數的 extern：`call t.seven, 0`。
#[test]
fn extern_call_no_args() {
    assert_eq!(
        eval_with_asm(
            "(extern (seven) t.seven)\n(define (main) (+ 1 (seven)))",
            ASM_SEVEN
        ),
        fix(8)
    );
}

/// 兩個 extern：`externs` 的編號要對到各自的 label。7 - (10 - 3) = 0；
/// 編號對調的話會呼叫錯的 label，參數個數也不合。
#[test]
fn extern_two_labels() {
    assert_eq!(
        eval_with_asm(
            "(extern (sub a b) t.sub)\n(extern (seven) t.seven)\n\
             (define (main) (- (seven) (sub 10 3)))",
            &format!("{ASM_SUB}{ASM_SEVEN}")
        ),
        fix(0)
    );
}

// ---- rt.make_vector（tools/lispc/rt/make_vector.asm，docs/lispc/codegen.md「cons 和 vector」）----
// 照文件，要用的程式自己把它一起組譯：這裡接在 lispc 輸出的後面，再給 heap。

/// `tools/lispc/rt/make_vector.asm` 的內容。
const RT_MAKE_VECTOR: &str = include_str!("../rt/make_vector.asm");
const EXTERN_MAKE_VECTOR: &str = "(extern (make-vector n x) rt.make_vector)\n";

/// 宣告 `make-vector`、接上 rt，在有 heap 的機器上跑。
fn eval_rt(body: &str) -> u32 {
    let src = format!("{EXTERN_MAKE_VECTOR}{body}");
    run_with(&format!("{}\n{RT_MAKE_VECTOR}", compile(&src)), Some(HEAP))
}

/// 長度是 `n`。
#[test]
fn rt_make_vector_length() {
    assert_eq!(
        eval_rt("(define (main) (vector-length (make-vector 5 7)))"),
        fix(5)
    );
}

/// 頭尾兩格都填成 `x`：迴圈從 `n − 1` 填到 0，兩端最容易差一格。
#[test]
fn rt_make_vector_fills_first_and_last() {
    assert_eq!(
        eval_rt("(define (main) (vector-ref (make-vector 5 7) 0))"),
        fix(7)
    );
    assert_eq!(
        eval_rt("(define (main) (vector-ref (make-vector 5 7) 4))"),
        fix(7)
    );
}

/// 每一格都是 `x`：7 + 7 + 7 = 21。
#[test]
fn rt_make_vector_fills_every_slot() {
    assert_eq!(
        eval_rt(
            "(define (main) (let ((v (make-vector 3 7)))\n\
               (+ (vector-ref v 0) (vector-ref v 1) (vector-ref v 2))))"
        ),
        fix(21)
    );
}

/// `n` 是 0：配一個空的 vector，第一圈就結束。
#[test]
fn rt_make_vector_empty() {
    assert_eq!(
        eval_rt("(define (main) (vector-length (make-vector 0 7)))"),
        fix(0)
    );
}

/// `x` 是 `#nil`：沒有「省略 `x`」的寫法，要填 `#nil` 就自己寫。
#[test]
fn rt_make_vector_nil() {
    assert_eq!(
        eval_rt("(define (main) (vector-ref (make-vector 2 #nil) 1))"),
        NIL
    );
}

/// 全域變數的初始值配 vector，`main` 改一格再讀回來：9 + 長度 3 = 12。
#[test]
fn rt_make_vector_global() {
    assert_eq!(
        eval_rt(
            "(define v (make-vector 3 #nil))\n\
             (define (main) (begin (vector-set! v 1 9) (+ (vector-ref v 1) (vector-length v))))"
        ),
        fix(12)
    );
}

/// `x` 本身是配出來的：每一格指到同一個 pair，讀回它的 car。
#[test]
fn rt_make_vector_of_pairs() {
    assert_eq!(
        eval_rt("(define (main) (car (vector-ref (make-vector 2 (cons 4 5)) 1)))"),
        fix(4)
    );
}

/// `n` 不是 FIXNUM：`allocv` 觸發 TYPE_ERROR（cause 1），停在 `rt.trap.halt`。
#[test]
fn rt_make_vector_not_fixnum_traps() {
    let src = format!("{EXTERN_MAKE_VECTOR}(define (main) (make-vector #nil 0))");
    let mut m = run_to_halt(&format!("{}\n{RT_MAKE_VECTOR}", compile(&src)), Some(HEAP));
    assert!(
        is_trap_halt(m.pc),
        "expected a trap, halted at pc={:#x}",
        m.pc
    );
    assert_eq!(m.reg.read(Sysreg::Cause).expect("CAUSE unset"), 1);
}

// ---- rt 的 math.asm、io.asm、fb.asm（tools/lispc/rt/README.md）----
// 每個測試照文件的用法：用 `extern` 宣告，把 rt 檔接在 lispc 輸出的後面一起組譯。
// 呼叫的結果先放進 `let` 的變數再回傳，因為 LIR 還沒有最後一步的呼叫（見上面「呼叫不在最後一步」）。
// harness 檢查跑完時 stack 上剛好只剩 main 的回傳值，所以 rt 的函式多留或少留一個值都會失敗。
// 答案照 docs/slm32-v0.2.4.toml、docs/interfaces.md 手算。

const RT_MATH: &str = include_str!("../rt/math.asm");
const RT_IO: &str = include_str!("../rt/io.asm");
const RT_FB: &str = include_str!("../rt/fb.asm");

/// `rt` 檔裡每一行 `;!` 的 `extern`，讓測試的程式不用自己抄。
fn rt_externs(rt: &str) -> String {
    rt.lines()
        .filter_map(|l| l.trim_start().strip_prefix(";!"))
        .map(|d| format!("{}\n", d.trim()))
        .collect()
}

/// `(define (main) (let ((r <expr>)) r))` 接上 `rt` 檔組譯，開機前做 `setup`，跑完回傳 r 和機器。
fn rt_run(rt: &str, expr: &str, setup: impl FnOnce(&mut Machine)) -> (u32, Machine) {
    let src = format!("{}(define (main) (let ((r {expr})) r))", rt_externs(rt));
    run_machine_setup(&format!("{}\n{rt}", compile(&src)), None, setup)
}

/// 同 `rt_run`，只要回傳值。
fn rt_eval(rt: &str, expr: &str) -> u32 {
    rt_run(rt, expr, |_| {}).0
}

/// 同 `rt_eval`，但預期觸發 trap，回傳 `CAUSE`。
fn rt_trap(rt: &str, expr: &str) -> u32 {
    let src = format!("{}(define (main) (let ((r {expr})) r))", rt_externs(rt));
    run_expect_trap(&format!("{}\n{rt}", compile(&src)))
}

/// 每個 rt 檔的 `;!` 都讀得出來，數量和這裡測的函式一樣，漏寫 `;!` 時會發現。
#[test]
fn rt_decl_lines() {
    assert_eq!(rt_externs(RT_MATH).lines().count(), 10);
    assert_eq!(rt_externs(RT_IO).lines().count(), 5);
    assert_eq!(rt_externs(RT_FB).lines().count(), 2);
}

/// `abs`：正數不變、負數變號、0 不變。
#[test]
fn rt_abs() {
    assert_eq!(rt_eval(RT_MATH, "(abs 5)"), fix(5));
    assert_eq!(rt_eval(RT_MATH, "(abs -5)"), fix(5));
    assert_eq!(rt_eval(RT_MATH, "(abs 0)"), fix(0));
    assert_eq!(rt_eval(RT_MATH, "(abs 268435455)"), fix(268435455));
}

/// 最小的 FIXNUM 變號後放不下：`fxneg` 觸發 OVERFLOW（cause 2）。
#[test]
fn rt_abs_min_fixnum_overflows() {
    assert_eq!(rt_trap(RT_MATH, "(abs -268435456)"), 2);
}

/// `min`、`max`：兩種順序都要對，負數也要對（比的是有號的值）。
#[test]
fn rt_min_max() {
    assert_eq!(rt_eval(RT_MATH, "(min 3 7)"), fix(3));
    assert_eq!(rt_eval(RT_MATH, "(min 7 3)"), fix(3));
    assert_eq!(rt_eval(RT_MATH, "(min -2 1)"), fix(-2));
    assert_eq!(rt_eval(RT_MATH, "(max 3 7)"), fix(7));
    assert_eq!(rt_eval(RT_MATH, "(max 7 3)"), fix(7));
    assert_eq!(rt_eval(RT_MATH, "(max -2 1)"), fix(1));
    assert_eq!(rt_eval(RT_MATH, "(max 4 4)"), fix(4));
}

/// 參數不是 FIXNUM：`fxle` 觸發 TYPE_ERROR（cause 1）。
#[test]
fn rt_min_not_fixnum_traps() {
    assert_eq!(rt_trap(RT_MATH, "(min #nil 1)"), 1);
}

/// `clamp`：小於下限、大於上限、在中間、剛好在兩端。
#[test]
fn rt_clamp() {
    assert_eq!(rt_eval(RT_MATH, "(clamp -3 0 10)"), fix(0));
    assert_eq!(rt_eval(RT_MATH, "(clamp 12 0 10)"), fix(10));
    assert_eq!(rt_eval(RT_MATH, "(clamp 5 0 10)"), fix(5));
    assert_eq!(rt_eval(RT_MATH, "(clamp 0 0 10)"), fix(0));
    assert_eq!(rt_eval(RT_MATH, "(clamp 10 0 10)"), fix(10));
}

/// `signum`：三種情況各一個。
#[test]
fn rt_signum() {
    assert_eq!(rt_eval(RT_MATH, "(signum -9)"), fix(-1));
    assert_eq!(rt_eval(RT_MATH, "(signum 0)"), fix(0));
    assert_eq!(rt_eval(RT_MATH, "(signum 9)"), fix(1));
}

/// `zero?`、`even?`、`odd?`：回傳 `#t`、`#nil`；負的奇數也要算奇數。
#[test]
fn rt_predicates() {
    assert_eq!(rt_eval(RT_MATH, "(zero? 0)"), TRUE);
    assert_eq!(rt_eval(RT_MATH, "(zero? 1)"), NIL);
    assert_eq!(rt_eval(RT_MATH, "(even? 4)"), TRUE);
    assert_eq!(rt_eval(RT_MATH, "(even? 7)"), NIL);
    assert_eq!(rt_eval(RT_MATH, "(even? 0)"), TRUE);
    assert_eq!(rt_eval(RT_MATH, "(odd? 7)"), TRUE);
    assert_eq!(rt_eval(RT_MATH, "(odd? -3)"), TRUE);
    assert_eq!(rt_eval(RT_MATH, "(odd? -4)"), NIL);
}

/// `even?` 先 `fixraw`，不是 FIXNUM 時觸發 TYPE_ERROR，不會拿 tag 的位元亂算。
#[test]
fn rt_even_not_fixnum_traps() {
    assert_eq!(rt_trap(RT_MATH, "(even? #\\A)"), 1);
}

/// `isqrt`：完全平方數、前後各差一、0、1，和最大的 FIXNUM
/// （16383² = 268402689 ≤ 268435455 < 16384² = 268435456）。
#[test]
fn rt_isqrt() {
    assert_eq!(rt_eval(RT_MATH, "(isqrt 0)"), fix(0));
    assert_eq!(rt_eval(RT_MATH, "(isqrt 1)"), fix(1));
    assert_eq!(rt_eval(RT_MATH, "(isqrt 15)"), fix(3));
    assert_eq!(rt_eval(RT_MATH, "(isqrt 16)"), fix(4));
    assert_eq!(rt_eval(RT_MATH, "(isqrt 17)"), fix(4));
    assert_eq!(rt_eval(RT_MATH, "(isqrt 1000000)"), fix(1000));
    assert_eq!(rt_eval(RT_MATH, "(isqrt 268435455)"), fix(16383));
}

/// 負數：故意對 `#nil` 做 `fixraw`，觸發 TYPE_ERROR。
#[test]
fn rt_isqrt_negative_traps() {
    assert_eq!(rt_trap(RT_MATH, "(isqrt -1)"), 1);
}

/// `xorshift`：u = 1 時
/// u ^= u<<13 → 0x2001；u ^= u>>9 → 0x2011；u ^= u<<6 → 0x82451 = 533585。
/// 再一步是 76616083。s = -1（u 是 29 個 1）時：0x1FFF → 0x1FF0 → 0x7E3F0 = 517104。
/// 最小的 FIXNUM（u = 2^28）算出來 u ≥ 2^28，變回負數 -234356736。
/// 這些數另外用 Python 在無號的 u 上照同一組式子算過，沒有用 tag 的寫法。
#[test]
fn rt_xorshift() {
    assert_eq!(rt_eval(RT_MATH, "(xorshift 1)"), fix(533585));
    assert_eq!(rt_eval(RT_MATH, "(xorshift 533585)"), fix(76616083));
    assert_eq!(rt_eval(RT_MATH, "(xorshift -1)"), fix(517104));
    assert_eq!(rt_eval(RT_MATH, "(xorshift -268435456)"), fix(-234356736));
}

/// 種子是 0 時永遠是 0（文件寫明種子不要用 0）。
#[test]
fn rt_xorshift_zero_stays_zero() {
    assert_eq!(rt_eval(RT_MATH, "(xorshift 0)"), fix(0));
}

/// `read-sw`：模擬器的 `SW` 設成 0x2A5，讀回 677。
#[test]
fn rt_read_sw() {
    let (r, _) = rt_run(RT_IO, "(read-sw)", |m| m.mem.io.switch = 0x2A5);
    assert_eq!(r, fix(0x2A5));
}

/// `key1-down?`：模擬器的 `KEY` 一律讀到 0b11（沒有按），所以是 `#nil`。
/// 按下的情況模擬器現在給不出來，沒有測。
#[test]
fn rt_key1_not_down() {
    assert_eq!(rt_eval(RT_IO, "(key1-down?)"), NIL);
}

/// 還沒請求時記號不在；`swap-request!` 回傳 `#nil`，之後記號在。
/// 程式很短，跑不到模擬器的下一次 vblank（84,000 步），記號不會被清掉。
#[test]
fn rt_swap_request() {
    assert_eq!(rt_eval(RT_IO, "(swap-pending?)"), NIL);
    assert_eq!(rt_eval(RT_IO, "(swap-request!)"), NIL);
    assert_eq!(
        rt_eval(RT_IO, "(begin (swap-request!) (swap-pending?))"),
        TRUE
    );
}

/// `debug-out` 回傳原本的值，stack 也沒有多留（harness 檢查）。印出來的字沒有測。
#[test]
fn rt_debug_out_returns_value() {
    assert_eq!(rt_eval(RT_IO, "(debug-out 42)"), fix(42));
}

/// `fb-addr`：0x0010_0000 + 4 × (y × 20 + w)。
/// (0, 0) → 0x100000；(1, 2) → 0x100000 + 88；(119, 19) → 0x100000 + 4 × 2399 = 0x10257C。
#[test]
fn rt_fb_addr() {
    assert_eq!(rt_eval(RT_FB, "(fb-addr 0 0)"), fix(0x0010_0000));
    assert_eq!(rt_eval(RT_FB, "(fb-addr 1 2)"), fix(0x0010_0058));
    assert_eq!(rt_eval(RT_FB, "(fb-addr 119 19)"), fix(0x0010_257C));
}

/// `fb-fill`：目前 task（0）的背面 2,400 個字都是 0x1234_5678，回傳 `#nil`。
#[test]
fn rt_fb_fill() {
    let (r, m) = rt_run(RT_FB, "(fb-fill #x1234 #x5678)", |_| {});
    assert_eq!(r, NIL);
    let (_, back) = m.mem.framebuffer.calculate_side_index(0);
    let start = back as usize * 2400;
    let words = &m.mem.framebuffer.buffer[start..start + 2400];
    assert!(
        words.iter().all(|&w| w == 0x1234_5678),
        "{:x?}",
        &words[..4]
    );
}

/// `fb-addr` 的結果可以直接給 `mem-set2!`：先填滿 0，再寫第 3 行第 4 個字。
#[test]
fn rt_fb_addr_with_mem_set2() {
    let (_, m) = rt_run(
        RT_FB,
        "(begin (fb-fill 0 0) (mem-set2! (fb-addr 3 4) #xABCD #x0001))",
        |_| {},
    );
    let (_, back) = m.mem.framebuffer.calculate_side_index(0);
    let start = back as usize * 2400;
    let words = &m.mem.framebuffer.buffer[start..start + 2400];
    assert_eq!(words[3 * 20 + 4], 0xABCD_0001);
    assert_eq!(words[3 * 20 + 3], 0);
    assert_eq!(words[3 * 20 + 5], 0);
}

// ---- 寫變數（MIR 的 WriteVar、WriteGlobal）----

/// `set!` 參數：emit 成 `starg 0`。1 改成 5 再加 1 得 6。
#[test]
fn set_arg() {
    assert_eq!(
        eval("(define (f a) (set! a 5) (+ a 1))\n(define (main) (+ 0 (f 1)))"),
        fix(6)
    );
}

/// `set!` `let` 變數：emit 成 `stlocal`。
#[test]
fn set_let_variable() {
    assert_eq!(
        eval("(define (main) (let ((a 1)) (set! a 10) (- a 3)))"),
        fix(7)
    );
}

/// `set!` 全域變數：`stglobal`、`ldglobal`。起始程式要先設 `GB`（harness 不設）。
#[test]
fn set_global() {
    assert_eq!(
        eval("(define x 1)\n(define (main) (set! x 5) (+ x 1))"),
        fix(6)
    );
}

/// 全域變數還沒設定時是 `unbound`：`y` 的初始值呼叫 `f`，`f` 讀的 `x` 定義在 `y` 下面，
/// 這時還沒設定（codegen.md：函式讀到下面的全域變數不報錯，執行時讀到 `unbound`）。
/// `ldglobal` 不檢查，所以不會 trap；`main` 回傳 `y` 原樣的值。
#[test]
fn global_unset_reads_unbound() {
    assert_eq!(
        eval("(define (f) x)\n(define y (f))\n(define x 1)\n(define (main) y)"),
        UNBOUND
    );
}

/// 讀 slot 0 的全域變數時它還沒設定：`x` 是第一個（slot 0），它的初始值呼叫 `f` 讀 `x` 自己。
/// `GB` 指到格數那一格的話，slot 0 讀到的是格數，不是 `unbound`。
#[test]
fn global_slot0_unset_reads_unbound() {
    assert_eq!(
        eval("(define (f) x)\n(define x (f))\n(define (main) x)"),
        UNBOUND
    );
}

/// 全域區前面一格是格數（interop.md「全域區放哪裡、多大」）：`[GB − 4]` = N，raw 的整數。
/// 3 個全域變數，跑完之後讀 `GB − 4`。
#[test]
fn global_count_word_before_gb() {
    let (_, mut m) = run_machine(
        &compile("(define a 1)\n(define b 2)\n(define c 3)\n(define (main) (+ a (+ b c)))"),
        None,
    );
    let gb = m.reg.read(Sysreg::Gb).expect("GB unset");
    assert_eq!(m.mem.peek_u32(gb - 4).expect("cannot read GB - 4"), 3);
}

// ---- 起始程式和 trap 進入點表 ----

/// 位址 0 是 reset，之後是 trap 進入點表，第 n 格在 4n（os.md 第 7 題）。進入點表由 handlers.asm
/// 提供，lispc 的輸出接在它後面（負責人 12/21 決定），起始程式不能再輸出自己的 `jmp`、`.org 516`。
/// `(+ 1 #nil)` 觸發 TYPE_ERROR（CAUSE 1），第 1 格跳到 `rt.dispatch`，沒有人掛 handler，
/// 停在 `rt.trap.halt`。進入點表被佔掉或位址錯開的話，trap 會跑進別的指令，不會停在那裡。
#[test]
fn trap_lands_in_entry_table() {
    assert_eq!(run_expect_trap(&compile("(define (main) (+ 1 #nil))")), 1);
}

// ---- closure（MIR 的 MakeClosure、`Var::Cap`、`Callee::Closure`）----
// `makeclosure` 要配置記憶體，所以用 `eval_heap`。呼叫都包在 `+` 裡。
// 呼叫 closure：先由右到左 push 參數，最後 push closure，`callc argc`（codegen.md「函式呼叫」）。

/// 不抓變數的 lambda：`pushnil`、`makeclosure`，再 `callc 2`。順序反了得 -7。
#[test]
fn closure_no_capture_call() {
    assert_eq!(
        eval_heap("(define (main) (let ((f (lambda (a b) (- a b)))) (+ 0 (f 10 3))))"),
        fix(7)
    );
}

/// 最外層的函式當成值：做成不抓變數的 closure 再呼叫。
#[test]
fn top_function_as_value() {
    assert_eq!(
        eval_heap(
            "(define (sub a b) (- a b))\n\
             (define (main) (let ((f sub)) (+ 0 (f 10 3))))"
        ),
        fix(7)
    );
}

/// 抓一個變數：`makeenv 1`、`makeclosure`；lambda 裡用 `ldenv 0` 讀 `k`。10 - 3 = 7。
#[test]
fn closure_one_capture() {
    assert_eq!(
        eval_heap("(define (main) (let ((k 10)) (let ((f (lambda (x) (- k x)))) (+ 0 (f 3)))))"),
        fix(7)
    );
}

/// 抓兩個變數：environment 的第 i 格要是第 i 個 capture。對調的話得 -7。
#[test]
fn closure_two_captures_in_order() {
    assert_eq!(
        eval_heap("(define (main) (let ((a 10) (b 3)) (let ((f (lambda () (- a b)))) (+ 0 (f)))))"),
        fix(7)
    );
}

/// closure 當參數傳給別的函式，在那邊呼叫：callee 的 `ENV` 是 closure 的 environment，
/// 不是呼叫者的。1 + 5 = 6，再加 0。
#[test]
fn closure_passed_and_called() {
    assert_eq!(
        eval_heap(
            "(define (app f x) (+ 0 (f x)))\n\
             (define (main) (let ((k 5)) (+ 0 (app (lambda (x) (+ x k)) 1))))"
        ),
        fix(6)
    );
}

/// 函式回傳 closure（make-adder），呼叫者再呼叫它：`((make-adder 10) 3)` = 13。
/// 抓的 `n` 是參數，函式回來之後 environment 裡的值還在。
#[test]
fn closure_returned_from_function() {
    assert_eq!(
        eval_heap(
            "(define (make-adder n) (lambda (x) (+ x n)))\n\
             (define (main) (+ 0 ((make-adder 10) 3)))"
        ),
        fix(13)
    );
}

/// 全域變數放 closure：`ldglobal` 拿到 closure 再 `callc`。
#[test]
fn global_holding_closure_call() {
    assert_eq!(
        eval_heap("(define g (lambda (x) (+ x 1)))\n(define (main) (+ 0 (g 2)))"),
        fix(3)
    );
}

// ---- cons、car、cdr（emit 的 prim）----

/// `(car (cdr (cons 1 (cons 2 #nil))))` = 2。
#[test]
fn cons_car_cdr() {
    assert_eq!(
        eval_heap("(define (main) (car (cdr (cons 1 (cons 2 #nil)))))"),
        fix(2)
    );
}

/// cons 的參數順序：`car` 拿第一個。順序反了得 2。
#[test]
fn cons_car_is_first() {
    assert_eq!(eval_heap("(define (main) (car (cons 1 2)))"), fix(1));
}

/// `set-car!`（`rplaca`）之後 `car` 讀到新的值。
#[test]
fn set_car() {
    assert_eq!(
        eval_heap("(define (main) (let ((p (cons 1 2))) (set-car! p 9) (car p)))"),
        fix(9)
    );
}

/// `set-cdr!`（`rplacd`）之後 `cdr` 讀到新的值。
#[test]
fn set_cdr() {
    assert_eq!(
        eval_heap("(define (main) (let ((p (cons 1 2))) (set-cdr! p 9) (cdr p)))"),
        fix(9)
    );
}

// ---- 原本 ignore、lispc 寫到之後拿掉的 ----

#[test]
fn let_variable() {
    assert_eq!(eval("(define (main) (let ((a 10)) (- a 3)))"), fix(7));
}

#[test]
fn if_picks_branch() {
    assert_eq!(eval("(define (main) (if #nil 1 2))"), fix(2));
}

#[test]
fn global_set_by_init() {
    assert_eq!(eval("(define x 5)\n(define (main) (+ x 1))"), fix(6));
}

// ---- 16 位元以外的整數（pushi 是 S16，放不下的走常數池 load_abs）----

#[test]
fn int_outside_16_bits() {
    assert_eq!(eval("(define (main) (+ 100000 1))"), fix(100001));
}

/// 負的大整數：常數池放的是 tag 過的字 −100000 << 3，sign 要留著。
#[test]
fn int_outside_16_bits_negative() {
    assert_eq!(eval("(define (main) (+ -100000 1))"), fix(-99999));
}

/// S16 的邊界外面一格：32768 和 −32769 都放不進 pushi。
/// 邊界裡面的 32767、−32768 走 pushi，見 `int_16_bit_edges`。
#[test]
fn int_just_outside_s16() {
    assert_eq!(eval("(define (main) (- 32768 -32769))"), fix(65537));
}

/// FIXNUM 29 位元的兩端：268435455 << 3 和 −268435456 << 3 剛好是 i32 的兩端附近。
#[test]
fn int_fixnum_extremes() {
    assert_eq!(eval("(define (main) (- 268435455 1))"), fix(268435454));
    assert_eq!(eval("(define (main) (+ -268435456 1))"), fix(-268435455));
}

/// 同一個大整數用兩次：值要對，常數池裡也只放一格。
#[test]
fn int_pool_same_value_once() {
    let src = "(define (main) (+ 100000 100000))";
    assert_eq!(eval(src), fix(200000));
    let asm = compile(src);
    assert_eq!(
        asm.matches(&format!(".word {}", 100000 << 3)).count(),
        1,
        "{asm}"
    );
}

/// 全域變數的初始值是大整數：在 init 裡讀常數池，再寫進全域區。
#[test]
fn int_pool_in_global_init() {
    assert_eq!(
        eval("(define x 100000)\n(define (main) (+ x 1))"),
        fix(100001)
    );
}

// ---- 字元常數（codegen.md「常數」：`pushi 碼`、`settag char`）----
// 答案是 CHAR 的 tagged 值 `(碼 << 3) | 0b100`。language.md 只允許 ASCII 33–126
// 和三個名稱（9、10、32），所以都放得進 `pushi`。

#[test]
fn return_char() {
    assert_eq!(eval("(define (main) #\\A)"), chr('A'));
}

#[test]
fn char_visible_range_ends() {
    // visible-char 的兩端：`!`（33）、`~`（126）。
    assert_eq!(eval("(define (main) #\\!)"), chr('!'));
    assert_eq!(eval("(define (main) #\\~)"), chr('~'));
}

#[test]
fn char_names() {
    assert_eq!(eval("(define (main) #\\space)"), chr(' '));
    assert_eq!(eval("(define (main) #\\newline)"), chr('\n'));
    assert_eq!(eval("(define (main) #\\tab)"), chr('\t'));
}

#[test]
fn char_to_integer() {
    // `settag fixnum` 只換 tag，值不變：(char->integer #\A) + 1 = 66。
    assert_eq!(eval("(define (main) (+ (char->integer #\\A) 1))"), fix(66));
}

#[test]
fn char_is_char() {
    assert_eq!(eval("(define (main) (char? #\\a))"), TRUE);
    assert_eq!(eval("(define (main) (fixnum? #\\a))"), NIL);
}

#[test]
fn char_eq_integer_to_char() {
    // (integer->char 65) 和 #\A 是同一個 tagged 值，`eq` 得 #t。
    assert_eq!(eval("(define (main) (eq? (integer->char 65) #\\A))"), TRUE);
}

#[test]
fn char_as_argument_and_let() {
    assert_eq!(
        eval("(define (id c) c)\n(define (main) (let ((x #\\z)) (id x)))"),
        chr('z')
    );
}

#[test]
fn char_in_global_init() {
    assert_eq!(eval("(define g #\\Q)\n(define (main) g)"), chr('Q'));
}

// ---- let-word（codegen.md「32 位元的字」）----
// harness 開機前在 WORD_ADDR 寫好一個字，Lisp 程式只用 `let-word` 讀，不經過 `mem-set2!`，
// 所以這裡只測 `let-word`。WORD_ADDR = 0x4000 放得進 `pushi`，在程式碼和全域區後面，
// 也在 stack（0x10000 起）和 HEAP（0x14000 起）前面。
// hi 是 `rshr 16`（邏輯右移），lo 是 `rand 0xFFFF`，兩個都是 0 到 65535。

const WORD_ADDR: u32 = 0x4000;

fn eval_word(src: &str, word: u32) -> u32 {
    run_machine_preload(&compile(src), None, &[(WORD_ADDR, word)]).0
}

#[test]
fn let_word_hi() {
    assert_eq!(
        eval_word("(define (main) (let-word (h l) 16384 h))", 0xDEAD_BEEF),
        fix(0xDEAD)
    );
}

#[test]
fn let_word_lo() {
    assert_eq!(
        eval_word("(define (main) (let-word (h l) 16384 l))", 0xDEAD_BEEF),
        fix(0xBEEF)
    );
}

#[test]
fn let_word_both_halves() {
    // 0xDEAD - 0xBEEF = 57005 - 48879 = 8126；分得出 hi、lo 有沒有放反。
    assert_eq!(
        eval_word(
            "(define (main) (let-word (h l) 16384 (- h l)))",
            0xDEAD_BEEF
        ),
        fix(8126)
    );
}

#[test]
fn let_word_hi_is_unsigned() {
    // bit 31 是 1：右移要補 0（`rshr`），不能補符號位（`rsar`），否則不是 65535。
    assert_eq!(
        eval_word("(define (main) (let-word (h l) 16384 h))", 0xFFFF_0000),
        fix(0xFFFF)
    );
    assert_eq!(
        eval_word("(define (main) (let-word (h l) 16384 l))", 0xFFFF_0000),
        fix(0)
    );
}

#[test]
fn let_word_lo_is_unsigned() {
    // bit 15 是 1：lo 是 32768，不是負數；hi 是 0，高半沒有混進 lo。
    assert_eq!(
        eval_word("(define (main) (let-word (h l) 16384 l))", 0x0000_8000),
        fix(0x8000)
    );
    assert_eq!(
        eval_word("(define (main) (let-word (h l) 16384 h))", 0x0000_8000),
        fix(0)
    );
}

#[test]
fn let_word_computed_address() {
    // 位址是算出來的值：16380 + 4 = 16384。
    assert_eq!(
        eval_word(
            "(define (main) (let-word (h l) (+ 16380 4) h))",
            0x1234_5678
        ),
        fix(0x1234)
    );
}

#[test]
fn let_word_address_from_argument() {
    assert_eq!(
        eval_word(
            "(define (rd a) (let-word (h l) a l))\n(define (main) (rd 16384))",
            0x1234_5678
        ),
        fix(0x5678)
    );
}

#[test]
fn let_word_slots_do_not_clash() {
    // hi、lo 各佔一格 local，和外面的 let 變數、裡面的 let 變數分開：
    // a = 1，h = 2，l = 3，b = 4，a + h + l + b = 10。
    assert_eq!(
        eval_word(
            "(define (main) (let ((a 1)) (let-word (h l) 16384 (let ((b 4)) (+ a h l b)))))",
            0x0002_0003
        ),
        fix(10)
    );
}

#[test]
fn let_word_value_used_by_add() {
    // let-word 不在最後一步：結果要留在 stack 上給外面的 `+`。
    assert_eq!(
        eval_word(
            "(define (main) (+ 100 (let-word (h l) 16384 h)))",
            0x0005_0000
        ),
        fix(105)
    );
}

#[test]
fn let_word_body_several_exprs() {
    // 本體有好幾個運算式，結果是最後一個。
    assert_eq!(
        eval_word("(define (main) (let-word (h l) 16384 h 7 l))", 0x0001_0002),
        fix(2)
    );
}

#[test]
fn let_word_set_variable() {
    // `set!` hi（沒被 lambda 抓走，不放盒子）：寫的是 hi 那一格。
    assert_eq!(
        eval_word(
            "(define (main) (let-word (h l) 16384 (set! h (+ h 10)) (- h l)))",
            0x0005_0002
        ),
        fix(13)
    );
}

#[test]
fn let_word_boxed_variable() {
    // lo 被 lambda 抓走又被 `set!`，在本體開頭放進盒子（codegen.md assignment conversion）。
    // l = 2，lambda 把它改成 3，再讀到 3；h = 5 沒放盒子。5 + 3 = 8。
    let asm =
        compile("(define (main) (let-word (h l) 16384 ((lambda () (set! l (+ l 1)))) (+ h l)))");
    assert_eq!(
        run_machine_preload(&asm, Some(HEAP), &[(WORD_ADDR, 0x0005_0002)]).0,
        fix(8)
    );
}

#[test]
fn let_word_reads_memory_once() {
    // codegen.md：let-word 只讀一次記憶體。這個程式沒有別的記憶體存取，
    // 輸出裡應該剛好一條 `load_32`。
    let asm = compile("(define (main) (let-word (h l) 16384 (- h l)))");
    let loads = asm
        .lines()
        .filter(|l| l.split(';').next().unwrap_or("").split_whitespace().next() == Some("load_32"))
        .count();
    assert_eq!(loads, 1, "{asm}");
}

// ---- mem-hi、mem-lo、mem-set2!（codegen.md「32 位元的字」）----
// mem-hi、mem-lo 和 let-word 一樣，由 harness 先在 WORD_ADDR 寫好一個字。
// mem-set2! 跑完之後直接讀模擬器的記憶體，不經過 let-word、mem-hi、mem-lo。

/// 輸出裡有幾條 `load_32`（去掉註解，只看指令名稱）。
fn count_load_32(asm: &str) -> usize {
    asm.lines()
        .filter(|l| l.split(';').next().unwrap_or("").split_whitespace().next() == Some("load_32"))
        .count()
}

/// 跑 `src`，回傳 main 的結果和停下來時 WORD_ADDR 的字。WORD_ADDR 一開始是 `init`。
fn eval_store(src: &str, init: u32) -> (u32, u32) {
    let (top, mut m) = run_machine_preload(&compile(src), None, &[(WORD_ADDR, init)]);
    let word = m.mem.peek_u32(WORD_ADDR).expect("cannot read WORD_ADDR");
    (top, word)
}

#[test]
fn mem_hi() {
    assert_eq!(
        eval_word("(define (main) (mem-hi 16384))", 0xDEAD_BEEF),
        fix(0xDEAD)
    );
}

#[test]
fn mem_lo() {
    // 0xDEADBEEF 的低半是 0xBEEF；高半要清掉（`rand 0xFFFF`），
    // 不然結果不是 0xBEEF，或是放不進 FIXNUM 而觸發 OVERFLOW。
    assert_eq!(
        eval_word("(define (main) (mem-lo 16384))", 0xDEAD_BEEF),
        fix(0xBEEF)
    );
}

#[test]
fn mem_lo_small_high_half() {
    // 高半不是 0 但結果放得進 FIXNUM：高半沒清掉的話得到 0x12345678，不是 0x5678。
    assert_eq!(
        eval_word("(define (main) (mem-lo 16384))", 0x1234_5678),
        fix(0x5678)
    );
}

#[test]
fn mem_hi_is_unsigned() {
    // bit 31 是 1：右移要補 0（`rshr`），得 65535。
    assert_eq!(
        eval_word("(define (main) (mem-hi 16384))", 0xFFFF_0000),
        fix(0xFFFF)
    );
}

#[test]
fn mem_lo_is_unsigned() {
    // bit 15 是 1：lo 是 32768，不是負數。
    assert_eq!(
        eval_word("(define (main) (mem-lo 16384))", 0x0000_8000),
        fix(0x8000)
    );
}

#[test]
fn mem_hi_lo_computed_address() {
    assert_eq!(
        eval_word(
            "(define (main) (- (mem-hi (+ 16380 4)) (mem-lo (+ 16380 4))))",
            0xDEAD_BEEF
        ),
        fix(8126)
    );
}

#[test]
fn mem_hi_lo_read_once_each() {
    // codegen.md：mem-hi、mem-lo 是 let-word 的前半或後半，各讀一次記憶體。
    assert_eq!(count_load_32(&compile("(define (main) (mem-hi 16384))")), 1);
    assert_eq!(count_load_32(&compile("(define (main) (mem-lo 16384))")), 1);
}

#[test]
fn mem_set2_writes_word() {
    // hi = 0xDEAD（57005），lo = 0xBEEF（48879），合成 0xDEADBEEF。結果是 #nil。
    assert_eq!(
        eval_store("(define (main) (mem-set2! 16384 57005 48879))", 0),
        (NIL, 0xDEAD_BEEF)
    );
}

#[test]
fn mem_set2_hi_not_swapped() {
    // hi、lo 很好分：放反的話是 0x00020001。
    assert_eq!(
        eval_store("(define (main) (mem-set2! 16384 1 2))", 0).1,
        0x0001_0002
    );
}

#[test]
fn mem_set2_overwrites_whole_word() {
    // 原本是 0xFFFFFFFF；寫 0、0 之後整個字是 0，沒有留下舊的位元。
    assert_eq!(
        eval_store("(define (main) (mem-set2! 16384 0 0))", 0xFFFF_FFFF).1,
        0
    );
}

#[test]
fn mem_set2_top_bits() {
    // hi 的 bit 15 變成字的 bit 31；lo 的 bit 15 留在 bit 15，不會進到高半。
    assert_eq!(
        eval_store("(define (main) (mem-set2! 16384 32768 32768))", 0).1,
        0x8000_8000
    );
    assert_eq!(
        eval_store("(define (main) (mem-set2! 16384 65535 65535))", 0).1,
        0xFFFF_FFFF
    );
}

#[test]
fn mem_set2_computed_operands() {
    // 三個運算元都是算出來的值：位址 16380 + 4，hi 3 * 4 = 12，lo 10 - 3 = 7。
    assert_eq!(
        eval_store(
            "(define (main) (mem-set2! (+ 16380 4) (* 3 4) (- 10 3)))",
            0
        )
        .1,
        0x000C_0007
    );
}

#[test]
fn mem_set2_from_arguments() {
    assert_eq!(
        eval_store(
            "(define (wr a h l) (mem-set2! a h l))\n(define (main) (wr 16384 4660 22136))",
            0
        )
        .1,
        0x1234_5678
    );
}

#[test]
fn mem_set2_then_let_word() {
    // 寫進去再用 let-word 讀出來：h - l = 0xDEAD - 0xBEEF = 8126。
    let (top, word) = eval_store(
        "(define (main) (mem-set2! 16384 57005 48879) (let-word (h l) 16384 (- h l)))",
        0,
    );
    assert_eq!((top, word), (fix(8126), 0xDEAD_BEEF));
}

// ---- lispc 還沒寫到的 ----

#[test]
fn call_function() {
    assert_eq!(
        eval("(define (f a b) (- a b))\n(define (main) (f 10 3))"),
        fix(7)
    );
}

// ---- tail call（optimization.md「tail call」）----
// 都在最後一步呼叫。
// 深的遞迴用來看 stack 有沒有一直長：主記憶體到 0x18000，stack 從 0x10000 往上長，
// 只有 8192 格；不做 tail call 的話一圈至少 5 格（參數加 4 格 metadata），3000 圈放不下，
// 會跑出主記憶體（模擬器報 unmapped address）。

/// `if` 在最後一步時，兩個分支都是最後一步。走 then 和走 else 各一次。
#[test]
fn tail_call_in_both_if_branches() {
    let defs = "(define (f a b) (- a b))\n(define (g a b) (+ a b))\n";
    assert_eq!(
        eval(&format!(
            "{defs}(define (main) (if (< 1 2) (f 10 3) (g 1 1)))"
        )),
        fix(7)
    );
    assert_eq!(
        eval(&format!(
            "{defs}(define (main) (if (< 2 1) (g 1 1) (f 10 3)))"
        )),
        fix(7)
    );
}

/// `begin` 的最後一個運算式是最後一步；前面的 `(f 1 1)` 不是，值丟掉。
#[test]
fn tail_call_last_in_begin() {
    assert_eq!(
        eval("(define (f a b) (- a b))\n(define (main) (begin (f 1 1) (f 10 3)))"),
        fix(7)
    );
}

/// `let` 的本體在最後一步：參數從 `let` 變數（local slot）讀。
#[test]
fn tail_call_in_let_body() {
    assert_eq!(
        eval("(define (f a b) (- a b))\n(define (main) (let ((a 10)) (f a 3)))"),
        fix(7)
    );
}

/// `and`、`or` 在最後一步時，最後一個運算元是最後一步。
#[test]
fn tail_call_last_in_and_or() {
    let defs = "(define (f a b) (- a b))\n";
    assert_eq!(
        eval(&format!("{defs}(define (main) (and #t (f 10 3)))")),
        fix(7)
    );
    assert_eq!(
        eval(&format!("{defs}(define (main) (or #nil (f 10 3)))")),
        fix(7)
    );
}

/// 最外層的函式呼叫自己 3000 圈：1 + … + 3000 = 4501500。
/// 編成「換掉參數、跳回開頭」的話 stack 不會長。
#[test]
fn self_tail_call_deep_sum() {
    assert_eq!(
        eval(
            "(define (sum n acc) (if (< n 1) acc (sum (- n 1) (+ acc n))))\n\
             (define (main) (sum 3000 0))"
        ),
        fix(4_501_500)
    );
}

/// 呼叫自己時新參數要全部算完才覆寫：(10, 3, 3) → (3, 10, 2) → (10, 3, 1) → (3, 10, 0)，
/// 得 3 − 10 = −7；算一個寫一個的話 b 讀到已經改掉的 a，得 0。
#[test]
fn self_tail_call_swaps_args() {
    assert_eq!(
        eval(
            "(define (swap a b n) (if (< n 1) (- a b) (swap b a (- n 1))))\n\
             (define (main) (swap 10 3 3))"
        ),
        fix(-7)
    );
}

/// 兩個函式互相在最後一步呼叫 3001 圈：3001 是奇數，得 `#nil`。
/// min 版把這種呼叫編成 `call` 加 `ret`，stack 本來就會長，所以不跑。
#[cfg(not(feature = "min-profile"))]
#[test]
fn mutual_tail_call_deep() {
    assert_eq!(
        eval(
            "(define (ev n) (if (< n 1) #t (od (- n 1))))\n\
             (define (od n) (if (< n 1) #nil (ev (- n 1))))\n\
             (define (main) (ev 3001))"
        ),
        NIL
    );
}

/// 在最後一步呼叫當參數傳進來的 closure：`tailcallc`，被呼叫的 closure 用自己的 environment。
/// 12 − 5 = 7。
#[test]
fn tail_call_closure_argument() {
    assert_eq!(
        eval_heap(
            "(define (app f x) (f x))\n\
             (define (main) (let ((k 5)) (+ 0 (app (lambda (x) (- x k)) 12))))"
        ),
        fix(7)
    );
}
