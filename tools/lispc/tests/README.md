# Lisp compiler 的測試

這個資料夾放 Lisp compiler（lispc）的測試。compiler 本身在 `../src/`。設計見 [docs/lispc/](../../../docs/lispc/README.md)。

```bash
cd tools
cargo test -p lispc                                   # 全部（ignore 的不跑）
cargo test -p lispc --test parse                      # 只跑讀取
cargo test -p lispc --test resolve                    # 只跑名字解析
cargo test -p lispc --test assign_conv                # 只跑 assignment conversion
cargo test -p lispc --test mir_lower                  # 只跑 HIR → MIR
cargo test -p lispc --test e2e                        # 只跑端到端
cargo test -p lispc --test e2e -- --ignored           # 只跑 lispc 還沒寫到、先 ignore 的端到端
cargo test -p lispc --test emit_tailcall              # 只跑手建 LIR 的 tail call
cargo test -p lispc --no-fail-fast --features min-profile   # min 版的 tail call（call 加 ret）
cargo test -p lispc --test cli                        # 只跑執行檔：程式名和檔名的檢查
```

除了 `cli.rs`，測試直接呼叫函式庫，不經過執行檔：

| 檔案 | 測哪一步 | 呼叫的函式 |
| --- | --- | --- |
| `parse.rs` | 讀取：lexer 加 parser | `lispc::frontend::parse` |
| `resolve.rs` | 名字解析：AST 變成 HIR | `lispc::backend::lower_to_hir` |
| `assign_conv.rs` | assignment conversion：被抓又被 `set!` 的變數放進盒子 | `lispc::backend::lower_to_hir`（這個 pass 在裡面跑） |
| `mir_lower.rs` | HIR → MIR：ANF、block 參數、計算順序 | `lispc::backend::lower_to_hir`，再 `lispc::backend::mir::lower_program`（不經過還是 `todo!()` 的 `lower_to_mir`） |
| `e2e.rs` | 端到端：原始碼經過整個 lispc、接在 `../rt/handlers.asm` 後面組譯、在模擬器上跑。沒有掛 handler 的 trap 停在 handlers.asm 的 `rt.trap.halt` 那一段（先寫七段才 `halt`，所以 PC 在 `rt.trap.halt` 和 `rt.set_trap_handler` 之間），harness 用這個範圍分辨 trap 和正常結束。`rt_make_vector_*` 照 codegen.md 的規定，把 `../rt/make_vector.asm` 接在 lispc 的輸出後面一起組譯，用 `extern` 呼叫。`rt_*` 的其他測試用同樣的方法測 `../rt/math.asm`、`io.asm`、`fb.asm`：每個函式的一般情況和邊界（`abs` 的最小 FIXNUM、`isqrt` 的最大 FIXNUM、`fb-addr` 的最後一個字）、會 trap 的情況和 `CAUSE`，`read-sw` 開機前設模擬器的 `SW`，`fb-fill` 讀模擬器背面的 frame buffer。`xorshift` 的答案另外用 Python 在無號的 29 位元上算，沒有用 rt 裡 tag 的寫法。模擬器的 `KEY` 一律是沒按，所以 `key1-down?` 只測了 `#nil`；`debug-out` 印出來的字沒有測 | `lispc::frontend::parse` → `lower_to_hir` → `lower_to_mir` → `lower_to_lir` → `lispc::codegen::emit`，再 `asm::assemble`、`emu::run::step` |
| `rt_handlers.rs` | `../rt/handlers.asm`：向量表、`rt.dispatch`（存放區、OS stack、出口）、`rt.trap.halt`（七段）、`rt.set_trap_handler`。照它開頭的說明，handlers.asm 放最前面、lispc 的輸出接在後面、製造 fault 和讀寫存放區的手寫函式再來，`../rt/hex7seg.asm` 放最後，一起組譯。測：版面（`rt.dispatch` 在 516；存放區第 i 格在 `rt.saved_sp + 4i`，TVEC、CAUSE 兩格空著，整塊在 `0x10000` 以下；`lisp.start` 就是 lispc 輸出的開頭；存放區、`rt.handlers`、`rt.hex7seg` 排在哪裡不檢查）；沒有人掛時停在 `rt.trap.halt` 那一段的 `halt`，SP 在 OS stack（`0xF800`）上，頂端是 cause、下面是 epc（都是 FIXNUM），出錯那條指令的運算元原封不動留在存放區的 SP 下面；進來時存放區存下 FP、HP、HL、ENV、EPC、GB（raw 值），TVEC、CAUSE 兩格維持 0；停機時七段 HEX5、HEX4 是 cause，HEX3–HEX0 是 EPC 的低 16 位元（十六進位，答案用每個數字亮哪幾段在測試裡另外算，只比 bit 0–6，小數點 bit 7 os.md 沒有定），TYPE_ERROR、`trap user`（`80`）和 abort 三種；`set-trap-handler` 第一次回傳 `#nil`、第二次回傳上一個 closure，cause 1 和 128 可以掛，0 和 129 在 `ldarg 255` 觸發 BOUNDS（EPC 是那條 `ldarg`），handler 不是 closure 或 `#nil` 在 `car` 觸發 TYPE_ERROR，這兩種的 handler 回傳 skip 時 `set-trap-handler` 回傳 `#nil`，cause 不是 FIXNUM 在 `fxlt` 觸發 TYPE_ERROR；回傳 0（resume）時 `trap user` 回到下一條、handler 收到 cause 128 和 EPC；回傳 1（skip）時跳過出錯的 `fxdiv`，但對 `trap user` 和 vblank（cause >= 16）跟 resume 一樣、不多跳一條；回傳 2 和非 FIXNUM（`#t`、`#nil`）時 abort，handler 跑過再停機；拿掉的 handler 不會被呼叫；抓了變數的 lambda 當 handler，回來之後被中斷的 closure 的 ENV 有恢復；handler 裡出錯是 double fault；vblank（cause 16）打開 IE 之後 handler 有跑；handler 在 OS stack（`0xF800`–`0xFBFF`）上執行，存放區的 SP 在 task 的 stack 上；handler 改了存放區的 EPC，iret 就回到改過的位址（開機和切換 task 用的方法）；skip 加 4 的是存放區的 EPC，`trap user` 時不加；出口把 GB 換回來（handler 把 GB 改掉之後 main 還讀得到全域變數）、把 HP 換回存放區的值（handler 裡 `cons` 過，回來的 HP 和沒有 `cons` 時一樣） | `lispc::frontend::parse` → … → `lispc::codegen::emit`，再 `asm::assemble`（三個檔案）、`emu::run::step` |
| `emit_tailcall.rs` | emit 的 tail call：手建 LIR，接在 `../rt/handlers.asm` 後面組譯、在模擬器上跑，另外看 stack 最深到哪 | `lispc::codegen::emit`，再 `asm::assemble`、`emu::run::step` |
| `cli.rs` | 執行檔：程式名從檔名來、不合 label 規則的檔名報錯。這兩件事寫在 `main.rs`，函式庫的 `compile` 不做，所以要跑執行檔 | `lispc` 執行檔（`CARGO_BIN_EXE_lispc`），輸出再給 `asm::assemble` |
| `common/mod.rs` | 共用的小工具：位元組位置換成行號、把 AST 印成字串 | — |

答案都是照 `docs/lispc/` 的文件手算的，沒有拿 lispc 的輸出當答案。

## 怎麼比

