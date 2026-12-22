//! `tools/lispc/rt/handlers.asm` 的測試：trap 向量表、`rt.dispatch`（存放區、OS stack、出口）、
//! `rt.trap.halt`（七段）、`rt.set_trap_handler`。
//!
//! 照 handlers.asm 開頭的說明組譯：handlers.asm 放最前面（向量表從位址 0 開始），
//! lispc 的輸出接在後面，再來是手寫的組合語言函式（給 `extern` 呼叫、用來製造 fault），
//! 最後是 `rt.trap.halt` 查的七段碼表 hex7seg.asm。
//! 答案照 handlers.asm 的註解、docs/os.md 第 4b、9a、9c、9e 題和 docs/slm32-v0.2.4.toml
//! 「Trap 總則」手算。

use std::collections::HashMap;

use emu::machine::Machine;
use emu::run::{Step, step};
use isa::Sysreg;

const RT_HANDLERS: &str = include_str!("../rt/handlers.asm");
/// handlers.asm 的 `rt.trap.halt` 查的七段碼表。組譯時放在最後面，不能緊接在 handlers.asm 後面
/// （reset 跳到 `lisp.start`，會跑進表裡）。
const RT_HEX7SEG: &str = include_str!("../rt/hex7seg.asm");

/// SP 的 reset 值（docs/slm32-v0.2.4.toml「Reset」）。
const STACK_BASE: u32 = 0x0001_0000;
/// 主記憶體最後 16 KiB 當 heap，和 e2e.rs 一樣。
const HEAP: (u32, u32) = (0x0001_4000, 0x0001_8000);
/// OS stack 的起點（docs/os.md 第 2c、9a 題）：handler 在 `0xF800`–`0xFBFF` 上執行。
const OS_STACK: u32 = 0xF800;
const OS_STACK_END: u32 = 0xFC00;
/// `halt` 的機器碼（docs/slm32-v0.2.4.toml）。
const HALT: u32 = 0x0100_0000;
/// vblank 在第 84,000 條指令之後（docs/emulator.md），所以上限要比它大。
const MAX_STEPS: u32 = 300_000;

/// FIXNUM：`n << 3`。
fn fix(n: i32) -> u32 {
    (n << 3) as u32
}
const NIL: u32 = 0b110;
/// CLOSURE 的 tag（`fields.tag`）。
const TAG_CLOSURE: u32 = 0b011;

/// 存放區的格子：第 i 格放暫存器編號 i（`fields.sysreg`，docs/os.md 第 9e 題）。
const R_SP: u32 = 0;
const R_FP: u32 = 1;
const R_HP: u32 = 2;
const R_HL: u32 = 3;
const R_ENV: u32 = 4;
const R_TVEC: u32 = 5;
const R_EPC: u32 = 6;
const R_CAUSE: u32 = 7;
const R_GB: u32 = 8;

/// 十六進位 0..F 亮的段（a..g）。b、d 用小寫（docs/os.md 第 4b 題）。
/// 6 有 a、7 只有 abc、9 有 d。
const DIGIT_SEGS: [&str; 16] = [
    "abcdef", "bc", "abdeg", "abcdg", "bcfg", "acdfg", "acdefg", "abc", "abcdefg", "abcdfg",
    "abcefg", "cdefg", "adef", "bcdeg", "adefg", "aefg",
];

/// 一位十六進位的七段碼，bit 0..6 = 段 a..g，0 是亮（docs/interfaces.md 的 I/O 暫存器表）。
/// 只算 bit 0..6；bit 7 是小數點，docs/os.md 第 4b 題沒有定，見 `hex_digits`。
fn seg7(d: u32) -> u8 {
    let lit: u8 = DIGIT_SEGS[d as usize]
        .bytes()
        .map(|c| 1u8 << (c - b'a'))
        .fold(0, |a, b| a | b);
    !lit & 0x7F
}

