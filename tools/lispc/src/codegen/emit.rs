use std::{collections::HashMap, fmt::Write as _};

use crate::backend::{
    hir::PrimOpKind::{self},
    lir::{self, Callee},
};

pub fn emit(filename: &str, p: &lir::Program, entry: usize) -> String {
    let mut e = Emitter {
        p,
        filename,
        out: String::new(),
        cur: String::new(),
        pool: Vec::new(),
        pool_ix: HashMap::new(),
    };

    e.runtime(entry);
    e.func(&p.init, &format!("{filename}.init"));
    for (i, f) in p.funcs.iter().enumerate() {
        e.func(f, &format!("{filename}.fn{i}"));
    }
    e.globals();
    e.consts();

    e.out
}

struct Emitter<'a> {
    p: &'a lir::Program,
    filename: &'a str,
    out: String,
    /// 目前正在輸出的函式的 label
    cur: String,
    /// 常數池裡的 tagged word，索引就是 label 編號
    pool: Vec<i32>,
    /// 同樣的值只放一次
    pool_ix: HashMap<i32, usize>,
}

impl<'a> Emitter<'a> {
    fn inst(&mut self, s: impl AsRef<str>) {
        let _ = writeln!(self.out, "        {}", s.as_ref());
    }

    fn label(&mut self, l: &str) {
        let _ = writeln!(self.out, "{l}:");
    }

    fn runtime(&mut self, entry: usize) {
        let filename = self.filename;
        self.label(&format!("{filename}.start"));
        self.inst(format!("pushraw {filename}.globals"));
        self.inst("wrreg gb");
        self.inst(format!("call {filename}.init, 0"));
        self.inst("drop");
        self.inst(format!("call {filename}.fn{entry}, 0"));
        self.inst("halt");
    }