- **讀取成功的測試**：`common::show_program` 把 AST 印成一行一個最外層定義的字串，和手寫的答案比。印的樣子和原始碼很像，只差兩處，讓樹的形狀看得出來：呼叫 `(f x)` 印成 `(app f x)`，字元 `#\A` 印成 `(char 65)`。parser 放棄的節點印成 `<error>`。
- **讀取出錯的測試**：只比「哪幾行有錯」，用集合比，不比訊息的文字和欄位，和 asm 的 judge 一樣。錯的那一行前後各放一行正確的定義，確認錯誤恢復之後不會多報。
- **名字解析的測試**：只看錯誤，不看 HIR 的形狀，因為 HIR 還在改。每個例子都先確定讀取沒有錯，所以錯誤一定是名字解析報的。比的是排好的行號列表，一個錯誤一個行號，所以同一行報兩次也會被抓到。
- **assignment conversion 的測試**：要看 HIR 的形狀，所以檔案裡有一個 HIR 印表函式 `show`，把一個函式的本體印成一行，和手寫的答案比。印的樣子和原始碼很像：盒子的三個節點印成 `(box-new e)`、`(box-get n)`、`(box-set! n e)`，內建運算印成 `PrimOpKind` 的名字（`(Add a b)`），多個運算式的本體印成 `(begin ...)`，`lambda` 在參數後面印出抓了哪些變數 `(captures n)`。HIR 之後加的節點印成 `Debug`，不會讓測試編不過。
- **HIR → MIR 的測試**：把一個函式的 MIR 印成文字，和手寫的答案比。pipeline.md 說 MIR 的印表函式由負責人寫，現在還沒有，所以 `mir_lower.rs` 自己有一個印表函式 `show_func`，只是測試用的，照 pipeline.md「MIR 印成文字」的表印。文件說暫存值、`let` 變數、block 怎麼編號是負責人的選擇，所以印之前先重新編號，答案才不會綁在 lispc 剛好產生的編號上：block 從 entry 開始廣度優先排，後繼照結尾寫的順序（`branch c, then, else`）；暫存值和 `let` 變數照在印出來的文字裡第一次出現的順序（block 參數算在 block 那一行）。這樣印出來，pipeline.md 的 `sum` 例子和文件一字不差（`doc_sum_example`）。表裡沒有寫法的東西（tail call、呼叫自己、`Cap`、帶 caps 的 closure）印成 `<...>`，沒有測試用到。
- **名字定義兩次**：文件只說報錯，沒說指向哪一個，所以只要求剛好一個錯誤，而且在兩行的其中一行。
- **端到端的測試**：`compile` 照上表的順序呼叫 lispc，任何一步報錯都算失敗；`main` 用名字找，所以不一定要是第一個函式。`run` 把 `../rt/handlers.asm` 放在前面、lispc 的輸出接在後面、`../rt/hex7seg.asm` 放在最後，用 `asm::assemble` 組譯，把機器碼放在位址 0，用 `emu::run::step` 一步一步跑，最多 100000 步。跑之前 harness 代替 OS 開機設暫存器（見下面「judge 先假設」）。跑到 `halt` 時先確認 `SP` 是 reset 值加 4，也就是 `init` 的回傳值已經丟掉、stack 上只剩 `main` 的回傳值，再讀 stack 頂端那個字，和照規格檔手算的 tagged 值比：FIXNUM 是 `n << 3`，`#nil` 是 `0b110`，`#t` 是 `(1 << 3) | 0b110`，字元是 `(碼 << 3) | 0b100`（`docs/slm32-v0.2.4.toml` 的 `fields.tag`、`fields.special`、`pushspecial`）。lispc 還沒寫到的功能先寫好測試、標 `#[ignore]`，原因寫在 ignore 裡。

## 現在的結果（2026-12-20）

- `parse.rs`：42 個，全部通過。
- `resolve.rs`：41 個，全部通過。
- `mir_lower.rs`：16 個，全部通過（2026-12-19）。一開始呼叫的 4 個沒過，負責人同日修好，見下面「找到的問題」。
- `e2e.rs`：15 個，9 個通過，6 個 ignore（2026-12-20）。ignore 的 6 個拿掉 ignore 跑過，每個都停在 lispc 還沒寫的 `todo!()`：字元常數、16 位元以外的整數、寫變數、`if`、呼叫、全域變數，見下面「每個測試在測什麼」。
- `e2e.rs` 同日補了 3 個 `if` 的條件是算出來的值的測試（`if_computed_true_takes_then`、`if_computed_false_takes_else`、`if_value_used_by_add`），現在 18 個，12 個通過，6 個 ignore。這 3 個在負責人修好 `emit.rs` 的 `Branch` 之後通過，見下面「找到的問題」。`if_picks_branch` 用 `--ignored` 跑也會過，ignore 還沒拿掉。
- `e2e.rs` 同日補了 7 個呼叫不在最後一步的測試（`call_*`，`call_function` 除外），現在 25 個，19 個通過，6 個 ignore。負責人寫好 LIR 和 emit 的 `Call` 之後第一次跑就全部通過。`call_function` 的呼叫在 `main` 的最後一步，用 `--ignored` 跑會停在 `lir/lower.rs` 的 `TailCall` `todo!()`，ignore 還沒拿掉。
- `e2e.rs` 同日補了 17 個 extern、寫變數、closure、cons 的測試，現在 42 個：25 個通過，7 個沒過，10 個 ignore。新的 17 個裡 6 個通過（`set_arg`、`set_let_variable`、`cons_car_cdr`、`cons_car_is_first`、`set_car`、`set_cdr`），7 個沒過，4 個 ignore；沒過和 ignore 的原因見下面「找到的問題」。4 個 ignore 的是會讓整個測試程序 stack overflow 中止的，不 ignore 的話其他測試的結果都看不到；修好之後拿掉 ignore。`let_variable`、`if_picks_branch` 用 `--ignored` 跑會過，ignore 還沒拿掉。
- 同日負責人修好下面「找到的問題」裡 extern 的 label、`ReadGlobal`、`callc` 的參數個數、`MakeClosure` 的遞迴、`makeenv` 之後重跑：42 個，34 個通過，2 個沒過，6 個 ignore。closure 的 4 個拿掉 ignore 之後都通過。沒過的 2 個（`set_global`、`global_holding_closure_call`）停在 `ldglobal`／`stglobal` 的 `unset register gb`：起始程式還沒設 `GB`。
- 同日負責人在起始程式設好 `GB`（`pushraw lisp.globals`、`wrreg gb`，全域區接在程式碼後面，一個全域變數一格 `.word`）之後重跑：42 個，36 個通過，6 個 ignore，沒有失敗。之後補了 `global_unset_reads_unbound`（負責人 12/20 定全域區一開始填 `unbound`），43 個，37 個通過。負責人補了全域區前面的格數之後，再補 `global_slot0_unset_reads_unbound`、`global_count_word_before_gb`：45 個，39 個通過，6 個 ignore，沒有失敗。用 `--ignored` 跑，`let_variable`、`if_picks_branch`、`global_set_by_init` 會過，同日拿掉這 3 個的 ignore：45 個，42 個通過，3 個 ignore。`call_function` 的 ignore 原因改成「LIR 還沒有 TailCall」，原本寫的「LIR 還沒有呼叫」已經過時。同日補了 `trap_lands_in_entry_table`：46 個，在 2a7ef20 上 42 個通過、1 個沒過（就是這個新測試），3 個 ignore，見下面「找到的問題」。負責人在 3602fd6 修好之後：46 個，43 個通過，3 個 ignore，沒有失敗。`return_char`、`int_outside_16_bits`、`call_function` 還是停在還沒寫的地方。
- 同日補了 tail call 的測試（負責人的 tail call 還沒 commit，在工作區上跑）。`emit_tailcall.rs` 手建 LIR 直接測 emit，12 個；`e2e.rs` 補 8 個原始碼層的（`tail_call_*`、`self_tail_call_*`、`mutual_tail_call_deep`）。剛寫的時候 MIR → LIR 的 `TailCall` 還是 `todo!()`，所以先手建 LIR；同日負責人寫好 `lir/lower.rs` 的 `TailCall`，原始碼層的就拿掉 ignore，`call_function` 也一起拿掉。結果：
  - 預設設定：`emit_tailcall.rs` 12 個，8 個通過、4 個沒過；`e2e.rs` 54 個，50 個通過、2 個沒過、2 個 ignore（`return_char`、`int_outside_16_bits`）。沒過的 6 個都是呼叫自己，見下面「找到的問題」。最外層的函式、extern、closure 的 tail call 都通過，互相呼叫 1001／3001 圈 stack 深度固定。
  - `--features min-profile`：`emit_tailcall.rs` 11 個（stack 深度的那個不跑），1 個通過；`e2e.rs` 53 個，43 個通過、8 個沒過。沒過的是所有 tail call，見下面「找到的問題」。通過的 `tailcall_func_fewer_args` 是碰巧：被呼叫的 `id` 回傳的就是它唯一的參數，和 push 的最後一個值一樣。
  - 同日負責人修好 min 版、呼叫自己改成先算參數再 `starg` 之後重跑：預設設定結果不變（`emit_tailcall.rs` 8 過 4 沒過，`e2e.rs` 50 過 2 沒過）；min 版 `emit_tailcall.rs` 7 過 4 沒過，`e2e.rs` 49 過 2 沒過。兩種設定沒過的都只剩呼叫自己的 6 個。
  - 同日負責人把呼叫自己的最後一步改成 `jmp` 之後重跑：預設設定 `emit_tailcall.rs` 12 個全過，`e2e.rs` 52 過、2 ignore；min 版 `emit_tailcall.rs` 11 個全過，`e2e.rs` 51 過、2 ignore。沒有失敗。
  - 同日改成跳到 `.b0`（`enter` 之後）再重跑：結果同上，沒有失敗。