/// 停機時七段該顯示的值，`[HEX0, ..., HEX5]`：HEX5、HEX4 是 cause，HEX3..HEX0 是 EPC 的低 16 位元
/// （docs/os.md 第 4b 題）。`cause`、`epc` 是 raw 值。
fn hex_digits(cause: u32, epc: u32) -> [u8; 6] {
    [
        seg7(epc & 15),
        seg7(epc >> 4 & 15),
        seg7(epc >> 8 & 15),
        seg7(epc >> 12 & 15),
        seg7(cause & 15),
        seg7(cause >> 4 & 15),
    ]
}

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

; (get-sp)：回傳現在的 SP（FIXNUM）。在 handler 裡呼叫，看 handler 在哪一段 stack 上。
t.get_sp:
        rdreg sp
        rawfix
        ret

; (saved-sp)：回傳存放區的 SP（FIXNUM），也就是被中斷的程式的 SP。
t.saved_sp:
        load_abs rt.saved_sp
        rawfix
        ret

; (redirect)：把存放區的 EPC 改成 t.alt，回傳 NIL。
t.redirect:
        pushraw t.alt
        store_abs rt.saved_epc
        pushnil
        ret

; redirect 之後 iret 回到這裡，取代 t.user_trap.after。
; 一樣是在 t.user_trap 的 frame 裡，所以 ret 回到 user-trap 的呼叫者，回傳 99。
t.alt:
        pushi 99
        ret

; (clobber-gb)：把 GB 改成 0x8000，回傳 NIL。0x8000 那裡全是 0，
; GB 沒有換回來的話，之後讀到的全域變數都是 0。
t.clobber_gb:
        pushraw 32768
        wrreg gb
        pushnil
        ret
";

