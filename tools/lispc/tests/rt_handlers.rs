//! `tools/lispc/rt/handlers.asm` 的測試：trap 向量表、`rt.dispatch`、`rt.set_trap_handler`。
//!
//! 照 handlers.asm 開頭的說明組譯：handlers.asm 放最前面（向量表從位址 0 開始），
//! lispc 的輸出接在後面，手寫的組合語言函式（給 `extern` 呼叫、用來製造 fault）放最後。
//! 答案照 handlers.asm 的註解和 docs/slm32-v0.2.4.toml「Trap 總則」手算。

use std::collections::HashMap;

use emu::machine::Machine;
use emu::run::{Step, step};
use isa::Sysreg;

const RT_HANDLERS: &str = include_str!("../rt/handlers.asm");

/// SP 的 reset 值（docs/slm32-v0.2.4.toml「Reset」）。
const STACK_BASE: u32 = 0x0001_0000;
/// 主記憶體最後 16 KiB 當 heap，和 e2e.rs 一樣。
const HEAP: (u32, u32) = (0x0001_4000, 0x0001_8000);
/// vblank 在第 84,000 條指令之後（docs/emulator.md），所以上限要比它大。
const MAX_STEPS: u32 = 300_000;

/// FIXNUM：`n << 3`。
fn fix(n: i32) -> u32 {
    (n << 3) as u32
}
const NIL: u32 = 0b110;
/// CLOSURE 的 tag（`fields.tag`）。
const TAG_CLOSURE: u32 = 0b011;

/// 製造 fault 的手寫函式。label 標在出錯的那一條，測試用它核對 EPC。
const ASM_HELPERS: &str = "\
; (div-zero) ：7 / 0 -> DIV_ZERO（硬體 fault，EPC 指向 fxdiv）。
; skip 之後 stack 上留下 7 0，drop 掉 0，回傳 7。
t.div_zero:
        pushi 7
        pushi 0
t.div_zero.fault:
        fxdiv
        drop
        ret

; (user-trap)：trap user（cause 128，EPC = 下一條），回來之後回傳 42。
t.user_trap:
        trap user
t.user_trap.after:
        pushi 42
        ret

; (type-error)：1 + NIL -> TYPE_ERROR，stack 上留下 1 NIL。
t.type_error:
        pushi 1
        pushnil
t.type_error.fault:
        fxadd
        ret

; (ei)：打開中斷（STATUS.IE = 1），回傳 NIL。
t.ei:
        pushraw 1
        wrreg status
        pushnil
        ret
";

const EXTERNS: &str = "\
(extern (set-trap-handler cause handler) rt.set_trap_handler)
(extern (div-zero) t.div_zero)
(extern (user-trap) t.user_trap)
(extern (type-error) t.type_error)
(extern (ei) t.ei)
";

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
    lispc::codegen::emit("e2e", &lir, entry)
}

struct Run {
    m: Machine,
    end: Step,
    labels: HashMap<String, u32>,
    asm: String,
    sp: u32,
    cause: Option<u32>,
}

impl Run {
    fn label(&self, name: &str) -> u32 {
        *self
            .labels
            .get(name)
            .unwrap_or_else(|| panic!("no label {name}"))
    }
    fn sp(&self) -> u32 {
        self.sp
    }
    /// stack 頂端往下第 `i` 個字（0 是頂端）。
    fn stack(&self, i: u32) -> u32 {
        self.m
            .mem
            .peek_u32(self.sp() - 4 * (i + 1))
            .expect("cannot read stack")
    }
    /// 正常結束：停在 `e2e.start` 的 halt，stack 上剛好只剩 main 的回傳值。
    fn result(&self) -> u32 {
        assert!(matches!(self.end, Step::Halt), "did not halt\n{}", self.asm);
        assert!(
            self.m.pc >= self.label("e2e.start"),
            "halted at pc={:#x}, not in e2e.start (trap halt is {:#x})",
            self.m.pc,
            self.label("rt.trap.halt")
        );
        assert_eq!(
            self.sp(),
            STACK_BASE + 4,
            "stack should hold only main's result"
        );
        self.stack(0)
    }
    /// 停在 `rt.trap.halt`，回傳 stack 頂端的 (cause, epc)，都是 FIXNUM。
    fn trap_halt(&self) -> (u32, u32) {
        assert!(matches!(self.end, Step::Halt), "did not halt\n{}", self.asm);
        let halt = self.label("rt.trap.halt");
        assert!(
            self.m.pc == halt || self.m.pc == halt + 4,
            "halted at pc={:#x}, expected rt.trap.halt at {halt:#x}",
            self.m.pc
        );
        (self.stack(0), self.stack(1))
    }
    /// 全域變數第 `i` 格。
    fn global(&self, i: u32) -> u32 {
        self.m
            .mem
            .peek_u32(self.label("e2e.globals") + 4 * i)
            .expect("cannot read global")
    }
}