- 同日負責人在 f9fdbf8 用常數池（`load_abs`）做好放不進 `pushi` 的整數，`int_outside_16_bits` 拿掉 ignore，再補 5 個：負的大整數、S16 邊界外面一格、FIXNUM 29 位元的兩端、同一個值用兩次（另外看輸出裡只有一格 `.word`）、全域變數的初始值。預設設定 `e2e.rs` 59 個，58 個通過、1 個 ignore（`return_char`）；min 版 58 個，57 個通過、1 個 ignore。沒有失敗。
- 同日負責人寫好 LIR 和 emit 的字元常數、`let-word`（還沒 commit，在工作區上跑），`return_char` 拿掉 ignore，再補 7 個字元的測試（`char_*`：visible-char 的兩端、三個名稱、`char->integer`、`char?`、`integer->char` 和 `eq?`、當參數和 `let` 變數、全域變數的初始值）和 13 個 `let-word` 的測試（`let_word_*`）。`let-word` 的測試由 harness 在開機前把一個字寫進 0x4000（`run_machine_preload`），Lisp 程式只用 `let-word` 讀，不經過 `mem-set2!`。測的是：hi、lo 有沒有放反；bit 31、bit 15 是 1 時 hi、lo 都是 0 到 65535（`rshr` 不是 `rsar`、lo 沒混進高半）；位址是算出來的值或參數；hi、lo 和外面、裡面的 `let` 變數各佔一格；結果給外面的 `+` 用；本體有好幾個運算式；`set!` hi；lo 被 lambda 抓走又 `set!`（放盒子）；輸出裡只有一條 `load_32`（只讀一次記憶體）。預設設定 `e2e.rs` 79 個全部通過；min 版 78 個全部通過。lispc 的字元超過 0x7fff 時改用常數池，但 language.md 只允許 ASCII，原始碼寫不出這種字元，沒有測試。
- 同日補了 14 個 `mem-hi`、`mem-lo`、`mem-set2!` 的測試（`mem_*`）。`mem-hi`、`mem-lo` 和 `let-word` 一樣由 harness 先寫好 0x4000 的字；`mem-set2!` 跑完之後直接讀模擬器的記憶體（`eval_store`），不經過 `let-word`、`mem-hi`、`mem-lo`。測的是：hi、lo 有沒有放反；bit 31、bit 15 是 1 時都是 0 到 65535；`mem-lo` 有把高半清掉；`mem-set2!` 蓋掉整個字、hi 的 bit 15 變成字的 bit 31、lo 的 bit 15 不會進到高半、結果是 `#nil`；運算元是算出來的值或參數；`mem-hi`、`mem-lo` 各只有一條 `load_32`；寫進去再用 `let-word` 讀出來。預設設定 `e2e.rs` 93 個全部通過；min 版 92 個全部通過。寫測試時看到 `emit.rs` 的 `mem-lo` 用 `ror`（應該是 `rand`），負責人同時改好了；在暫存區的複本改回 `ror` 跑，`mem_lo`、`mem_lo_small_high_half`、`mem_lo_is_unsigned`、`mem_hi_lo_computed_address` 4 個會失敗（OVERFLOW 或值不對）。
- `cli.rs`：一開始 13 個，9 個通過、4 個沒過（2026-12-20，在負責人還沒 commit 的 `main.rs` 上跑）。程式名的 6 個全過；不合法檔名的 7 個裡，`-` 和數字開頭的 3 個通過，空白、`?`、`!`、非 ASCII 的 4 個沒過，見下面「找到的問題」。同日負責人改成檢查程式名（`file_prefix`）、只收 ASCII 英數字和 `_` 之後重跑：13 個全部通過。同日依負責人的決定文件和測試以程式碼為準：`every_label_kind_has_prefix` 改成明確要 `bad.fn0`、`bad.fn0.b0`，補 `name_stops_at_first_dot`，14 個全部通過。
- 同日 `e2e.rs`、`emit_tailcall.rs` 補上程式名之後（見「找到的問題」）整包重跑：預設設定 `e2e.rs` 93 個、`emit_tailcall.rs` 12 個、`cli.rs` 14 個全部通過；min 版 `e2e.rs` 92 個、`emit_tailcall.rs` 11 個、`cli.rs` 14 個全部通過。
- `assign_conv.rs`：10 個，全部通過。`let_word_var` 在 `let-word` 的盒子寫好之後拿掉 ignore，同時補了 `let_word_lo_only`、`let_word_both`（2026-12-18）。
- 內建運算的兩個測試（`builtins_resolve`、`builtin_arity`）在內建運算寫好之後拿掉 ignore（2026-12-17）。
- `global_init_reads_later_global` 在語意檢查寫好之後拿掉 ignore，同時補了初始值順序的另外四個測試（2026-12-17）。

## 找到的問題

- **`#x` 的數字被當成十進位讀**（已修）：`src/frontend/lexer.rs` 的 `hex` 原本把 `#x` 後面的字串交給 `I29::parse`，它用十進位解析，所以 `#x10` 讀成 10、`#xFF` 報錯。`int_hex_value`、`int_hex_range` 抓到這個問題，負責人 12/17 修好了。

- **呼叫的參數存成倒過來的順序**（已修）：`src/backend/mir/lower.rs` 的 `call_parts` 用 `args.iter().rev()` 由右到左算參數（對），但算出來的 `Vec` 也照算的順序存，所以 `args[0]` 是原始碼的最後一個參數。負責人 12/19 定了 MIR 的 `args` 照原始碼的順序存（`args[i]` 是第 i 個參數），記在 pipeline.md「MIR 的形狀」。`(g (car p) (cdr p))` 原本是 `call f0(t1, t3)`，應該是 `call f0(t3, t1)`。`call_args_right_to_left`、`extern_call_args_right_to_left` 抓到這個問題；`TailCall` 走同一個函式，一樣受影響。負責人 12/19 修好了。中間有一版寫成 `.rev().map(...).rev().collect()`，兩個 `rev` 互相抵消，參數又變回由左到右算，同樣被這兩個測試抓到；最後先 `collect` 再 `reverse`。
- **呼叫 closure 時先算被呼叫的值**（已修）：`call_parts` 在算參數之前就 `self.value(f)`。codegen.md「函式呼叫」的樣式是 `<y>`、`<x>`、`<g>`、`callc 2`，被呼叫的值最後算。`(h (car x) (cdr x))` 的 `get a0`（讀 `h`）原本排在最前面。`closure_call_callee_after_single_arg` 只有一個參數，只抓這個問題；`closure_call_args_then_callee` 兩個問題都會抓到。負責人 12/19 決定照 codegen.md，記在 pipeline.md「MIR 的形狀」。同日修好。
- **`if` 的跳躍目標和條件**（已修）：`src/codegen/emit.rs` 一開始寫的 `brnil`、`brtrue`、`jmp` 目標前面多了一個 `lisp.`（`lisp.lisp.fn0.b2`），組譯時報 label 沒定義；`Branch` 也沒有先 push 條件，`brnil` pop 到的是 stack 頂端的最後一個 local slot。只有 1 個 slot 的函式剛好 pop 到條件，答案碰巧是對的；`(+ 1 (if (< 1 2) 10 20))` 有 3 個 slot，pop 到還是 NIL 的 slot 2，得 21。`if_value_used_by_add` 抓的是第二個問題；`if_picks_branch` 的條件是常數、沒有 slot，抓不到。負責人 12/20 修好了。
- **extern 呼叫用了 Lisp 的名字，不是 label**（已修，2026-12-20）：`src/backend/lir/lower.rs` 的 `lower_program` 把 `ext.name` 放進 `externs`，emit 出來是 `call seven, 0`，組譯時報 label 沒定義。照 interop.md，要 `call` 的是 `extern` 最後那個 label（HIR 的 `ExternDef` 有 `label` 欄位）。`extern_call_args_in_order`、`extern_call_no_args`、`extern_two_labels` 抓到這個問題。
- **讀全域變數走到 `todo!()`**（已修，2026-12-20）：`src/backend/lir/lower.rs` 的 `stmt` 第一個分支沒有 `ReadGlobal`，所以落到最後的 `_ => todo!()`（第 82 行）；`value` 已經有 `ReadGlobal`。`set_global`、`global_holding_closure_call` 抓到這個問題。這個修好之後還有一件事：起始程式還沒設 `GB`（見下面「judge 先假設」），harness 不設，`ldglobal`、`stglobal` 可能還是會出錯。
- **起始程式沒有設 `GB`**（已修，2026-12-20）：`ReadGlobal` 修好之後，`set_global`、`global_holding_closure_call` 停在 `init` 的第一條 `stglobal`，模擬器報 `unset register gb`。照 os.md 3a 和 interop.md，`GB` 由程式的起始程式自己設，harness 不設；全域區放在哪裡要負責人決定。
- **格數那一格在 `lisp.globals` label 後面**（已修，2026-12-20）：`src/codegen/emit.rs` 的 `globals` 一開始先輸出 `lisp.globals:` 再輸出 `.word N`，`GB` 指到格數，slot 0 一開始是 N，不是 `unbound`；`GB − 4` 是前一條指令。interop.md 的配置是格數在 `GB − 4`、label 在格數後面。原本的測試都沒抓到：`global_set_by_init` 先寫 slot 0 再讀，把格數蓋掉了；`global_unset_reads_unbound` 讀的是 slot 1。補了 `global_slot0_unset_reads_unbound`（slot 0 讀到 1）、`global_count_word_before_gb`（`GB − 4` 讀到 `0x46000000`）。負責人同日改好順序。
- **起始程式佔了 trap 進入點表的格子**（已修，2026-12-20，3602fd6）：`src/codegen/emit.rs` 的 `emit` 先呼叫 `init` 再呼叫 `runtime`，`pushraw lisp.globals`、`wrreg gb` 放在位址 0、4，`jmp lisp.start` 被擠到位址 8。位址 4 是 TYPE_ERROR（CAUSE 1）的進入點、8 是 CAUSE 2，所以 trap 會跑進 `wrreg gb`、跳回 `lisp.start` 重跑，不會停在 `halt`，harness 的 trap 檢查也看不到。`trap_lands_in_entry_table` 抓到這個問題：`(+ 1 #nil)` 沒有停在進入點表，停在 0x228。修的時候兩條指令要放在 `lisp.start:` 後面、`call lisp.init` 前面；放在 label 前面的話 `jmp lisp.start` 會跳過它們，`GB` 沒設，全域變數的 6 個測試會報 `unset register gb`。負責人中間的一版就是這樣，被這 6 個測試抓到，最後放在 label 後面。
- **呼叫 closure 的 `callc` 沒有參數個數**（已修，2026-12-20）：`src/codegen/emit.rs` 的 `Callee::Closure` 一開始只 `self.expr(c)` push 了 closure，沒有 `callc`：`stlocal` 把 closure 存進暫存的 slot，之後 `(+ 0 ...)` 拿 closure 去 `fxadd`，觸發 TYPE_ERROR（CAUSE = 1）。同日負責人加上 `callc`，但沒有寫參數個數；規格檔的 `callc` 有一個 U8 的 operand（argc），assembler 報 `invalid operands count, expected: 1, actual: 0`。`closure_no_capture_call`、`top_function_as_value` 抓到這個問題。
- **做 closure 時無限遞迴**（已修，2026-12-20）：`src/codegen/emit.rs` 的 `MakeClosure` 在 `for c in caps` 裡寫成 `self.expr(e)`，`e` 是整個 `MakeClosure` 自己，所以一直遞迴到 stack overflow；編譯時的 warning `unused variable: c` 也指到這裡。只有帶 caps 的 closure 會走到。`closure_one_capture`、`closure_two_captures_in_order`、`closure_passed_and_called`、`closure_returned_from_function` 抓到這個問題（修好之前先 ignore，修好後拿掉）。
- **`makenv` 不是指令**（已修，2026-12-20）：同一段輸出的是 `makenv N`，規格檔的指令叫 `makeenv`。上一個問題修好之後，帶 caps 的 closure 會在組譯時報錯。現在被上一個問題擋住，沒有測試直接看到，是讀程式看到的。