    fn globals(&mut self) {
        let filename = self.filename;
        self.inst(format!(".word {}", self.p.n_globals));
        self.label(&format!("{filename}.globals"));
        self.inst(
            (0..self.p.n_globals)
                .map(|_| ".word 22")
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }

    fn consts(&mut self) {
        for id in 0..self.pool.len() {
            let v = self.pool[id];
            self.label(&format!("{}.k{id}", self.filename));
            self.inst(format!(".word {v}"))
        }
    }

    fn load_pool(&mut self, word: i32) {
        let n = *self.pool_ix.entry(word).or_insert_with(|| {
            self.pool.push(word);
            self.pool.len() - 1
        });
        self.inst(format!("load_abs {}.k{n}", self.filename));
    }

    fn push_call(&mut self, callee: &lir::Callee, args: &[lir::Expr]) -> usize {
        for a in args.iter().rev() {
            self.expr(a);
        }
        if let lir::Callee::Closure(c) = callee {
            self.expr(c);
        }
        args.len()
    }

    fn func(&mut self, f: &lir::Func, label: &str) {
        self.label(label);
        self.cur = label.to_string();

        if f.n_slots > 0 {
            self.inst(format!("enter {}", f.n_slots));
        }
        for (k, (bi, b)) in f.blocks.iter().enumerate() {
            let next = f.blocks.get(k + 1).map(|(n, _)| *n);
            self.label(&format!("{label}.b{bi}"));
            for s in &b.stmts {
                self.stmt(s);
            }
            self.term(&b.term, label, next);
        }
    }

    fn stmt(&mut self, s: &lir::Stmt) {
        match s {
            lir::Stmt::Set(i, e) => {
                self.expr(e);
                match i {
                    lir::Place::Arg(i) => self.inst(format!("starg {i}")),
                    lir::Place::Slot(i) => self.inst(format!("stlocal {i}")),
                    lir::Place::Global(i) => self.inst(format!("stglobal {i}")),
                }
            }
            lir::Stmt::Eval(e) => {
                self.expr(e);
                self.inst("drop");
            }
            lir::Stmt::LetWord { hi, lo, addr } => {
                self.expr(addr);
                self.inst("fixraw");
                self.inst("load_32");
                self.inst("dup");

                // hi part
                self.inst("pushraw 16");
                self.inst("rshr");
                self.inst("rawfix");
                self.inst(format!("stlocal {hi}"));

                // lo part
                self.inst("pushraw 0xFFFF");
                self.inst("rand");
                self.inst("rawfix");
                self.inst(format!("stlocal {lo}"));
            }
        }
    }

    fn term(&mut self, t: &lir::Term, label: &str, next: Option<usize>) {
        match t {
            lir::Term::Return(e) => {
                self.expr(e);
                self.inst("ret");
            }
            lir::Term::Jump { target, moves } => {
                for (_, arg) in moves {
                    self.expr(arg);
                }
                for (idx, _) in moves.iter().rev() {
                    self.inst(format!("stlocal {idx}"));
                }
                if let Some(next) = next
                    && *target == next
                {
                } else {
                    self.inst(format!("jmp {}.b{}", label, target));
                }
            }
            lir::Term::Branch(cond, then, else_) => {
                self.expr(cond);
                if let Some(next) = next
                    && *then == next
                {
                    self.inst(format!("brnil {}.b{}", label, else_));
                } else if let Some(next) = next
                    && *else_ == next
                {
                    self.inst(format!("brtrue {}.b{}", label, then));
                } else {
                    self.inst(format!("brtrue {}.b{}", label, then));
                    self.inst(format!("jmp {}.b{}", label, else_));
                }
            }
            lir::Term::TailCall(callee, args) => match callee {
                lir::Callee::SelfFn => {
                    for a in args.iter().rev() {
                        self.expr(a);
                    }
                    for i in 0..args.len() {
                        self.inst(format!("starg {i}"));
                    }
                    self.inst(format!("jmp {}.b0", self.cur))
                }

                _ => {
                    if cfg!(feature = "min-profile") {
                        let args_len = self.push_call(callee, args);
                        match callee {
                            lir::Callee::Func(funcid) => self
                                .inst(format!("call {}.fn{}, {}", self.filename, funcid, args_len)),
                            lir::Callee::Extern(eid) => {
                                self.inst(format!("call {}, {}", self.p.externs[*eid], args_len));
                            }
                            lir::Callee::Closure(_) => self.inst(format!("callc {}", args_len)),
                            lir::Callee::SelfFn => unreachable!(),
                        }
                        self.inst("ret");
                    } else {
                        let n = self.push_call(callee, args);
                        match callee {
                            lir::Callee::Func(f) => {
                                self.inst(format!("tailcall {}.fn{f}, {n}", self.filename))
                            }
                            lir::Callee::Extern(e) => {
                                let l = &self.p.externs[*e];
                                self.inst(format!("tailcall {l}, {n}"))
                            }
                            lir::Callee::Closure(_) => self.inst(format!("tailcallc {n}")),
                            lir::Callee::SelfFn => unreachable!(),
                        }
                    }
                }
            },
        }
    }

    fn expr(&mut self, e: &lir::Expr) {
        let filename = self.filename;
        match e {
            lir::Expr::Prim(op, args) => {
                for a in args {
                    self.expr(a);
                }
                self.prim(*op);
            }
            lir::Expr::Int(v) if (-32768..=32767).contains(v) => self.inst(format!("pushi {v}")),
            lir::Expr::Slot(id) => self.inst(format!("ldlocal {id}")),
            lir::Expr::Arg(id) => self.inst(format!("ldarg {id}")),
            lir::Expr::Nil => self.inst("pushnil"),
            lir::Expr::True => self.inst("pusht"),
            lir::Expr::Int(v) => self.load_pool(v << 3),
            lir::Expr::Call(callee, args) => {
                let args_len = self.push_call(callee, args);

                match callee {
                    Callee::Func(funcid) => {
                        self.inst(format!("call {filename}.fn{}, {}", funcid, args_len))
                    }
                    Callee::Extern(eid) => {
                        self.inst(format!("call {}, {}", self.p.externs[*eid], args_len));
                    }
                    Callee::SelfFn => self.inst(format!("call {}, {}", self.cur, args_len)),
                    Callee::Closure(_) => self.inst(format!("callc {}", args_len)),
                }
            }
            lir::Expr::Cap(i) => self.inst(format!("ldenv {i}")),
            lir::Expr::Global(i) => self.inst(format!("ldglobal {i}")),
            lir::Expr::MakeClosure(f, caps) => {
                if caps.is_empty() {
                    self.inst("pushnil");
                } else {
                    for c in caps {
                        self.expr(c);
                    }

                    self.inst(format!("makeenv {}", caps.len()));
                }

                self.inst(format!("makeclosure {filename}.fn{f}"))
            }
            lir::Expr::Char(char) => {
                let char = *char as u32;
                if char <= 0x7fff {
                    self.inst(format!("pushi {char}"));
                    self.inst("settag char")
                } else {
                    self.load_pool((char << 3 | 0b100) as i32)
                }
            }
        }
    }

    fn prim(&mut self, op: PrimOpKind) {
        use PrimOpKind as K;
        match op {
            K::Cons => self.inst("cons"),
            K::Car => self.inst("car"),
            K::Cdr => self.inst("cdr"),
            K::SetCar => self.inst("rplaca"),
            K::SetCdr => self.inst("rplacd"),
            K::Add => self.inst("fxadd"),
            K::Sub => self.inst("fxsub"),
            K::Lt => self.inst("fxlt"),
            K::Le => self.inst("fxle"),
            K::Gt => self.inst("fxgt"),
            K::Ge => self.inst("fxge"),
            K::Neg => self.inst("fxneg"),
            K::Eq => self.inst("eq"),
            K::NumEq => self.inst("fxeq"),
            K::Not | K::IsNull => {
                self.inst("pushnil");
                self.inst("eq")
            }
            K::LogAnd => self.inst("rand"),
            K::LogIor => self.inst("ror"),
            K::LogXor => self.inst("rxor"),
            K::IsPair => self.inst("tagp cons"),
            K::IsFixnum => self.inst("tagp fixnum"),
            K::IsChar => self.inst("tagp char"),
            K::IsProcedure => self.inst("tagp closure"),
            K::VectorRef => self.inst("objref"),
            K::VectorSet => self.inst("objset"),
            K::VectorLength => self.inst("objlen"),
            K::CharToInteger => self.inst("settag fixnum"),
            K::IntegerToChar => self.inst("settag char"),
            K::Mul => self.inst("fxmul"),
            K::Div => self.inst("fxdiv"),
            K::Mod => self.inst("fxmod"),

            K::Shl => {
                self.inst("fixraw");
                self.inst("rshl")
            }
            K::Shr => {
                self.inst("fixraw");
                self.inst("rsar");
                self.inst("settag fixnum")
            }
            K::MemRef => {
                self.inst("fixraw");
                self.inst("load_32");
                self.inst("rawfix");
            }
            K::MemHi => {
                self.inst("fixraw");
                self.inst("load_32");
                self.inst("pushraw 16");
                self.inst("rshr");
                self.inst("rawfix")
            }
            K::MemLo => {
                self.inst("fixraw");
                self.inst("load_32");
                self.inst("pushraw 0xFFFF");
                self.inst("rand");
                self.inst("rawfix")
            }
            K::MemSet => {
                self.inst("fixraw");
                self.inst("swap");
                self.inst("fixraw");
                self.inst("swap");
                self.inst("store_32");
                self.inst("pushnil");
            }
            K::MemSet2 => {
                self.inst("fixraw");
                self.inst("pushraw 0xffff");
                self.inst("rand"); // addr hi lo16
                self.inst("swap");
                self.inst("fixraw");
                self.inst("pushraw 16");
                self.inst("rshl"); // addr lo16 hi<<16
                self.inst("ror"); // addr word
                self.inst("swap");
                self.inst("fixraw");
                self.inst("swap"); // addr' word
                self.inst("store_32");
                self.inst("pushnil");
            }
        }
    }
}
