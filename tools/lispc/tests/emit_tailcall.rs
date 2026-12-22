//! emit 的 tail call：手建 `lir::Program`，經過 `lispc::codegen::emit`，接在
//! `tools/lispc/rt/handlers.asm`（trap 向量表）後面用 `asm::assemble` 組譯，
//! 放進模擬器跑到 `halt`，讀 operand stack 頂端的值。
//!
//! 為什麼手建 LIR：MIR → LIR 的 `mir::Term::TailCall` 還沒寫（`lir/lower.rs` 的 `term`
//! 走到 `todo!()`），從原始碼走不到 emit 的 `Term::TailCall`。原始碼層的 tail call 測試
//! 在 `e2e.rs`，先 ignore。
//!
//! 答案照 docs/lispc/optimization.md「tail call」和 docs/slm32-v0.2.4.toml 手算。

use emu::machine::Machine;
use emu::run::{Step, step};
use isa::Sysreg;
use lispc::backend::hir::PrimOpKind as K;
use lispc::backend::lir::{Block, Callee, Expr, Func, Place, Program, Stmt, Term};

/// SP 的 reset 值（docs/slm32-v0.2.4.toml「Reset」）。
const STACK_BASE: u32 = 0x0001_0000;
/// trap 向量表和 `rt.dispatch`，一律放在組譯輸入的最前面（負責人 12/21 決定），和 e2e.rs 一樣。
const RT_HANDLERS: &str = include_str!("../rt/handlers.asm");
/// handlers.asm 的 `rt.trap.halt` 查的七段碼表。組譯時放在最後面，不能緊接在 handlers.asm 後面
/// （reset 跳到 `lisp.start`，會跑進表裡）。
const RT_HEX7SEG: &str = include_str!("../rt/hex7seg.asm");
const MAX_STEPS: u32 = 200_000;
/// 給 `makeclosure` 用的 heap，和 e2e.rs 一樣。
const HEAP: (u32, u32) = (0x0001_4000, 0x0001_8000);
/// stack 有沒有一直長的界線：最深的 `SP` 不能超過 reset 值加這麼多位元組（64 格）。
/// 這些測試的程式不做 tail call 的話，每一圈至少多 5 格（參數加 4 格 metadata），
/// 跑 1000 圈遠超過 64 格；做了的話深度固定，只有幾個 frame。
const STACK_BOUND: u32 = 64 * 4;

const ASM_SUB: &str = "t.sub:\n        ldarg 0\n        ldarg 1\n        fxsub\n        ret\n";

fn fix(n: i32) -> u32 {
    (n << 3) as u32
}
const NIL: u32 = 0b110;
const TRUE: u32 = (1 << 3) | 0b110;

// ---- 建 LIR 的小工具 ----

fn int(n: i32) -> Expr {
    Expr::Int(n)
}
fn arg(i: u8) -> Expr {
    Expr::Arg(i)
}
fn sub(a: Expr, b: Expr) -> Expr {
    Expr::Prim(K::Sub, vec![a, b])
}
fn add(a: Expr, b: Expr) -> Expr {
    Expr::Prim(K::Add, vec![a, b])
}
fn lt(a: Expr, b: Expr) -> Expr {
    Expr::Prim(K::Lt, vec![a, b])
}
fn blk(stmts: Vec<Stmt>, term: Term) -> Block {
    Block { stmts, term }
}
fn ret(e: Expr) -> Block {
    blk(vec![], Term::Return(e))
}
fn tail(callee: Callee, args: Vec<Expr>) -> Block {
    blk(vec![], Term::TailCall(callee, args))
}
fn func(name: &str, n_args: u8, n_slots: u8, blocks: Vec<Block>) -> Func {
    Func {
        name: name.to_string(),
        n_args,
        n_slots,
        blocks: blocks.into_iter().enumerate().collect(),
    }
}
/// `init` 只回傳 `#nil`，沒有全域變數。`main` 用名字找。
fn program(funcs: Vec<Func>, externs: &[&str]) -> (Program, usize) {
    let entry = funcs
        .iter()
        .position(|f| f.name == "main")
        .expect("no main");
    let p = Program {
        funcs,
        init: func("init", 0, 0, vec![ret(Expr::Nil)]),
        externs: externs.iter().map(|s| s.to_string()).collect(),
        n_globals: 0,
    };
    (p, entry)
}