- **呼叫自己的 tail call 沒有跳回開頭**（已修，2026-12-20）：負責人先改成 `jmp <函式的 label>`，6 個測試都通過。但這個 label 在 `enter` 前面，每圈會重跑一次 `enter`：stack 不會變深（`enter` 是 `SP = FP + 16 + 4n`），只是每圈多 n 次把 local 清成 NIL 的寫入，和 optimization.md 寫的「跳到 `enter` 之後，不重新配置 local」不一樣，測試分不出來。同日再改成 `jmp <函式>.b0`，跳到 `enter` 之後，和文件一樣。寫死 `b0` 靠的是 `mir/lower.rs` 的「entry 一定是 bb0」，`lir/lower.rs` 也把 entry 排在第一個輸出。原本寫的「每圈重新 `enter` 的話 stack 一圈長一格」是 judge 弄錯了，原本的測試名稱 `self_tailcall_with_slot_skips_enter` 也一起改成 `self_tailcall_with_slot`。之前修一半時的狀況：同日負責人改成先由右到左算完新參數、再從 `starg 0` 依序寫回，這一半和 optimization.md 一樣；但最後還是 `call <目前的函式>, n`，不是 `jmp` 到入口 block（`enter` 在入口 block 的 label 前面，跳到那個 label 就會跳過 `enter`）。`starg` 把新參數都 pop 掉了，`call` 的時候 stack 上沒有參數，被呼叫的那一層照樣把 frame 的 metadata 當參數讀，`fxlt` 觸發 TYPE_ERROR（CAUSE 1）。下面是原本的描述：`src/codegen/emit.rs` 的 `Term::TailCall` 的 `SelfFn` 分支只輸出 `call <目前的函式>, n`，沒有呼叫 `push_call`，所以新參數沒算、沒 push；後面也沒有 `ret`，回來之後會直接往下跑進下一個函式的程式碼。被呼叫的那一層把 stack 上原本的東西（frame 的 metadata）當參數讀，`fxlt` 觸發 TYPE_ERROR（CAUSE 1）；有 local 的版本先把 stack 長到主記憶體外面（`unmapped address 0x18000`）。optimization.md 的做法是：新參數由右到左全部算完，從 `starg 0` 開始依序寫回，`jmp` 到 `enter` 之後（函式的第一個 block），不用 `call`。`self_tailcall_*`（4 個）、`self_tail_call_deep_sum`、`self_tail_call_swaps_args` 抓到這個問題。原本不在最後一步的 `call_self_recursive` 走 `Expr::Call`，不受影響。
- **min 版的 tail call 只 push 參數就 `ret`**（已修，2026-12-20）：`src/codegen/emit.rs` 的 `cfg!(feature = "min-profile")` 分支在 `push_call` 之後直接 `ret`，註解寫「跟 `Expr::Call` 一樣輸出 call / callc」，但沒有輸出；`n` 沒用到，編譯時的 warning `unused variable: n` 指到這裡（第 148 行）。`ret` 回傳的是最後 push 的值：最外層的函式和 extern 是第一個參數，所以 `(f 10 3)` 得 10（`fix(10)` = 80）；closure 是 closure 自己。`--features min-profile` 下所有 tail call 的測試都抓到這個問題。

- **檔名只檢查 `-` 和數字開頭**（已修，2026-12-20）：`src/main.rs` 的檢查只擋含 `-` 和數字開頭的檔名。README 的決策清單（12/16）是「英文字母、數字、`_`，不能用數字開頭」，其他字元都要報錯。`my prog.lisp`、`empty?.lisp`、`set!.lisp`、`貓.lisp` 現在都編得過，輸出的 label（例如 `empty?.start`）assembler 不收。`reject_space`、`reject_question_mark`、`reject_bang`、`reject_non_ascii` 抓到這個問題。另外錯誤訊息寫 cannot contain `` `_` ``，檢查的是 `-`；測試不比訊息的文字，所以抓不到，是讀程式看到的。中間有一版條件寫成「不是英數字 **或** 不是 `_`」，任何字元都成立，合法的 6 個也全部被拒絕；那一版還檢查整個檔名（`.lisp` 的 `.` 也會被擋），而且用 Unicode 的 `is_alphanumeric`（`貓` 算字母）。最後改成檢查程式名、「不是 ASCII 英數字 **且** 不是 `_`」。
- **`e2e.rs`、`emit_tailcall.rs` 編不過**（已改，2026-12-20）：`emit` 多了第一個參數程式名，這兩個檔案原本還用兩個參數呼叫（`e2e.rs:30`、`emit_tailcall.rs:94`）。負責人同日決定文件和測試以目前的程式碼為準，`e2e.rs` 傳 `"e2e"`、`emit_tailcall.rs` 傳 `"tail"`，和組譯時給的檔名一樣；註解裡的 `lisp.start`、`lisp.fnN` 跟著改。之前寫的「已修」問題和「現在的結果」保留當時的 label 名字（`lisp.globals` 這類），沒有改。

## judge 先假設、要負責人確認的事

- 一個錯誤的位置用 `Rich` 的 span 開頭算行號。錯誤指向整個運算式或指向那個名字都可以，因為例子裡兩者在同一行。
- 參數和 `let-word` 的盒子插在本體最前面，原本的本體整個接在後面，不攤平：本體有好幾個運算式時印成 `(begin (set! p (box-new p)) (begin ...))`。這是負責人 12/18 選的做法（`Seq` 不攤平），文件只寫了「本體最前面加上」，沒寫攤不攤平。
- `builtin_arity` 假設 `car`、`cons`、`not`、`vector-ref`、`mem-set!`、`mem-set2!` 的參數個數是固定的，照文件各表的寫法。`+` 可以接兩個以上（「`(+ a b c)` … 由左到右兩個兩個做」），`-` 可以只接一個（`(- a)`），所以這兩個沒放進參數個數錯誤的測試。寫這個測試時 `*` 能不能接三個文件還沒寫；12/17 負責人定了只有 `+`、`*` 可以接兩個以上，這些情況（`(* 1 2 3)`、`(+ 1)`、`(- 1 2 3)`）還沒有測試。12/21 `make-vector` 不再是內建運算，`builtins_resolve` 拿掉它的兩行，改由 `make_vector_is_not_builtin`、`make_vector_without_extern_is_error` 測它現在是普通的名字。