const EXTERNS: &str = "\
(extern (set-trap-handler cause handler) rt.set_trap_handler)
(extern (div-zero) t.div_zero)
(extern (user-trap) t.user_trap)
(extern (type-error) t.type_error)
(extern (ei) t.ei)
(extern (get-sp) t.get_sp)
(extern (saved-sp) t.saved_sp)
(extern (redirect) t.redirect)
(extern (clobber-gb) t.clobber_gb)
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
    /// 停下來時的 FP、HP、HL、ENV、EPC、GB。
    regs: HashMap<Sysreg, u32>,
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
    ///
    /// `rt.trap.halt` 先寫七段才 `halt`，所以 PC 是那一段裡的 `halt`，不是 `rt.trap.halt` 本身。
    /// 模擬器在 `halt` 不前進 PC。那一段後面接的是 `rt.set_trap_handler`。
    /// 停機時 SP 在 OS stack 上，上面只有 epc、cause 兩格（9a：查表之前就換了 stack）。
    fn trap_halt(&self) -> (u32, u32) {
        assert!(matches!(self.end, Step::Halt), "did not halt\n{}", self.asm);
        let (lo, hi) = (
            self.label("rt.trap.halt"),
            self.label("rt.set_trap_handler"),
        );
        assert!(
            (lo..hi).contains(&self.m.pc),
            "halted at pc={:#x}, expected inside rt.trap.halt [{lo:#x}, {hi:#x})",
            self.m.pc
        );
        assert_eq!(self.m.mem.peek_u32(self.m.pc).unwrap(), HALT, "not a halt");
        assert_eq!(self.sp(), OS_STACK + 8, "SP should be on the OS stack");
        (self.stack(0), self.stack(1))
    }
    /// 存放區第 `i` 格（raw 值），在 `rt.saved_sp + 4i`。
    fn saved(&self, i: u32) -> u32 {
        self.m
            .mem
            .peek_u32(self.label("rt.saved_sp") + 4 * i)
            .expect("cannot read save area")
    }
    /// 被中斷的程式的 stack，頂端往下第 `i` 個字。頂端在存放區的 SP。
    fn task_stack(&self, i: u32) -> u32 {
        self.m
            .mem
            .peek_u32(self.saved(R_SP) - 4 * (i + 1))
            .expect("cannot read task stack")
    }
    fn reg(&self, r: Sysreg) -> u32 {
        *self.regs.get(&r).expect("register not recorded")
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
        ("hex7seg.asm".to_string(), RT_HEX7SEG.to_string()),
    ];
    let asm_all = format!("{RT_HANDLERS}\n{lisp_asm}\n{ASM_HELPERS}\n{RT_HEX7SEG}");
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
                let regs = [
                    Sysreg::Fp,
                    Sysreg::Hp,
                    Sysreg::Hl,
                    Sysreg::Env,
                    Sysreg::Epc,
                    Sysreg::Gb,
                ]
                .into_iter()
                .filter_map(|r| m.reg.read(r).ok().map(|v| (r, v)))
                .collect();
                return Run {
                    sp,
                    cause,
                    regs,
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

/// 向量表 129 格，每格一條指令，所以 handlers.asm 的程式碼從 516 開始
/// （原本 emit 的 `.org 516`）。`lisp.start` 是 handlers.asm 的結尾，也就是 lispc 輸出的開頭。
///
/// 存放區（9e）：第 i 格在 `rt.saved_sp + 4i`，i 是暫存器編號。5 號（TVEC）、7 號（CAUSE）
/// 不存，但格子要留著，`saved-ref` 才找得到後面的格子。`load_abs`、`store_abs` 的位址是 U16，
/// 所以整塊要在 `0x10000` 以下。
///
/// 存放區、`rt.handlers`、`rt.hex7seg` 在 handlers.asm 裡排在哪裡不檢查：只靠 label 找，
/// 搬動或在中間加東西都不影響。
#[test]
fn layout() {
    let r = run("(define (main) 1)");
    assert_eq!(r.label("rt.dispatch"), 516);
    assert_eq!(r.label("lisp.start"), r.label("e2e.start"));
    let base = r.label("rt.saved_sp");
    for (name, i) in [
        ("rt.saved_sp", R_SP),
        ("rt.saved_fp", R_FP),
        ("rt.saved_hp", R_HP),
        ("rt.saved_hl", R_HL),
        ("rt.saved_env", R_ENV),
        ("rt.saved_epc", R_EPC),
        ("rt.saved_gb", R_GB),
    ] {
        assert_eq!(r.label(name), base + 4 * i, "{name}");
    }
    assert!(
        r.label("rt.saved_gb") + 4 <= 0x1_0000,
        "save area above U16"
    );
    assert_eq!(r.result(), fix(1));
}

// ---- 沒有人掛 ----

/// 沒有掛 handler：停在 rt.trap.halt，OS stack 頂端是 cause，下面是 epc。
/// 出錯那條指令的運算元留在被中斷的程式的 stack 上（precise，原封不動），頂端在存放區的 SP。
#[test]
fn default_halts_with_cause_and_epc() {
    let r = run("(define (main) (let ((x (type-error))) x))");
    let (cause, epc) = r.trap_halt();
    assert_eq!(cause, fix(1));
    assert_eq!(epc, fix(r.label("t.type_error.fault") as i32));
    assert_eq!(r.task_stack(0), NIL);
    assert_eq!(r.task_stack(1), fix(1));
}

/// 進來時存下的暫存器（9c）。沒有掛 handler 的路不會 `callc`、不寫回任何暫存器，
/// 所以停機時 FP、HP、HL、ENV、EPC、GB 都還是被中斷時的值，存放區要和它們一樣。
/// 存的是 raw 值：EPC 是位址本身，不是 FIXNUM。TVEC、CAUSE 兩格不存，維持 0。
#[test]
fn entry_saves_registers() {
    let r = run("(define (main) (let ((x (type-error))) x))");
    r.trap_halt();
    assert_eq!(r.saved(R_EPC), r.label("t.type_error.fault"));
    assert_eq!(r.saved(R_EPC), r.reg(Sysreg::Epc));
    assert_eq!(r.saved(R_FP), r.reg(Sysreg::Fp));
    assert_eq!(r.saved(R_HP), r.reg(Sysreg::Hp));
    assert_eq!(r.saved(R_HL), HEAP.1);
    assert_eq!(r.saved(R_ENV), r.reg(Sysreg::Env));
    assert_eq!(r.saved(R_GB), r.label("e2e.globals"));
    assert_eq!(r.saved(R_GB), r.reg(Sysreg::Gb));
    assert!(r.saved(R_SP) > STACK_BASE, "saved SP is on the task stack");
    assert_eq!(r.saved(R_TVEC), 0);
    assert_eq!(r.saved(R_CAUSE), 0);
}

/// 停機時七段（4b）：HEX5、HEX4 是 cause，HEX3..HEX0 是 EPC 的低 16 位元，十六進位。
/// TYPE_ERROR 顯示 `01`；`trap user` 顯示 `80`，EPC 是下一條。
#[test]
fn halt_shows_cause_and_epc_on_hex() {
    for (lisp, cause, epc_label) in [
        (
            "(define (main) (let ((x (type-error))) x))",
            1,
            "t.type_error.fault",
        ),
        (
            "(define (main) (let ((x (user-trap))) x))",
            128,
            "t.user_trap.after",
        ),
    ] {
        let r = run(lisp);
        r.trap_halt();
        let hex = r.m.mem.io.hex.map(|b| b & 0x7F);
        assert_eq!(hex, hex_digits(cause, r.label(epc_label)), "cause {cause}");
    }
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
    assert_eq!(r.saved(R_EPC), r.label("t.user_trap.after"));
}

/// skip（1）對 `trap user`（cause >= 16）跟 resume 一樣：EPC 不加 4，
/// 不會跳過 `pushi 42`（跳過的話 `ret` 拿不到回傳值，stack 會少一格）。
/// 存放區的 EPC 也沒有加 4。
#[test]
fn skip_after_user_trap_is_resume() {
    let r = run("(define (h c e) 1)\n\
         (define (main) (let ((old (set-trap-handler 128 h))) (let ((x (user-trap))) x)))");
    assert_eq!(r.result(), fix(42));
    assert_eq!(r.saved(R_EPC), r.label("t.user_trap.after"));
}

/// skip（1）：硬體 fault 的 EPC 指向 fxdiv，跳過它；stack 上留下 7 0，
/// 函式 drop 掉 0 回傳 7。handler 收到 cause 3 和 fxdiv 的位址。
/// skip 加 4 的是存放區的 EPC（9c），出口再把它寫回 EPC。
#[test]
fn skip_hardware_fault() {
    let r = run("(define seen-c 0)\n(define seen-e 0)\n\
         (define (h c e) (begin (set! seen-c c) (set! seen-e e) 1))\n\
         (define (main) (let ((old (set-trap-handler 3 h))) (let ((x (div-zero))) x)))");
    assert_eq!(r.result(), fix(7));
    assert_eq!(r.global(0), fix(3));
    assert_eq!(r.global(1), fix(r.label("t.div_zero.fault") as i32));
    assert_eq!(r.saved(R_EPC), r.label("t.div_zero.fault") + 4);
}

/// abort（0、1 以外的 FIXNUM）：和沒有人掛一樣停機，但 handler 有被呼叫。
/// 七段一樣顯示 cause 和 EPC。
#[test]
fn abort_halts_after_handler() {
    let r = run("(define called 0)\n\
         (define (h c e) (begin (set! called 1) 2))\n\
         (define (main) (let ((old (set-trap-handler 3 h))) (let ((x (div-zero))) x)))");
    let (cause, epc) = r.trap_halt();
    assert_eq!(cause, fix(3));
    assert_eq!(epc, fix(r.label("t.div_zero.fault") as i32));
    assert_eq!(r.global(0), fix(1));
    // 被中斷的 stack 原封不動：7 0 還在上面。
    assert_eq!(r.task_stack(0), fix(0));
    assert_eq!(r.task_stack(1), fix(7));
    let hex = r.m.mem.io.hex.map(|b| b & 0x7F);
    assert_eq!(hex, hex_digits(3, r.label("t.div_zero.fault")));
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

// ---- OS stack 和存放區 ----

/// handler 在 OS stack 上執行（9a）：handler 裡的 SP 在 `0xF800`–`0xFBFF`。
/// 存放區的 SP 是被中斷的程式的 SP，在 task 的 stack 上（`0x10000` 以上）。
/// 回來之後 SP 從存放區讀回：`result` 檢查 stack 上剛好只剩 main 的回傳值。
#[test]
fn handler_runs_on_os_stack() {
    let r = run("(define seen-sp 0)\n(define seen-saved 0)\n\
         (define (h c e) (begin (set! seen-sp (get-sp)) (set! seen-saved (saved-sp)) 0))\n\
         (define (main) (let ((old (set-trap-handler 128 h))) (let ((x (user-trap))) x)))");
    assert_eq!(r.result(), fix(42));
    let sp = r.global(0) >> 3;
    assert!(
        (OS_STACK..OS_STACK_END).contains(&sp),
        "handler SP {sp:#x} not on the OS stack"
    );
    assert_eq!(r.global(1) >> 3, r.saved(R_SP));
    assert!(r.saved(R_SP) > STACK_BASE, "saved SP is on the task stack");
}

/// 出口的 EPC 從存放區讀（9c）：handler 把存放區的 EPC 改成 `t.alt` 再回傳 resume，
/// iret 就回到 `t.alt`，user-trap 回傳 99，不是 42。開機和切換 task 就是用這個方法。
#[test]
fn resume_uses_saved_epc() {
    let r = run("(define (h c e) (begin (redirect) 0))\n\
         (define (main) (let ((old (set-trap-handler 128 h))) (let ((x (user-trap))) x)))");
    assert_eq!(r.result(), fix(99));
}

/// 出口把 GB 換回存放區的值（9b、9c）：handler 把 GB 改成 0x8000 再回傳 resume，
/// 回來之後 main 讀全域變數 g 還是 5。沒換回來的話讀到 0，回傳 42。
#[test]
fn exit_restores_gb() {
    let r = run("(define g 5)\n\
         (define (h c e) (begin (clobber-gb) 0))\n\
         (define (main) (let ((old (set-trap-handler 128 h))) (let ((x (user-trap))) (+ x g))))");
    assert_eq!(r.result(), fix(47));
    assert_eq!(r.reg(Sysreg::Gb), r.label("e2e.globals"));
}

/// 出口把 HP、HL 換回存放區的值（9c）：handler 裡 `cons` 了一格（8 bytes），
/// 回來之後 HP 和 handler 沒有 `cons` 時一樣。handler 本來就不能配置記憶體（第 9 題），
/// 這裡只是用 `cons` 改 HP，確認出口會蓋掉它。
#[test]
fn exit_restores_hp() {
    let prog = |body: &str| {
        format!(
            "(define (h c e) {body})\n\
             (define (main) (let ((old (set-trap-handler 128 h))) (let ((x (user-trap))) x)))"
        )
    };
    let plain = run(&prog("0"));
    let alloc = run(&prog("(let ((p (cons 1 2))) 0)"));
    assert_eq!(plain.result(), fix(42));
    assert_eq!(alloc.result(), fix(42));
    assert_eq!(alloc.reg(Sysreg::Hp), plain.reg(Sysreg::Hp));
    assert_eq!(alloc.reg(Sysreg::Hp), alloc.saved(R_HP));
    assert_eq!(alloc.reg(Sysreg::Hl), HEAP.1);
}