// ---- 跑 ----

struct Outcome {
    top: u32,
    /// 跑的過程中 `SP` 最大的值（stack 往上長）。
    max_sp: u32,
}

fn run(p: &Program, entry: usize, extra_asm: &str, heap: bool) -> Outcome {
    let asm_src = format!("{}\n{extra_asm}", lispc::codegen::emit("tail", p, entry));
    let assembled = asm::assemble(&[
        ("handlers.asm".to_string(), RT_HANDLERS.to_string()),
        ("tail.s".to_string(), asm_src.clone()),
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
    for r in [Sysreg::Hp, Sysreg::Hl, Sysreg::Env] {
        m.reg.write(r, 0);
    }
    if heap {
        m.reg.write(Sysreg::Hp, HEAP.0);
        m.reg.write(Sysreg::Hl, HEAP.1);
    }

    let mut max_sp = 0;
    let mut halted = false;
    for _ in 0..MAX_STEPS {
        let result = step(
            &mut m,
            &mut None::<std::io::Sink>,
            &mut None,
            false,
            &mut 0,
            &mut |_, _| {},
        );
        if let Ok(sp) = m.reg.read(Sysreg::Sp) {
            max_sp = max_sp.max(sp);
        }
        match result {
            Ok(Step::Continue) => {}
            Ok(Step::Halt) => {
                halted = true;
                break;
            }
            Ok(_) => panic!("stopped without halt at pc={:#x}\n{asm_src}", m.pc),
            Err(e) => panic!("emulator error at pc={:#x}: {e}\n{asm_src}", m.pc),
        }
    }
    assert!(halted, "no halt in {MAX_STEPS} steps\n{asm_src}");
    // rt.trap.halt 先寫七段才 halt，所以 PC 落在它和下一段 rt.set_trap_handler 之間。
    let trap_halt =
        assembled.labels["rt.trap.halt"][0].1..assembled.labels["rt.set_trap_handler"][0].1;
    check_halt(&mut m, trap_halt, &asm_src);
    let sp = m.reg.read(Sysreg::Sp).expect("SP unset");
    let top = m.mem.peek_u32(sp - 4).expect("cannot read stack top");
    Outcome { top, max_sp }
}

/// 停在 `trap_halt`（handlers.asm 的 `rt.trap.halt` 那一段）就是沒有掛 handler 的 trap。
fn check_halt(m: &mut Machine, trap_halt: std::ops::Range<u32>, asm_src: &str) {
    if trap_halt.contains(&m.pc) {
        panic!(
            "trapped: pc={:#x} CAUSE={:?} EPC={:?}\n{asm_src}",
            m.pc,
            m.reg.read(Sysreg::Cause),
            m.reg.read(Sysreg::Epc)
        );
    }
    let sp = m.reg.read(Sysreg::Sp).expect("SP unset");
    assert_eq!(
        sp,
        STACK_BASE + 4,
        "stack should hold exactly main's result\n{asm_src}"
    );
}

fn assert_bounded(o: &Outcome) {
    assert!(
        o.max_sp <= STACK_BASE + STACK_BOUND,
        "stack grew to {:#x} (limit {:#x})",
        o.max_sp,
        STACK_BASE + STACK_BOUND
    );
}

// ---- 最外層的函式：`tailcall tail.fnN, n` ----

/// `main` 在最後一步呼叫 `(sub 10 3)`：參數由右到左 push，`ldarg 0` 拿到 10。
/// 順序反了得 −7。`main` 自己 0 個參數，換成 2 個參數的 frame。
#[test]
fn tailcall_func_arg_order() {
    let (p, e) = program(
        vec![
            func("sub", 2, 0, vec![ret(sub(arg(0), arg(1)))]),
            func(
                "main",
                0,
                0,
                vec![tail(Callee::Func(0), vec![int(10), int(3)])],
            ),
        ],
        &[],
    );
    assert_eq!(run(&p, e, "", false).top, fix(7));
}

/// 3 個參數的函式在最後一步呼叫 1 個參數的函式（參數區變小），
/// 呼叫它的 `main` 不在最後一步，回來之後還要 `+ 0`：
/// `ret` 要把整個參數區收掉，`main` 的 stack 才對得上。(10 − 3) − 2 = 5。
#[test]
fn tailcall_func_fewer_args() {
    let (p, e) = program(
        vec![
            func("id", 1, 0, vec![ret(arg(0))]),
            func(
                "three",
                3,
                0,
                vec![tail(
                    Callee::Func(0),
                    vec![sub(sub(arg(0), arg(1)), arg(2))],
                )],
            ),
            func(
                "main",
                0,
                0,
                vec![ret(add(
                    int(0),
                    Expr::Call(Callee::Func(1), vec![int(10), int(3), int(2)]),
                ))],
            ),
        ],
        &[],
    );
    assert_eq!(run(&p, e, "", false).top, fix(5));
}

/// 反過來：1 個參數的函式在最後一步呼叫 3 個參數的函式（參數區變大）。
/// `(three x 3 2)` = (x − 3) − 2，x = 10 得 5；參數順序反了得 2 − 3 − 10 = −11。
#[test]
fn tailcall_func_more_args() {
    let (p, e) = program(
        vec![
            func("three", 3, 0, vec![ret(sub(sub(arg(0), arg(1)), arg(2)))]),
            func(
                "one",
                1,
                0,
                vec![tail(Callee::Func(0), vec![arg(0), int(3), int(2)])],
            ),
            func(
                "main",
                0,
                0,
                vec![ret(add(int(0), Expr::Call(Callee::Func(1), vec![int(10)])))],
            ),
        ],
        &[],
    );
    assert_eq!(run(&p, e, "", false).top, fix(5));
}

/// 有 local slot 的函式（`enter 2`）在最後一步呼叫：參數從 slot 讀，
/// `tailcall` 要把 slot 一起丟掉。10 − 3 = 7。
#[test]
fn tailcall_from_function_with_slots() {
    let (p, e) = program(
        vec![
            func("sub", 2, 0, vec![ret(sub(arg(0), arg(1)))]),
            func(
                "f",
                0,
                2,
                vec![blk(
                    vec![
                        Stmt::Set(Place::Slot(0), int(10)),
                        Stmt::Set(Place::Slot(1), int(3)),
                    ],
                    Term::TailCall(Callee::Func(0), vec![Expr::Slot(0), Expr::Slot(1)]),
                )],
            ),
            func(
                "main",
                0,
                0,
                vec![ret(add(int(0), Expr::Call(Callee::Func(1), vec![])))],
            ),
        ],
        &[],
    );
    assert_eq!(run(&p, e, "", false).top, fix(7));
}

/// even?／odd? 互相在最後一步呼叫 1001 圈，答案是 `#nil`（1001 是奇數）。
/// 另外看 stack 最深到哪：做了 tail call 的話深度固定。
/// min 版把其他函式的 tail call 編成 `call` 加 `ret`，stack 本來就會長，所以不跑這個測試。
#[cfg(not(feature = "min-profile"))]
#[test]
fn mutual_tailcall_stack_bounded() {
    let parity = |name: &str, other: usize, at_zero: Expr| {
        func(
            name,
            1,
            0,
            vec![
                blk(vec![], Term::Branch(lt(arg(0), int(1)), 1, 2)),
                ret(at_zero),
                tail(Callee::Func(other), vec![sub(arg(0), int(1))]),
            ],
        )
    };
    let (p, e) = program(
        vec![
            parity("even", 1, Expr::True),
            parity("odd", 0, Expr::Nil),
            func(
                "main",
                0,
                0,
                vec![ret(Expr::Call(Callee::Func(0), vec![int(1001)]))],
            ),
        ],
        &[],
    );
    let o = run(&p, e, "", false);
    assert_eq!(o.top, NIL);
    assert_bounded(&o);

    let (p, e) = program(
        vec![
            parity("even", 1, Expr::True),
            parity("odd", 0, Expr::Nil),
            func(
                "main",
                0,
                0,
                vec![ret(Expr::Call(Callee::Func(0), vec![int(1000)]))],
            ),
        ],
        &[],
    );
    assert_eq!(run(&p, e, "", false).top, TRUE);
}

// ---- extern：`tailcall <label>, n` ----

/// `main` 在最後一步呼叫 extern `(sub 10 3)`：label 要對到 `externs[0]`，參數順序同上。
#[test]
fn tailcall_extern() {
    let (p, e) = program(
        vec![func(
            "main",
            0,
            0,
            vec![tail(Callee::Extern(0), vec![int(10), int(3)])],
        )],
        &["t.sub"],
    );
    assert_eq!(run(&p, e, ASM_SUB, false).top, fix(7));
}

// ---- closure：參數由右到左，再 push closure，`tailcallc n` ----

/// 最後一步呼叫 closure：lambda 抓一個 `k = 2`，算 (a − b) − k。
/// (10 − 3) − 2 = 5；參數順序反了得 3 − 10 − 2 = −9。
/// closure 要在參數之後 push（stack 頂端），`tailcallc` 才拿得到。
#[test]
fn tailcallc_arg_order_and_env() {
    let (p, e) = program(
        vec![
            func(
                "lam",
                2,
                0,
                vec![ret(sub(sub(arg(0), arg(1)), Expr::Cap(0)))],
            ),
            func(
                "main",
                0,
                0,
                vec![tail(
                    Callee::Closure(Box::new(Expr::MakeClosure(0, vec![int(2)]))),
                    vec![int(10), int(3)],
                )],
            ),
        ],
        &[],
    );
    assert_eq!(run(&p, e, "", true).top, fix(5));
}

/// 呼叫者的 `ENV` 要在回來之後還原：`outer`（抓 m = 100）不在最後一步呼叫 `mid`，
/// `mid`（抓 1）在最後一步呼叫 `inner`（抓 k = 10，算 k − x）。
/// `outer` 回來之後才讀 `ldenv 0`：(10 − 3) + 100 = 107。
/// 如果 `tailcallc` 把 `inner` 的 environment 留給 `outer`，會讀到 10，得 17。
#[test]
fn tailcallc_restores_caller_env() {
    let (p, e) = program(
        vec![
            func("inner", 1, 0, vec![ret(sub(Expr::Cap(0), arg(0)))]),
            func(
                "mid",
                0,
                0,
                vec![tail(
                    Callee::Closure(Box::new(Expr::MakeClosure(0, vec![int(10)]))),
                    vec![int(3)],
                )],
            ),
            func(
                "outer",
                0,
                0,
                vec![ret(add(
                    Expr::Call(
                        Callee::Closure(Box::new(Expr::MakeClosure(1, vec![int(1)]))),
                        vec![],
                    ),
                    Expr::Cap(0),
                ))],
            ),
            func(
                "main",
                0,
                0,
                vec![ret(add(
                    int(0),
                    Expr::Call(
                        Callee::Closure(Box::new(Expr::MakeClosure(2, vec![int(100)]))),
                        vec![],
                    ),
                ))],
            ),
        ],
        &[],
    );
    assert_eq!(run(&p, e, "", true).top, fix(107));
}

// ---- 自己呼叫自己：新參數全部算完，從 `starg 0` 寫回，`jmp` 到 `enter` 之後 ----

/// `(sum n acc)`：n < 1 回傳 acc，不然 `(sum (- n 1) (+ acc n))`。
/// 1 + 2 + … + 10 = 55。
#[test]
fn self_tailcall_sum() {
    let (p, e) = program(vec![sum_fn(0), sum_main(10)], &[]);
    assert_eq!(run(&p, e, "", false).top, fix(55));
}

/// 同一個函式跑 2000 圈：1 + … + 2000 = 2001000，stack 深度固定。
/// optimization.md 說自己呼叫自己只用 `starg`、`jmp`，min 版也一樣，所以兩種設定都跑。
#[test]
fn self_tailcall_stack_bounded() {
    let (p, e) = program(vec![sum_fn(0), sum_main(2000)], &[]);
    let o = run(&p, e, "", false);
    assert_eq!(o.top, fix(2_001_000));
    assert_bounded(&o);
}

/// 有 local slot 的函式呼叫自己：local 在跳回去之後還能用。
/// 注意：這個測試分不出跳到 `enter` 前面還是後面。`enter` 是 `SP = FP + 16 + 4n`、把 local 清成 NIL，
/// 每圈重跑也不會讓 stack 變深，只是多做 n 次寫入。
/// 每圈先把 n − 1 寫進 slot 0，再用 slot 0 當新的 n。答案同上，stack 深度固定。
#[test]
fn self_tailcall_with_slot() {
    let (p, e) = program(vec![sum_fn(1), sum_main(2000)], &[]);
    let o = run(&p, e, "", false);
    assert_eq!(o.top, fix(2_001_000));
    assert_bounded(&o);
}

/// 新參數要全部算完才開始覆寫：`(swap a b n)` n < 1 回傳 a − b，
/// 不然 `(swap b a (- n 1))`。(10, 3, 3) → (3, 10, 2) → (10, 3, 1) → (3, 10, 0)，得 −7。
/// 算一個寫一個的話，第二個參數讀到已經改成 3 的 a，得 0。
#[test]
fn self_tailcall_swaps_args() {
    let (p, e) = program(
        vec![
            func(
                "swap",
                3,
                0,
                vec![
                    blk(vec![], Term::Branch(lt(arg(2), int(1)), 1, 2)),
                    ret(sub(arg(0), arg(1))),
                    tail(Callee::SelfFn, vec![arg(1), arg(0), sub(arg(2), int(1))]),
                ],
            ),
            func(
                "main",
                0,
                0,
                vec![ret(add(
                    int(0),
                    Expr::Call(Callee::Func(0), vec![int(10), int(3), int(3)]),
                ))],
            ),
        ],
        &[],
    );
    assert_eq!(run(&p, e, "", false).top, fix(-7));
}

/// `sum` 的 LIR。`n_slots` 是 0 時直接用參數；是 1 時每圈先把 n − 1 存進 slot 0。
fn sum_fn(n_slots: u8) -> Func {
    let (stmts, next_n) = if n_slots == 0 {
        (vec![], sub(arg(0), int(1)))
    } else {
        (
            vec![Stmt::Set(Place::Slot(0), sub(arg(0), int(1)))],
            Expr::Slot(0),
        )
    };
    func(
        "sum",
        2,
        n_slots,
        vec![
            blk(stmts, Term::Branch(lt(arg(0), int(1)), 1, 2)),
            ret(arg(1)),
            tail(Callee::SelfFn, vec![next_n, add(arg(1), arg(0))]),
        ],
    )
}

fn sum_main(n: i32) -> Func {
    func(
        "main",
        0,
        0,
        vec![ret(add(
            int(0),
            Expr::Call(Callee::Func(0), vec![int(n), int(0)]),
        ))],
    )
}