- `mir_lower.rs` 的印法有幾處文件的表沒寫，judge 自己定：沒有參數的呼叫印成 `call f0()`；寫全域變數印成 `setglobal g1, t2`（照 `set l0, t4` 的樣子）；設定初始值的函式第一行是 `fn init (args 0, lets 0, temps N) entry b0`。
- 設定初始值的函式最後 `return #nil`。文件沒寫它回傳什麼。
- `or_value` 的答案用到 HIR 把 `(or a b)` 寫成 `(let ((t a)) (if t t b))`（`to_hir.rs` 的註解），所以多一格 `let` 變數。文件只寫了「`or` 的結果用 block 參數接回來」。
- 沒測的：盒子（codegen.md 寫「盒子用什麼表示」還沒定）、tail call、呼叫自己、`lambda`、named let（pipeline.md 說第一版不支援，印法也還沒定）、`extern` 當成值（`check_extern_pass_as_value` 還是空的，MIR 會走到 `unreachable!`）。
- 端到端的 harness 代替 OS 開機：`HP`、`HL` 設成 0，`ENV` 設成 0（NIL），照 [os.md](../../../docs/os.md) 3a 的表。`GB` 照同一張表由程式自己設，harness 不設。不設 `ENV` 的話，模擬器在第一條 `call` 就停下來（`unset register env`），因為 `call` 要把 `ENV` 存進 frame header。
- `global_count_word_before_gb` 把格數當成 raw 的整數比（3，不是 FIXNUM 的 24），照 interop.md 的 `.word N`。
- harness 分成兩層：`run_to_halt` 組譯、開機、跑到 `halt`；`run_machine` 再檢查不是 trap、`SP` 對，`run_expect_trap` 反過來要求停在進入點表，回傳 `CAUSE`。
- trap 進入點表（位址 0 到 `.org 516` 之前）的空格是 assembler 填的 `halt`（os.md 第 7 題），所以 trap 也會停在 `halt`。`run` 看停下來的 `pc`：小於 516 就是 trap，測試失敗，印出 `CAUSE`、`EPC`；在 `e2e.start` 裡才是正常結束（2026-12-20 加）。加之前通過的 25 個測試，加了之後還是通過，沒有一個是碰巧 trap 停下來的。
- 端到端跑到 `halt` 再讀 stack 頂端，是配合 `emit.rs` 現在的起始程式（`e2e.start`：設 `GB`、`call` init、`drop`、`call` main、`halt`）。[interop.md](../../../docs/lispc/interop.md)「需要 OS 配合的事」定的起始程式是 `程式名.start`、先設 `GB`、丟掉 `main` 的回傳值、一直呼叫 `yield`。起始程式照文件改了之後，`run` 怎麼拿到結果要負責人決定，到時候改 `run`。
- 要配置記憶體的測試（closure、cons，用 `eval_heap`）把 `HP`、`HL` 設成 0x14000、0x18000，也就是主記憶體最後 16 KiB，不照 os.md 3a 設 0：os.md 說彩虹貓不用 heap，設 0 會讓第一次配置就 HEAP_FULL。不放 SDRAM 是因為模擬器的 SDRAM 現在不能寫（`WriteSdram`）。Lisp 程式的 heap 實際放哪裡、誰設，要負責人決定。
- `extern` 的測試把手寫的組合語言函式接在 lispc 輸出的後面一起組譯（`eval_with_asm`）。`t.sub` 用 `ldarg 0`、`ldarg 1` 讀參數，照 `call` 的規定 `ldarg 0` 是最後 push 的第一個參數。
- tail call 的 stack 深度：`emit_tailcall.rs` 在跑的每一步記下 `SP` 的最大值，要求不超過 reset 值加 64 格。這個數字是 judge 定的：不做 tail call 的話每一圈至少多 5 格，1000 圈以上遠超過；做了的話只有幾個 frame。`e2e.rs` 不加這個檢查，改用夠深的遞迴（3000 圈）：主記憶體到 0x18000，stack 只有 8192 格，不做 tail call 會跑出主記憶體。
- min 版（`--features min-profile`）把其他函式和 closure 的 tail call 編成 `call` 加 `ret`，stack 本來就會長（optimization.md「沒選的做法」的代價），所以互相呼叫的 stack 深度測試（`mutual_tailcall_stack_bounded`、`mutual_tail_call_deep`）在 min 版不跑。呼叫自己照 optimization.md 只用 `starg`、`jmp`，兩種設定都跑。
- `emit_tailcall.rs` 手建的 LIR 假設 `blocks` 第 0 個是入口，`Branch(c, then, else)` 的 `c` 是 `#nil` 時走 `else`，和 `lir.rs` 的註解一樣；`Arg(0)` 是第一個參數。
- `global_set_by_init` 只要求 `main` 讀到 `init` 設的值，不管 `GB` 設在哪裡。起始程式 12/20 開始設 `GB`（現在是 `pushraw e2e.globals`、`wrreg gb`）。

## 每個測試在測什麼

### `parse.rs`

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `int_decimal` | 十進位整數 | `42`、`0`、`-7` |
| `int_decimal_range_edges` | 29 位元的兩端 | `268435455`、`-268435456` 讀得進來 |
| `int_decimal_out_of_range` | 超出 29 位元 | `268435456`、`-268435457` 在第 2 行報錯 |
| `int_hex_value` | `#x` 的值是十六進位，大小寫都可以 | `#x10` = 16、`#xFF` = `#xff` = 255 |
| `int_hex_range` | `#x` 的範圍 | `#xFFFFFFF` = 268435455；`#x10000000` 報錯 |
| `int_hex_bad` | `#x` 不能加負號、不能沒有數字、不能有十六進位以外的字 | `#x-1`、`#x`、`#xG` 都報錯 |
| `int_or_name` | 「寫得像整數就是整數，否則就是名字」 | `(- x)` 的 `-` 是名字；`-x`、`+5`、`1a` 是名字（EBNF 的 decimal 只有 `-` 號）；`(- 7)` 是呼叫 `-`，`(-7)` 是呼叫整數 −7 |
| `nil_and_true` | `#nil`、`#t` | |
| `t_and_nil_are_names` | `t`、`nil` 不是常數 | 可以當參數名和全域變數名 |
| `char_visible` | `#\` 接一個看得見的字元 | `#\(`、`#\)`、`#\;`、`#\#` 都是字元，`;` 不會被當成註解；`#\~` = 126 是最後一個 |
| `char_names` | 三個名稱 | `#\space` = 32、`#\newline` = 10、`#\tab` = 9 |
| `char_one_letter_then_paren` | 文件的例子 `#\a)` | 字元 `a`（97）後面接 `)` |
| `char_bad_names` | 兩個以上的英文字母時，整串要是三個名稱之一 | `#\spcae`、`#\ab`、`#\Space` 報錯 |
| `char_not_visible` | 空白不是看得見的字元 | `#\ ` 報錯 |
| `name_all_allowed_chars` | 名字可以用的字元全部用一次 | `a_B9`、`<=>`、`!?`、`*/+-`、`char->integer`、`set-car!` |
| `name_bad_chars` | 表外的字元報錯 | `a.b`（`.` 只能在 label）、`x|y`、`x@`、`"hi"`、`'x` |
| `name_case_sensitive` | 名字分大小寫 | `Define` 不是保留字；`Foo`、`foo` 是兩個參數 |
| `name_reserved` | 11 個特殊形式的名字不能當全域變數名 | 第 1–11 行各報一次，第 12 行的 `ok` 沒錯 |
| `name_reserved_as_param_or_local` | 保留字也不能當函式名、參數名、`let` 變數名、`lambda` 參數名 | |
| `parens_need_no_space` | `(`、`)` 前後不用空白 | `(define(f)(g(h)1))` |
| `whitespace_kinds` | 空格、tab、換行 | |
| `comments` | `;` 到行尾；行尾、兩行之間、定義裡面的註解；最後一行沒有換行 | 只剩兩個定義 |
| `empty_program` | 空的檔案、只有空白、只有註解 | 零個定義，沒有錯誤 |
| `top_fun_def` | 函式定義，零個或多個參數，本體多個運算式 | |
| `top_global_def` | 全域變數，初始值可以是 `lambda` | |
| `top_extern_def` | `extern`，label 可以有 `.`、`_`、數字 | `os.yield`、`io.draw_tile`、`_x9.a` |
| `top_extern_bad_label` | label 不能用數字開頭、不能有 `-`、`?`，不能沒有 label | |
| `top_level_only_definitions` | 最外層只能是 `define`、`extern`；`define`、`extern` 不能在函式裡 | `42`、`(f 1)`、`x` 在最外層都報錯 |
| `top_bad_shapes` | 函式本體至少一個運算式；全域變數剛好一個初始值 | `(define (f))`、`(define x)`、`(define x 1 2)`、`(define)` |
| `unbalanced_parens` | 少一個或多一個 `)` | |
| `expr_set` | `set!` 接一個名字和一個運算式 | `(set! 1 2)`、`(set! x)` 報錯 |
| `expr_if` | 有沒有 else 都可以，其他個數報錯 | `(if c)`、`(if c 1 2 3)` 報錯 |
| `expr_while` | 本體至少一個運算式 | |
| `expr_and_or` | 兩個以上的運算元 | `(and x)`、`(or x)`、`(and)` 報錯 |
| `expr_begin` | 至少一個運算式 | `(begin)` 報錯 |
| `expr_let` | 一般的 `let` 和 named let；零個 binding | `(let () 1)`、`(let loop () 1)` 都合法 |
| `expr_let_bad` | 沒有本體、binding 沒有值、binding 沒有括號、binding 的名字是整數 | |
| `expr_let_word` | `(let-word (hi lo) addr body...)` | 只有一個名字、沒有本體報錯 |
| `expr_lambda` | 零個或多個參數；參數要有括號 | `(lambda (x))`、`(lambda x x)` 報錯 |
| `expr_application` | 零個參數的呼叫；第一個元素是運算式 | `((make-adder 1) 2)` = `(app (app make-adder 1) 2)`；`()` 報錯 |
| `expr_nested` | 一個有 `let`、`while`、`set!`、`if`、`and`、`or`、字元的函式 | 每一層都在對的位置 |
| `several_errors_reported_together` | 錯誤恢復 | 第 2、4、6 行的錯一次報出來，中間的定義沒有多報 |