fn run(lisp: &str) -> Run {
    let src = format!("{EXTERNS}{lisp}");
    let lisp_asm = compile(&src);
    let sources = vec![
        ("handlers.asm".to_string(), RT_HANDLERS.to_string()),
        ("e2e.s".to_string(), lisp_asm.clone()),
        ("helpers.asm".to_string(), ASM_HELPERS.to_string()),
    ];
    let asm_all = format!("{RT_HANDLERS}\n{lisp_asm}\n{ASM_HELPERS}");
    let assembled = asm::assemble(&sources)
        .unwrap_or_else(|d| panic!("assemble failed ({} errors)\n{lisp_asm}", d.len()));
    let labels = assembled
        .labels
        .iter()
        .map(|(k, v)| (k.clone(), v[0].1))
        .collect();
    let program: Vec<u32> = assembled
        .hex
        .lines()
        .map(|l| l.split("//").next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(|l| u32::from_str_radix(l, 16).expect("bad hex line"))
        .collect();

    let mut m = Machine::new();
    m.mem.write_words(0, &program).expect("program too big");
    m.reg.write(Sysreg::Env, 0);
    m.reg.write(Sysreg::Hp, HEAP.0);
    m.reg.write(Sysreg::Hl, HEAP.1);

    for _ in 0..MAX_STEPS {
        let r = step(
            &mut m,
            &mut None::<std::io::Sink>,
            &mut None,
            false,
            &mut 0,
            &mut |_, _| {},
        );
        match r {
            Ok(Step::Continue) => {}
            Ok(end) => {
                let sp = m.reg.read(Sysreg::Sp).expect("SP unset");
                let cause = m.reg.read(Sysreg::Cause).ok();
                return Run {
                    sp,
                    cause,
                    m,
                    end,
                    labels,
                    asm: asm_all,
                };
            }
            Err(e) => panic!("emulator error at pc={:#x}: {e}\n{asm_all}", m.pc),
        }
    }
    panic!("no halt in {MAX_STEPS} steps");
}

// ---- 版面 ----

/// 向量表 129 格，每格一條指令，所以 handlers.asm 的程式碼和 lispc 的輸出從 516 開始
/// （原本 emit 的 `.org 516`）。`lisp.start` 是 handlers.asm 的結尾，也就是 lispc 輸出的開頭。
#[test]
fn layout() {
    let r = run("(define (main) 1)");
    assert_eq!(r.label("rt.dispatch"), 516);
    assert_eq!(r.label("lisp.start"), r.label("e2e.start"));
    assert_eq!(r.label("rt.handlers") + 4 * 129, r.label("lisp.start"));
    assert_eq!(r.result(), fix(1));
}

// ---- 沒有人掛 ----

/// 沒有掛 handler：停在 rt.trap.halt，stack 頂端是 cause，下面是 epc，
/// 再下面是出錯那條指令的運算元（precise，原封不動）。
#[test]
fn default_halts_with_cause_and_epc() {
    let r = run("(define (main) (let ((x (type-error))) x))");
    let (cause, epc) = r.trap_halt();
    assert_eq!(cause, fix(1));
    assert_eq!(epc, fix(r.label("t.type_error.fault") as i32));
    assert_eq!(r.stack(2), NIL);
    assert_eq!(r.stack(3), fix(1));
}

// ---- rt.set_trap_handler ----

/// 第一次掛回傳 NIL（原本沒有人掛）；第二次回傳上一次掛的 closure；
/// 表裡那一格是最後掛的值。
#[test]
fn set_returns_previous_handler() {
    let r = run("(define a 0)\n(define b 0)\n\
         (define (h c e) 1)\n\
         (define (main) (begin (set! a (set-trap-handler 3 h)) (set! b (set-trap-handler 3 #nil)) 0))");
    assert_eq!(r.result(), fix(0));
    assert_eq!(r.global(0), NIL, "first set returns NIL");
    assert_eq!(
        r.global(1) & 0b111,
        TAG_CLOSURE,
        "second set returns the closure"
    );
    let slot = r.m.mem.peek_u32(r.label("rt.handlers") + 4 * 3).unwrap();
    assert_eq!(slot, NIL, "slot is NIL again after removing");
}

/// cause 1 和 128 是範圍的兩端，都可以掛。
#[test]
fn set_accepts_cause_1_and_128() {
    let r = run("(define (h c e) 1)\n\
         (define (main) (begin (set-trap-handler 1 h) (set-trap-handler 128 h) 0))");
    assert_eq!(r.result(), fix(0));
    let base = r.label("rt.handlers");
    assert_eq!(r.m.mem.peek_u32(base + 4).unwrap() & 0b111, TAG_CLOSURE);
    assert_eq!(
        r.m.mem.peek_u32(base + 4 * 128).unwrap() & 0b111,
        TAG_CLOSURE
    );
}

/// cause 0 和 129 超出範圍：`ldarg 255` 觸發 BOUNDS（cause 4，硬體 fault），
/// EPC 是那條 `ldarg` 自己（`bad_cause` 的第一條）。
#[test]
fn set_bad_cause_traps_bounds() {
    for c in [0, 129] {
        let r = run(&format!(
            "(define (h c e) 1)\n(define (main) (let ((x (set-trap-handler {c} h))) 0))"
        ));
        let (cause, epc) = r.trap_halt();
        assert_eq!(cause, fix(4), "cause {c}");
        assert_eq!(epc, fix(r.label("rt.set_trap_handler.bad_cause") as i32));
    }
}

/// handler 不是 closure 也不是 NIL：`pushnil`、`car` 觸發 TYPE_ERROR（cause 1，硬體 fault），
/// EPC 是那條 `car`（`bad_handler` 的第二條）。
#[test]
fn set_bad_handler_traps_type_error() {
    let r = run("(define (main) (let ((x (set-trap-handler 3 5))) 0))");
    let (cause, epc) = r.trap_halt();
    assert_eq!(cause, fix(1));
    assert_eq!(
        epc,
        fix(r.label("rt.set_trap_handler.bad_handler") as i32 + 4)
    );
}

/// BOUNDS 的 handler 回傳 skip：跳過 `ldarg 255`，接著 `pushnil`、`ret`，
/// `set-trap-handler` 回傳 NIL，程式繼續跑完。handler 收到 cause 4。
#[test]
fn set_bad_cause_skip_returns_nil() {
    let r = run("(define seen 0)\n\
         (define (h c e) (begin (set! seen c) 1))\n\
         (define (main) (let ((old (set-trap-handler 4 h))) (let ((x (set-trap-handler 0 h))) x)))");
    assert_eq!(r.result(), NIL);
    assert_eq!(r.global(0), fix(4));
}

/// TYPE_ERROR 的 handler 回傳 skip：跳過 `car`，stack 頂端是 `pushnil` 推的 NIL，
/// `set-trap-handler` 回傳 NIL。handler 收到 cause 1。
#[test]
fn set_bad_handler_skip_returns_nil() {
    let r = run("(define seen 0)\n\
         (define (h c e) (begin (set! seen c) 1))\n\
         (define (main) (let ((old (set-trap-handler 1 h))) (let ((x (set-trap-handler 3 5))) x)))");
    assert_eq!(r.result(), NIL);
    assert_eq!(r.global(0), fix(1));
}

/// cause 不是 FIXNUM：第一個 `fxlt` 觸發 TYPE_ERROR（硬體 fault）。
#[test]
fn set_cause_not_fixnum_traps_type_error() {
    let r = run("(define (h c e) 1)\n(define (main) (let ((x (set-trap-handler #nil h))) 0))");
    let (cause, _) = r.trap_halt();
    assert_eq!(cause, fix(1));
}

// ---- dispatch：handler 的回傳值 ----

/// resume（0）：`trap user` 的 EPC 已經是下一條，iret 回去從 `pushi 42` 繼續。
/// handler 收到 cause 128 和 EPC（FIXNUM）。
#[test]
fn resume_after_user_trap() {
    let r = run("(define seen-c 0)\n(define seen-e 0)\n\
         (define (h c e) (begin (set! seen-c c) (set! seen-e e) 0))\n\
         (define (main) (let ((old (set-trap-handler 128 h))) (let ((x (user-trap))) x)))");
    assert_eq!(r.result(), fix(42));
    assert_eq!(r.global(0), fix(128));
    assert_eq!(r.global(1), fix(r.label("t.user_trap.after") as i32));
}

/// skip（1）對 `trap user`（cause >= 16）跟 resume 一樣：EPC 不加 4，
/// 不會跳過 `pushi 42`（跳過的話 `ret` 拿不到回傳值，stack 會少一格）。
#[test]
fn skip_after_user_trap_is_resume() {
    let r = run("(define (h c e) 1)\n\
         (define (main) (let ((old (set-trap-handler 128 h))) (let ((x (user-trap))) x)))");
    assert_eq!(r.result(), fix(42));
}

/// skip（1）：硬體 fault 的 EPC 指向 fxdiv，跳過它；stack 上留下 7 0，
/// 函式 drop 掉 0 回傳 7。handler 收到 cause 3 和 fxdiv 的位址。
#[test]
fn skip_hardware_fault() {
    let r = run("(define seen-c 0)\n(define seen-e 0)\n\
         (define (h c e) (begin (set! seen-c c) (set! seen-e e) 1))\n\
         (define (main) (let ((old (set-trap-handler 3 h))) (let ((x (div-zero))) x)))");
    assert_eq!(r.result(), fix(7));
    assert_eq!(r.global(0), fix(3));
    assert_eq!(r.global(1), fix(r.label("t.div_zero.fault") as i32));
}

/// abort（0、1 以外的 FIXNUM）：和沒有人掛一樣停機，但 handler 有被呼叫。
#[test]
fn abort_halts_after_handler() {
    let r = run("(define called 0)\n\
         (define (h c e) (begin (set! called 1) 2))\n\
         (define (main) (let ((old (set-trap-handler 3 h))) (let ((x (div-zero))) x)))");
    let (cause, epc) = r.trap_halt();
    assert_eq!(cause, fix(3));
    assert_eq!(epc, fix(r.label("t.div_zero.fault") as i32));
    assert_eq!(r.global(0), fix(1));
    // 被中斷的 stack 原封不動：7 0 還在下面。
    assert_eq!(r.stack(2), fix(0));
    assert_eq!(r.stack(3), fix(7));
}

/// 掛上再拿掉（NIL）：handler 不會被呼叫，照沒有人掛停機。
#[test]
fn removed_handler_is_not_called() {
    let r = run("(define called 0)\n\
         (define (h c e) (begin (set! called 1) 1))\n\
         (define (main) (begin (set-trap-handler 3 h) (set-trap-handler 3 #nil) (let ((x (div-zero))) x)))");
    let (cause, _) = r.trap_halt();
    assert_eq!(cause, fix(3));
    assert_eq!(r.global(0), fix(0));
}

/// 抓了變數的 lambda 當 handler：handler 裡用 ENV 讀 k；
/// 回來之後被中斷的 lambda 也用 ENV 讀 j，確認 ENV 有恢復。
#[test]
fn closure_handler_and_env_restored() {
    let r = run("(define seen 0)\n\
         (define (main) (let ((k 100) (j 5))\n\
           (let ((old (set-trap-handler 3 (lambda (c e) (begin (set! seen (+ c k)) 1)))))\n\
             (let ((f (lambda () (let ((x (div-zero))) (+ x j)))))\n\
               (let ((y (f))) y)))))");
    assert_eq!(r.result(), fix(12));
    assert_eq!(r.global(0), fix(103));
}

/// handler 回傳不是 FIXNUM（#t、#nil）：dispatch 用 `eq` 比，不會 TYPE_ERROR，
/// 和其他 FIXNUM 一樣走 abort：停在 rt.trap.halt，stack 頂端是 cause、下面是 epc。
#[test]
fn non_fixnum_result_aborts() {
    for v in ["#t", "#nil"] {
        let r = run(&format!(
            "(define (h c e) {v})\n\
             (define (main) (let ((old (set-trap-handler 3 h))) (let ((x (div-zero))) x)))"
        ));
        let (cause, epc) = r.trap_halt();
        assert_eq!(cause, fix(3), "{v}");
        assert_eq!(epc, fix(r.label("t.div_zero.fault") as i32), "{v}");
    }
}

/// handler 裡再出錯（car 一個 FIXNUM）：in_trap = 1，double fault。
#[test]
fn fault_in_handler_double_faults() {
    let r = run("(define (h c e) (car c))\n\
         (define (main) (let ((old (set-trap-handler 3 h))) (let ((x (div-zero))) x)))");
    assert!(matches!(r.end, Step::DoubleFault), "expected double fault");
}

/// vblank（cause 16）：打開 IE，等到 handler 把 ticks 加 1，回傳 ticks。
/// 中斷的 EPC 是下一條還沒做的指令，所以 handler 回傳 resume。
#[test]
fn vblank_handler_runs() {
    let r = run("(define ticks 0)\n\
         (define (h c e) (begin (set! ticks (+ ticks 1)) 0))\n\
         (define (main) (let ((old (set-trap-handler 16 h))) (let ((z (ei)))\n\
           (begin (while (= ticks 0) 0) ticks))))");
    assert_eq!(r.result(), fix(1));
}

/// vblank 的 handler 回傳 skip：中斷不是硬體 fault（cause 16），跟 resume 一樣，
/// 不會跳過被中斷的程式的下一條，程式照樣跑完。
#[test]
fn vblank_skip_is_resume() {
    let r = run("(define ticks 0)\n\
         (define (h c e) (begin (set! ticks (+ ticks 1)) 1))\n\
         (define (main) (let ((old (set-trap-handler 16 h))) (let ((z (ei)))\n\
           (begin (while (= ticks 0) 0) ticks))))");
    assert_eq!(r.result(), fix(1));
}