### `resolve.rs`

| 測試 | 測什麼 |
| --- | --- |
| `every_kind_of_name_resolves` | 參數、`let` 變數、全域變數、函式、`extern` 都查得到；參數、`let` 變數、全域變數可以 `set!` |
| `function_defined_later` | 呼叫定義在後面的函式（互相遞迴） |
| `function_as_value` | 最外層的函式當成值傳給別的函式 |
| `global_init_order_ok` | 初始值讀上面的全域變數、呼叫後面的函式 |
| `global_holding_closure` | `(define f (lambda ...))` 可以 `set!`，呼叫時不檢查參數個數 |
| `local_shadows_global` | 參數和 `let` 變數蓋掉同名的全域變數 |
| `named_let_body_sees_name_and_params` | named let 的本體看得到名字和參數 |
| `let_word_names_visible_in_body` | `let-word` 的兩個名字在本體裡看得到 |
| `lambda_reads_outer_variables` | `lambda` 讀外層的參數和 `let` 變數，巢狀兩層 |
| `undefined_name` | 讀沒定義的名字 |
| `undefined_function_call` | 呼叫沒定義的名字 |
| `undefined_set` | `set!` 沒定義的名字 |
| `names_are_case_sensitive` | 定義 `count`，用 `Count` 報錯 |
| `undefined_in_global_init` | 全域變數的初始值用了沒定義的名字 |
| `let_inits_do_not_see_let_names` | `let` 的初始值看不到同一個 `let` 的名字 |
| `let_name_not_visible_after_let` | `let` 結束之後名字看不到 |
| `lambda_param_not_visible_outside` | `lambda` 的參數在外面看不到 |
| `param_not_visible_in_other_function` | 參數不會漏到下一個函式 |
| `named_let_inits_do_not_see_name` | named let 的初始值看不到迴圈的名字 |
| `named_let_name_not_visible_after` | named let 結束之後迴圈的名字看不到 |
| `set_function_is_error` | `set!` 函式名報錯 |
| `set_extern_is_error` | `set!` `extern` 的名字報錯 |
| `set_named_let_name_is_error` | `set!` named let 的名字報錯（負責人 12/18 決定）：在本體裡直接改、在本體裡的 `lambda` 裡改 |
| `set_named_let_param_and_shadowing_name` | named let 的參數可以 `set!`，被 `lambda` 抓走也可以；本體裡的 `let` 重新綁定 `loop` 是另一個變數，可以 `set!`。確認檢查的是變數本身，不是名字的字串 |
| `function_arity` | 函式的參數太多、太少 |
| `zero_param_function_arity` | 零個參數的函式多給一個 |
| `extern_arity` | `extern` 的參數太多、太少 |
| `closure_call_arity_not_checked` | 呼叫參數裡的 closure 不檢查個數 |
| `duplicate_global` | 兩個全域變數同名 |
| `duplicate_global_and_function` | 全域變數和函式同名 |
| `duplicate_function` | 兩個函式同名（參數個數不同也算） |
| `duplicate_extern_and_function` | `extern` 和函式同名 |
| `several_errors_reported_together` | 三種錯誤一次報出來 |
| `builtins_resolve` | 每個內建運算照文件的參數個數用一次，不報錯 |
| `builtin_arity` | 固定參數個數的內建運算，個數不對時報錯 |
| `global_init_reads_later_global` | 初始值讀下面的全域變數報錯，讀上面的不報錯 |
| `global_init_reads_itself` | 初始值讀自己報錯，例如 `(define b b)` |
| `global_init_reads_later_global_nested` | 讀到下面的全域變數藏在 `let`、`if`、呼叫的參數裡，一樣報錯 |
| `global_init_lambda_reads_later_global` | 初始值裡的 `lambda`、巢狀兩層的 `lambda`、named let 的本體讀到下面的全域變數，都報錯（負責人 12/17 決定） |
| `global_init_calls_function_reading_later_global` | 初始值呼叫的函式讀到下面的全域變數，不報錯 |
| `set_captured_variable_is_allowed` | `set!` 被 `lambda` 抓走的變數不報錯（assignment conversion，負責人 12/17 決定）：在 `lambda` 裡改、在外面改、巢狀兩層的 `lambda` 裡改、改 `let` 的變數。盒子怎麼做還沒定，所以只測不報錯 |
| `extern_called_directly_is_ok` | `extern` 只放在呼叫的第一個位置時不報錯：直接呼叫、呼叫的結果當參數、包一層 `lambda` 再傳、在 named let 裡呼叫、全域變數的初始值呼叫它；最外層的函式當成值也不報錯 |
| `extern_as_value_is_error` | 把 `extern` 當成值報錯（負責人 12/19 決定）：當參數、全域變數的初始值、`set!` 的值、`let` 的初始值、`if` 的分支、`lambda` 的結果、內建運算的參數、自己的參數，每行一次 |
| `extern_as_value_nested_is_error` | 藏在巢狀兩層的 `lambda`、named let 的本體、`while` 的本體、全域變數初始值的 `lambda` 裡，一樣報錯 |
| `extern_as_value_each_use_reported` | 同一行當成值兩次報兩次，同一行的直接呼叫不算 |
| `local_shadowing_extern_is_ok` | 參數、`let` 變數、named let 的名字、`lambda` 參數和 extern 同名時蓋掉 extern，讀到的是 local，不報錯 |
| `extern_in_discarded_position_is_error` | 值被丟掉的位置也算當成值：`begin`、函式本體中間的運算式、`while` 的本體，各報一次 |
| `extern_as_whole_function_body_is_error` | 函式本體的根就是 extern（`(define (f) draw)`）時報錯；把 `f` 當成值的地方不多報 |
| `extern_twice_in_one_if_reported_twice` | 同一個 `if` 兩個分支都是 extern 時報兩次，條件裡直接呼叫的不算 |

### `assign_conv.rs`

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `make_counter` | codegen.md 的例子：`n` 被 `lambda` 抓走，又在 `lambda` 裡被 `set!` | `let` 的初始值變成 `(box-new 0)`；`lambda` 裡兩次讀 `n` 都是 `(box-get n)`；`set!` 變成 `(box-set! n ...)`，寫的對象是 `n` 本身，不是包過的；沒有包兩層；`lambda` 抓的還是 `n` |
| `top_level_param` | 最外層函式的參數被抓又被 `set!` | 函式本體最前面是 `(set! n (box-new n))`；外面最後讀 `n` 也是 `(box-get n)` |
| `lambda_param` | `lambda` 的參數 | 盒子在這個 `lambda` 的本體開頭做；插入的 `set!` 沒有再被改成 `box-set!`（之前同一棵樹走兩次時會） |
| `nested_lambda_params` | 兩層 `lambda` 各有一個要放盒子的參數 | 每個參數只在自己的 `lambda` 開頭做盒子；中間那層抓了 `x`，但開頭只做 `y` 的盒子 |
| `named_let_param` | named let 的參數 | 盒子在 named let 的 `lambda` 本體開頭做；`(loop 0)` 不變，`loop` 不放盒子 |
| `param_and_let_each_boxed_once` | 參數和 `let` 的變數都要放盒子 | 參數在本體開頭、`let` 包初始值，各一次，沒有 `(box-new (box-new ...))` |
| `param_not_boxed` | 只被 `set!` 或只被抓的參數 | 都不放盒子，本體原樣，不多包 `begin` |
| `let_word_var` | `let-word` 的變數被抓又被 `set!` | 盒子在 `let-word` 的本體開頭做；`lo` 沒被抓，不放盒子 |
| `let_word_lo_only` | 只有 `lo` 被抓又被 `set!` | 本體開頭只做 `lo` 的盒子；`hi` 原樣讀，不是 `(box-get hi)` |
| `let_word_both` | `hi`、`lo` 都被抓又被 `set!` | 本體開頭先 `hi` 再 `lo`，各做一次盒子；本體裡讀兩個都是 `(box-get ...)` |

### `mir_lower.rs`

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `doc_sum_example` | pipeline.md 的 `sum` 例子 | 答案和文件一字不差：`while` 變成三個 block，`temps 8` |
| `constants_are_operands` | 常數直接當運算元 | `cons #\A, t2`、`return -7`；只回傳常數的函式 `temps 0` |
| `prim_operands_left_to_right` | 內建運算的運算元由左到右 | `sub t0, t1`；三個運算元的 `mem_set2 t0, t1, t2`；`(- a)` 是 `neg` |
| `begin_keeps_discarded_results` | `begin` 丟掉的結果，指令還是要產生 | `car`、`cdr` 都在，最後 `return 0` |
| `let_and_let_word` | `let` 的變數、`let-word` | `set l0, t1`；`letword l2, l3, t2` 不定義暫存值；`lets 4` |
| `set_and_while_give_nil` | `set!`、`while` 的結果是常數 `#nil` | `cons #nil, #nil` |
| `if_value_uses_block_param` | `if` 的結果用 join block 的參數接 | `jump b3(1)`、`b3(t1):`；block 參數算進 `temps` |
| `if_in_tail_position_returns_in_each_branch` | 最後一步的 `if` 不需要 join block；沒寫 else 是 `#nil` | 兩邊各自 `return` |
| `and_value` | pipeline.md 的 `(and a b)` 例子 | `a` 是 `#nil` 時先到小 block 再 `jump b3(#nil)` |
| `or_value` | `(or a b)` 的 `a` 只算一次 | 多一格 `l0`，結果用 block 參數接 |
| `globals_and_init` | 全域變數和 `fn init` | 照定義的順序 `setglobal`；`n_globals` 是 2 |
| `function_as_value_and_zero_arg_call` | 最外層的函式當成值；沒有參數的呼叫 | `closure f0`、`call f0()` |
| `call_args_right_to_left` | 函式的參數由右到左算，照原始碼的順序印 | `cdr` 先算，`call f0(t3, t1)` |
| `extern_call_args_right_to_left` | `extern` 的參數也由右到左 | `call e0(t3, t1)` |
| `closure_call_args_then_callee` | 呼叫 closure：參數由右到左算完，最後才算被呼叫的值 | `get a0` 排在兩個參數後面，`callc t4(t3, t1)` |
| `closure_call_callee_after_single_arg` | 同上，只有一個參數，和參數存的順序無關 | `get a0` 在 `car` 之後，`callc t2(t1)` |

### `e2e.rs`

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `return_int` | 最小的程式：`main` 回傳常數 | `pushi` 的值 tag 成 FIXNUM：42 → `42 << 3` |
| `return_nil` | `main` 回傳 `#nil` | `0b110`；也確認 `init` 回傳的 `#nil` 被丟掉，stack 上只剩一個值 |
| `return_true` | `main` 回傳 `#t` | `(1 << 3) \| 0b110` = 14 |
| `add_constants` | 內建運算 `+` 走完整條路 | 3 |
| `sub_to_negative` | `-` 的運算元順序、負數的 tag | `(- 3 10)` 是 −7，不是 7 |
| `nested_arith` | 巢狀的運算式，中間結果存進 slot 再讀出來 | `(+ (- 10 3) 5)` = 12 |
| `add_three_left_to_right` | `+` 接三個運算元，由左到右兩個兩個做 | 6 |
| `int_16_bit_edges` | `pushi` 的兩端 | 32767 + (−32768) = −1 |
| `main_is_not_first_function` | 起始程式呼叫的是 `main`，不是第一個函式 | 2，不是 1 |
| `if_computed_true_takes_then` | `if` 的條件是 `(< 1 2)` 算出來的 `#t` | 走 then，10 |
| `if_computed_false_takes_else` | `if` 的條件是 `(< 2 1)` 算出來的 `#nil` | 走 else，20 |
| `if_value_used_by_add` | `if` 不在最後一步，結果用 join block 的參數接，再拿去加；函式有 3 個 slot | 11；條件沒 push 的話會 pop 到 NIL 的 slot、得 21 |
| `call_args_in_order` | 不在最後一步的呼叫（`Inst::Call`），參數的順序 | `(+ 0 (f 10 3))`，`f` 算 `(- a b)`，得 7；順序反了得 −7 |
| `call_no_args` | 沒有參數的呼叫 | `(+ (one) 1)` = 2 |
| `call_twice_first_result_kept` | 第一次呼叫的結果存在 slot，跨過第二次呼叫還在 | `(- (f 10 3) (f 1 5))` = 7 − (−4) = 11 |
| `call_result_as_arg` | 呼叫的結果當另一個呼叫的參數 | `f(f(10, 3), 2)` = 5 |
| `call_function_defined_later` | 被呼叫的函式定義在後面、自己有 `enter`、讀兩次參數 | `(+ 1 (g 5))`，`g` 算 `(+ x x)`，得 11 |
| `call_in_if_condition` | 呼叫的結果當 `if` 的條件 | `f(1, 2)` = −1 < 0，走 then，10 |
| `call_self_recursive` | 呼叫自己（`Callee::SelfFn`，emit 用目前函式的 label），遞迴在 `+` 裡不是最後一步 | `sum(4)` = 10；每一層的 `n` 存在 slot，要在下一層回來之後還是對的 |
| `return_char`（ignore） | 字元常數 | `#\A` → `(65 << 3) \| 0b100` |
| `int_outside_16_bits` | 放不進 `pushi` 的整數，走常數池的 `load_abs` | 100000 + 1 = 100001 |
| `int_outside_16_bits_negative` | 負的大整數，常數池的字要保留正負號 | −100000 + 1 = −99999 |
| `int_just_outside_s16` | S16 邊界外面一格的兩端都走常數池；裡面的兩端見 `int_16_bit_edges` | 32768 − (−32769) = 65537 |
| `int_fixnum_extremes` | FIXNUM 29 位元的兩端，tag 過的字剛好在 i32 的兩端附近 | 268435455 − 1 = 268435454；−268435456 + 1 = −268435455 |
| `int_pool_same_value_once` | 同一個大整數用兩次；另外看 lispc 的輸出裡 `.word 800000` 只有一行 | 100000 + 100000 = 200000 |
| `int_pool_in_global_init` | 大整數當全域變數的初始值：在 `init` 裡讀常數池 | `x` = 100000，`(+ x 1)` = 100001 |
| `let_variable` | `let` 的變數寫進 slot 再讀 | `(- a 3)`，`a` = 10，得 7 |
| `if_picks_branch` | `if` 的條件是 `#nil` 時走 else | 2 |
| `call_function` | 呼叫最外層的函式，參數的順序 | `(f 10 3)` 算 `(- a b)` 得 7，不是 −7；`main` 的最後一步是 tail call |
| `global_set_by_init` | `init` 在 `main` 之前跑，全域變數的值留給 `main` | `x` = 5，`(+ x 1)` 得 6 |
| `extern_call_args_in_order` | 呼叫 `extern`（`Callee::Extern`）：`call <label>, argc`，參數的順序 | `(sub 10 3)`，組合語言算 `ldarg 0 − ldarg 1`，得 7；順序反了得 −7 |
| `extern_call_no_args` | 沒有參數的 `extern` | `(+ 1 (seven))` = 8 |
| `extern_two_labels` | 兩個 `extern`，編號要對到各自的 label | `(- (seven) (sub 10 3))` = 0 |
| `set_arg` | `set!` 參數（`WriteVar` 的 `Arg`，`starg`） | `a` 從 1 改成 5，`(+ a 1)` 得 6 |
| `set_let_variable` | `set!` `let` 變數（`WriteVar` 的 `Let`，`stlocal`） | `a` 從 1 改成 10，`(- a 3)` 得 7 |
| `set_global` | `set!` 全域變數（`WriteGlobal`、`ReadGlobal`，`stglobal`、`ldglobal`） | `x` 從 1 改成 5，`(+ x 1)` 得 6 |
| `global_unset_reads_unbound` | 全域區一開始每格是 `unbound`；全域變數的初始值呼叫的函式讀到下面還沒設定的全域變數 | `y` 是 `(2 << 3) \| 0b110` = 22；`ldglobal` 不檢查，不會 trap |
| `global_slot0_unset_reads_unbound` | slot 0 的全域變數還沒設定時讀它（初始值呼叫的函式讀自己） | 22；`GB` 指到格數的話會讀到 N |
| `global_count_word_before_gb` | 全域區前面一格是格數（interop.md），GC 從 `GB − 4` 讀 | 3 個全域變數，`[GB − 4]` = 3（raw） |
| `trap_lands_in_entry_table` | 起始程式不能佔 trap 進入點表的格子（位址 0 之後第 n 格在 4n，os.md 第 7 題） | `(+ 1 #nil)` 觸發 TYPE_ERROR，停在進入點表的 `halt`，`CAUSE` = 1 |
| `closure_no_capture_call` | 不抓變數的 `lambda`：`pushnil`、`makeclosure`；呼叫 closure 值（`callc 2`），參數的順序 | 7；順序反了得 −7 |
| `top_function_as_value` | 最外層的函式當成值（不抓變數的 closure），再呼叫 | 7 |
| `closure_one_capture` | 抓一個變數：`makeenv 1`；`lambda` 裡讀 `Cap`（`ldenv 0`） | `(- k x)`，`k` = 10，`x` = 3，得 7 |
| `closure_two_captures_in_order` | 抓兩個變數，environment 第 i 格是第 i 個 capture | `(- a b)` = 7；對調得 −7 |
| `closure_passed_and_called` | closure 傳給別的函式，在那邊 `callc`：被呼叫時 `ENV` 是 closure 的 environment | `(+ x k)`，`x` = 1，`k` = 5，得 6 |
| `closure_returned_from_function` | 函式回傳 closure，呼叫的第一個元素是運算式 `((make-adder 10) 3)` | 13；抓的參數 `n` 在函式回來之後還在 environment 裡 |
| `global_holding_closure_call` | 全域變數放 closure，讀出來（`ldglobal`）再 `callc` | `(g 2)` = 3 |
| `cons_car_cdr` | `cons`、`car`、`cdr` | `(car (cdr (cons 1 (cons 2 #nil))))` = 2 |
| `cons_car_is_first` | `cons` 的運算元順序 | `(car (cons 1 2))` = 1；順序反了得 2 |
| `set_car` | `set-car!`（`rplaca`） | 改成 9 之後 `car` 得 9 |
| `set_cdr` | `set-cdr!`（`rplacd`） | 改成 9 之後 `cdr` 得 9 |
| `tail_call_in_both_if_branches` | 最後一步的 `if`，兩個分支都是最後一步 | 走 then、走 else 各一次，都是 `(f 10 3)` = 7 |
| `tail_call_last_in_begin` | `begin` 的最後一個運算式是最後一步，前面的不是 | 7 |
| `tail_call_in_let_body` | `let` 的本體是最後一步，參數從 `let` 變數讀 | 7 |
| `tail_call_last_in_and_or` | `and`、`or` 的最後一個運算元是最後一步 | `(and #t (f 10 3))`、`(or #nil (f 10 3))` 都是 7 |
| `self_tail_call_deep_sum` | 最外層的函式在最後一步呼叫自己 3000 圈 | 1 + … + 3000 = 4501500；不換成「寫回參數、跳回開頭」會跑出主記憶體 |
| `self_tail_call_swaps_args` | 呼叫自己時新參數全部算完才覆寫 | `(swap 10 3 3)` 得 −7；算一個寫一個得 0 |
| `mutual_tail_call_deep`（min 版不跑） | 兩個函式互相在最後一步呼叫（`tailcall`）3001 圈 | 3001 是奇數，得 `#nil` |
| `tail_call_closure_argument` | 在最後一步呼叫當參數傳進來的 closure（`tailcallc`） | `(- x k)`，12 − 5 = 7 |

### `emit_tailcall.rs`

手建 LIR，不經過 parse、HIR、MIR。`main` 不在最後一步的呼叫包在 `(+ 0 ...)` 裡，確認回到呼叫者之後 stack 還對。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `tailcall_func_arg_order` | `tailcall lisp.fnN, n`：參數由右到左 push，`ldarg 0` 是第一個 | `(sub 10 3)` = 7，反了得 −7；`main` 0 個參數換成 2 個 |
| `tailcall_func_fewer_args` | 3 個參數的函式 tail call 1 個參數的函式，參數區變小 | (10 − 3) − 2 = 5；`ret` 要把整個參數區收掉，`main` 的 `+ 0` 才拿得到 |
| `tailcall_func_more_args` | 1 個參數的函式 tail call 3 個參數的函式，參數區變大 | (10 − 3) − 2 = 5；順序反了得 −11 |
| `tailcall_from_function_with_slots` | 有 `enter 2` 的函式 tail call，參數從 slot 讀，slot 要一起丟掉 | 7 |
| `mutual_tailcall_stack_bounded`（min 版不跑） | even／odd 互相 tail call 1001 圈和 1000 圈 | `#nil`、`#t`；`SP` 最深不超過 reset 值加 64 格 |
| `tailcall_extern` | `tailcall <label>, n`，label 對到 `externs[0]` | `t.sub` 算 10 − 3 = 7 |
| `tailcallc_arg_order_and_env` | `tailcallc n`：closure 在參數之後 push；被呼叫的 closure 讀自己的 environment | (10 − 3) − 2 = 5；順序反了得 −9 |
| `tailcallc_restores_caller_env` | 不在最後一步呼叫的 closure 裡面再 tail call 別的 closure，回來之後呼叫者的 `ENV` 要還原 | (10 − 3) + 100 = 107；`ENV` 沒還原得 17 |
| `self_tailcall_sum` | 呼叫自己（`SelfFn`）：寫回參數、跳回開頭 | 1 + … + 10 = 55 |
| `self_tailcall_stack_bounded` | 呼叫自己 2000 圈，stack 深度固定；兩種設定都跑 | 2001000；`SP` 最深不超過 reset 值加 64 格 |
| `self_tailcall_with_slot` | 有 local 的函式呼叫自己，每圈先寫 slot 0 再用它當新的 n | 同上，stack 深度固定。分不出跳到 `enter` 前面還是後面：`enter` 從 `FP` 算 `SP`、把 local 清成 NIL，重跑不會讓 stack 變深 |
| `self_tailcall_swaps_args` | 新參數全部算完才從 `starg 0` 開始寫回 | `(swap 10 3 3)` 得 −7；算一個寫一個得 0 |
- `cli.rs` 沒測的檔名：沒有副檔名的 `bad`、副檔名不是 `.lisp` 的 `bad.scm`，文件沒寫要不要收。`a.b.lisp` 12/20 依目前的實作寫進 interop.md（程式名是 `a`），補了 `name_stops_at_first_dot`。另外兩支程式同名時「assembler 報 label 重複」也沒測：lispc 的每份輸出都有 `.org 516`，兩份接在一起會先因為 `.org` 往回報錯，測試分不出是哪個錯。
- `cli.rs` 的函式 label 照目前的實作用 `.fn編號`（12/20 interop.md 跟著改）。

## 之後要補的

- **端到端**：`e2e.rs` 已經有了（2026-12-20），測試直接呼叫函式庫，不需要 `main.rs`。lispc 每寫好一部分，就拿掉對應測試的 ignore，再補那部分的測試：`while`、`and`、`or`、`set!`、closure、`let-word`、其他內建運算。
- 文件「怎麼測」裡的 GC 測試和「開、關最佳化結果一樣」的測試，也要等端到端可以跑。

### `cli.rs`

每個測試在 `CARGO_TARGET_TMPDIR` 底下開一個空資料夾，寫一個原始檔 `(define g 100000) (define (main) (+ g 1))`，用 `lispc 檔名 -o out.s` 編譯。這個程式有全域變數和放不進 `pushi` 的整數，所以起始、`init`、函式、block、全域區、常數池這幾種 label 都會出現。

程式名（成功的測試都要求：有 `程式名.start`、每個 label 都以 `程式名.` 開頭、輸出給 `asm::assemble` 組譯得過）：

| 測試 | 在測什麼 | 例子 |
| --- | --- | --- |
| `name_strips_lisp_extension` | 程式名是檔名第一個 `.` 前面那段 | `bad.lisp` → `bad.start`，輸出裡沒有 `.lisp` |
| `every_label_kind_has_prefix` | 每一種 label 都有前綴，名字照 interop.md、codegen.md | `bad.start`、`bad.init`、`bad.init.b0`、`bad.fn0`、`bad.fn0.b0`、`bad.globals`、`bad.k0` |
| `name_stops_at_first_dot` | 只取第一個 `.` 前面 | `a.b.lisp` → `a`，輸出裡沒有 `a.b.` |
| `name_ignores_directory` | 只看檔名，不看資料夾 | `sub/dir/bad.lisp` → `bad` |
| `name_keeps_case` | label 分大小寫，程式名不轉小寫 | `Bad.lisp` → `Bad` |
| `name_with_underscore_and_digit` | 數字、`_` 不在開頭可以用 | `prog_2.lisp` |
| `name_starting_with_underscore` | 只禁止數字開頭，`_` 開頭可以 | `_x.lisp` |

不合法的檔名（都要求：結束碼不是 0、stderr 有訊息、沒有產生 `out.s`；不比訊息的文字）：

| 測試 | 檔名 | 為什麼不合法 |
| --- | --- | --- |
| `reject_dash` | `my-prog.lisp` | `-` 不在 label 的字元裡 |
| `reject_leading_digit` | `1st.lisp` | 數字開頭 |
| `reject_only_digit` | `0.lisp` | 數字開頭（`0` 是邊界） |
| `reject_space` | `my prog.lisp` | 空白 |
| `reject_question_mark` | `empty?.lisp` | `?`，interop.md 舉的 Lisp 名字字元 |
| `reject_bang` | `set!.lisp` | `!`，同上 |
| `reject_non_ascii` | `貓.lisp` | 「英文字母」只有 ASCII |
