# 模擬器的測試

這個資料夾放模擬器的測試。模擬器本身在 `../src/`。

## judge

`judge.rs` 對 `cases/` 裡的每個測試執行一次模擬器，把結果和答案比：

1. 執行 `emu [args 裡的參數] prog.hex`，工作目錄是那個測試的資料夾。有 `expected.trace` 的測試多加 `--trace <暫存檔>`：`emu [args 裡的參數] --trace <暫存檔> prog.hex`。暫存檔放在系統的暫存目錄，比完就刪掉，不會留在 repo 裡。
2. stdout 要和 `expected.out` 一個字都不差，狀態碼要等於 `expected.code`。輸出的格式見 [emulator.md](../../../docs/emulator.md) 的「終端機的輸出和狀態碼」。有 `expected.trace` 的話，紀錄檔也要和它一個字都不差，格式見 emulator.md 的「和 CPU 比對」。
3. `args` 裡沒有 `--max-steps`（或 `-m`）的測試，judge 會加上 `--max-steps 5000000`。卡在迴圈裡的測試會印 `step limit at` 和最後的狀態（狀態碼 3），失敗時看得到卡在哪裡。一個測試跑超過 10 秒也會停掉，算失敗，這只是最後一道防線。
4. 全部跑完才報告。失敗的測試印出狀態碼、第一行不一樣的地方、兩份完整的 stdout（或紀錄）和 stderr。

stderr 不比對，模擬器可以在那裡印任何東西。

```bash
cd tools
cargo test -p emu --test judge                           # 全部
cargo test -p emu --test judge -- --nocapture            # 通過的測試也列出來
JUDGE_CASE=trap cargo test -p emu --test judge           # 只跑資料夾名稱含有 trap 的
```

模擬器要有一個叫 `emu` 的執行檔（`src/main.rs`），judge 才編譯得過。

## 一個測試

`cases/<名稱>/` 裡有：

| 檔案 | 內容 |
| --- | --- |
| `prog.hex` | 程式。`$readmemh` 的格式，一行一個 32 位元的字，第 N 行在位址 `4 × N`。開頭的註解寫這個測試在測什麼，每一行後面寫位址和原本的指令。只有 `input_missing_file` 故意沒有這個檔案 |
| `expected.out` | 照規格檔手算的 stdout |
| `expected.code` | 預期的狀態碼 |
| `args` | （可以沒有）多給模擬器的參數，用空白隔開 |
| `expected.trace` | （可以沒有）照規格檔手算的每條指令的紀錄，一行四欄：`PC`、機器碼、`SP`、TOS |

judge 把有 `expected.code` 的資料夾都當成一個測試。

## 有 `expected.trace` 的測試

這些紀錄也是 CPU 的 testbench 要對的答案：testbench 照同樣的格式印，和 `expected.trace` 比到第一行不一樣的地方，就是 CPU 做錯的那條指令。每一行是那條指令做完之後的狀態；stack 是空的時候 TOS 印 `--------`。

| 測試 | 紀錄測什麼 |
| --- | --- |
| `halt_only` | 只有一行：`halt` 也要印，stack 是空的 |
| `call_ret` | `wrreg env` pop 掉 NIL 後 stack 變空；`call` 之後 `SP` = `0x00010014`、TOS 是 frame 的 argc（raw 的 1，在 `FP + 12`）；`ret` 之後 `PC` 回到 `0x10`，`SP` 退到 `FP − 4 × argc` 再 push 結果 `0x30` |
| `trap_load_abs_misaligned` | trap 的那條照樣印，`SP`、TOS 沒變（precise）；下一行的 `PC` 是第 7 號進入點 `0x1c` |
| `trap_unimpl_reserved` | 保留的 opcode 也印一行，機器碼照原樣印 `2c000000`；下一行的 `PC` 是第 9 號進入點 `0x24` |

assembler 還沒寫好，所以 `prog.hex` 是手寫的機器碼。每個字的最高 8 位元（opcode）都用一支一次性的腳本對過規格檔的編碼（當時是 `slm32-v0.2.4.txt`，之後改成 TOML 格式的 [slm32-v0.2.4.toml](../../../docs/slm32-v0.2.4.toml)，編碼沒有變）；運算元和答案是照規格檔手算的，沒有拿任何模擬器的輸出當答案。

答案不能從模擬器的輸出複製過來。那樣模擬器讀錯規格時，答案會跟著錯（emulator.md 的「怎麼測」）。

## 會用到 trap 的測試

名稱是 `trap_` 或 `double_fault` 開頭的，位址 `0x00` 到 `0x40` 是 trap 進入點表：

- `0x00`（reset）：`jmp 0x0044`，跳到程式開頭。
- `0x04` 到 `0x40`（第 1 到 16 號）：都是 `halt`。

進入 trap 之後馬上停在那個進入點，最後的狀態就看得到 `CAUSE`、`EPC` 和 `status` 的 in_trap 位元，「停在哪個位址」也告訴你跳到了第幾號進入點（位址 ÷ 4）。程式從 `0x44` 開始。

例外：`trap_wrreg_status_in_trap` 要在 trap 裡執行指令，所以第 1 號進入點（`0x04`）放 `jmp 0x004c`，跳到 `0x4c` 的 handler。`double_fault` 和 `double_fault_trap` 要在進入點再出一次錯，所以那個進入點放的是 `ret` 或 `trap`。`trap_iret` 要從 trap 回來，所以第 1 號進入點放 `iret`。`trap_user` 要用到第 128 號進入點（`0x200`），所以進入點表佔滿 `0x000` – `0x3FC`（256 格都是 `halt`），程式從 `0x400` 開始。

## 每個測試在測什麼

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `halt_only` | reset 後的狀態 | `PC` = 0 所以停在 0；`SP` = `0x00010000`、`FP` = 0、`status` = 0、`tvec` = 0；其他暫存器沒設定過，印 `-` |
| `pushi_fxadd` | `pushi` 轉成 FIXNUM、`fxadd` | 1 → `0x08`、2 → `0x10`，相加得 `0x18`；push 一次 `SP` 加 4 |
| `pushi_negative` | 負的立即值、`fxneg` | `pushi -1` 先 sign extend 再左移 3 位 → `0xfffffff8`；`fxneg` → `0x08`；最小的 S16 `-32768` → `0xfffc0000` |
| `stack_ops` | `rot`、`swap`、`over` 的方向 | 1 2 3 → 2 3 1 → 2 1 3 → 2 1 3 1。stack 從底印到頂 |
| `stack_dup_drop_pick` | `pick n` 從頂端往下數、`pick 0` 等於 `dup`、`drop`、`dup` | 1 2 3 → `pick 2` → 1 2 3 1 → `drop` → 1 2 3 → `pick 0` → 1 2 3 3 → `pick 3` → 1 2 3 3 1 → `dup` → 1 2 3 3 1 1。頂端是第 0 格；`pick` 少算一格的話會拿到 2 |
| `rdreg_sp` | `SP` 指下一個空格；`rdreg sp` push 執行前的 `SP` | push 一個值後 `SP` = `0x00010004`，`rdreg sp` push 的就是它 |
| `wrreg_status` | `wrreg status` 只寫 IE；in_trap 唯讀，保留的位元寫入忽略 | 寫 `0xffff` 後讀回 `0x1`；再寫 `0xfffe` 後讀回 `0x0`。IE = 1 只有幾條指令，vblank 預設每 84,000 條才來一次，不會進中斷 |
| `wrreg_sp` | `wrreg sp` 先 pop 再寫（規格檔：pop stack top，寫入 special register），`SP` 剛好等於寫進去的值 | 寫 `0x00010008` 後 `pushi 7`：`0x38` 寫到 `0x00010008`，`SP` = `0x0001000c`，stack 是 `0x00010008 0x8 0x38`（前兩格是組出位址時留下的）。先寫再 pop 的話 `SP` 少 4，最後是 `0x00010008`、stack 只有兩格 |
| `wrreg_fp` | `wrreg fp` 寫進 `FP` 並 pop | `fp` = `0x00002000`、stack 是空的。沒有指令用到 `FP`，所以那裡沒有 frame 也沒關係 |
| `store_load_abs` | `store_abs`、`load_abs` | 寫到 `0x1000` 再讀回來是 `0x38`。`0x1000` 不在 `.hex` 裡，所以也測「寫過的字算有內容」，不會被「讀沒初始化的記憶體」擋下來 |
| `trap_load_abs_misaligned` | `load_abs` 的位址不是 4 的倍數觸發 ALIGNMENT（規格檔定義的 trap，不是狀態碼 2）；fault 是 precise | `load_abs 0x0002`：讀的範圍在 `.hex` 裡，避開「讀沒初始化的記憶體」。`CAUSE` = 7、`EPC` = `0x48`、停在 `0x1c`；沒有 push，stack 只有之前的 `0x08` |
| `trap_store_abs_misaligned` | `store_abs` 的位址不是 4 的倍數觸發 ALIGNMENT；fault 是 precise | `store_abs 0x1001`：`CAUSE` = 7、`EPC` = `0x48`、停在 `0x1c`；沒有 pop，`0x38` 還在 stack 上 |
| `trap_load_32_misaligned` | `load_32` 的位址不是 4 的倍數觸發 ALIGNMENT；fault 是 precise | 位址 `0x0002`：`0x0000` 這個字有內容，沒檢查對齊的話會讀到它而不 trap。`CAUSE` = 7、`EPC` = `0x48`、停在 `0x1c`；位址 `0x00000002` 還在 stack 上，沒被換成讀到的值 |
| `trap_store_32_misaligned` | `store_32` 的位址不是 4 的倍數觸發 ALIGNMENT；fault 是 precise | 位址 `0x1001`、值 `0x2a`：`CAUSE` = 7、`EPC` = `0x4c`、停在 `0x1c`；兩個都還在 stack 上 |
| `trap_load_32_misaligned_fb` | 對齊檢查排在匯流排之前：位址在 frame buffer 視窗裡但沒對齊，是 ALIGNMENT 而不是 `read frame buffer`（狀態碼 2） | `0x00100003`（低 2 bit 是 3）：`EPC` = `0x58`、停在 `0x1c`，狀態碼 0；位址還在 stack 上 |
| `trap_store_32_misaligned_sdram` | 同上：位址在 SDRAM 裡但沒對齊，是 ALIGNMENT 而不是 `write sdram` | `0x04000002`：`EPC` = `0x5c`、停在 `0x1c`；位址和值 `0x2a` 還在 stack 上 |
| `trap_load_32_misaligned_unmapped` | 同上：位址不在任何區域裡又沒對齊，是 ALIGNMENT 而不是 `unmapped address` | `0x00200002`：`EPC` = `0x58`、停在 `0x1c`；位址還在 stack 上 |
| `countdown_out` | 迴圈、`fxeq`、`brnil`、`out` | 印出 `0x18`、`0x10`、`0x08`；不相等得 NIL，跳回去；相等得 T，往下執行到 `halt` |
| `branch_nil_cond` | `brnil`、`brtrue` 只把 NIL 當成假，FIXNUM 0 是真；跳不跳都 pop 條件 | NIL 是 `(0 << 3) \| 0b110` = `0x06`。`brnil` 拿到 0 不跳、`brtrue` 拿到 0 跳、`brtrue` 拿到 NIL 不跳，停在 `0x1c`，stack 是空的。停在 `0x10`、`0x20`、`0x24` 各代表一種錯 |
| `jmp_star` | `jmp_star` pop 一個 raw 位址，`PC` = 那個位址 | `pushraw 0x10` 再 `jmp_star`，跳過 `0x0c` 的 `halt`，停在 `0x10`；位址被 pop 掉，stack 只剩之前的 `0x08` |
| `call_ret` | `call` 建 frame、`ldarg`、`ret` 拆 frame | 先把 `ENV` 設成 NIL，`call` 才不會存到沒設定過的 `ENV`。`ret` 之後 `FP` 回到 0、`SP` = `0x00010004`、stack 只剩結果 `0x30`（5 + 1） |
| `call_two_args` | 兩個參數的順序：arg0 離 `FP` 最近 | caller 先 push arg1 再 push arg0。f(7, 2) = arg0 − arg1 = 5 → `0x28`；`ldarg` 讀反會得到 −5。`ret` 後 `SP` = `0x00010008` − 8，再 push 結果 |
| `call_nested` | 函式裡再 `call`，`ret` 把 `FP` 接回上一層 | f(x) = g(x) + x、g(y) = y + 10，f(3) = 16 → `0x80`。g 的 frame 存的舊 `FP` 是 `0x00010004`；接不回去的話，f 第二次 `ldarg 0` 會讀錯 |
| `frame_locals` | `enter` 把 local 設成 NIL、`ldlocal`／`stlocal` 讀寫 `FP + 16 + 4n`、`stlocal` 會 pop | 停在函式裡面（`0x34`），stack 印出整個 frame：arg 0、header、兩個 local（`0x48`、`0x20`），上面是之後 push 的 `0x06 0x06 0x48`。`enter` 沒設 NIL 會讀到沒初始化的字（狀態碼 2）；local 位址算錯，最後的 `ldlocal 0` 會讀到 `0x20` |
| `call_enter_ret` | `ret` 把 local 和暫存的值一起丟掉 | `enter 3` 之後 `SP` = `0x00010024`，但 `ret` 照 `FP - 4 × argc` 退到 `0x00010004`。f(4) = local 2 + 4 = 9 → `0x48`；參數下面的 `0x08` 還在，stack 是 `0x08 0x48` |
| `frame_args` | `starg` 寫參數並 pop、`argc` push FIXNUM、`argref` 用 FIXNUM index 讀參數 | 停在函式裡面（`0x3c`），stack 印出整個 frame：`starg` 改過的 arg 1 `0x18`、arg 0 `0x28`、header，上面是 `argc` 的 `0x10`（不是 raw 的 2）、`argref 1` 的 `0x18`、`argref 0` 的 `0x28`。`argref` 沒把 index 右移 3 位的話，index 1 會變成 8 → BOUNDS |
| `global_ld_st` | `stglobal` 寫、`ldglobal` 讀 `GB + 4n`，`stglobal` 會 pop | `GB` = `0x200`，global 0、1、`0x100` 寫進 `0x18`、`0x28`、`0x38` 再倒過來讀，stack 是 `0x28 0x18 0x38`。`%a` 被截成 8 位元的話 `0x100` 變成 0，`ldglobal 0` 會讀到 `0x38` |
| `raw_alu_arith` | `radd`、`rsub`、`rand`、`ror`、`rxor`、`rnot`；運算元順序是 `a b -- (a OP b)`；raw 加減 wrap around、不會 OVERFLOW | 每個運算各自 push 運算元，結果都留在 stack：`7 0xffffffff 1 0x30 0xfc 0xcc 0xffffff0f`。`rsub` 順序反了第一格會是 `0xfffffff9` |
| `raw_alu_shift` | `rshl`、`rshr`、`rsar`；位移量取低 5 bits（`rshr`、`rsar` 在規格檔 v0.2.4 補上） | `1 << 31` = `0x80000000`、`1 << 33` = 2、`rshr 4` 補 0 得 `0x08000000`、`rsar 4` 補符號位元得 `0xf8000000`；位移 36 和 4 結果一樣 |
| `raw_alu_compare` | `req`、`rult`、`rslt` 返回 T（`0x0e`）/ NIL（`0x06`）（`rult`、`rslt` 在規格檔 v0.2.4 補上） | `0xffffffff` 和 1：unsigned 比是 NIL、signed 比是 T；`1 < 2` 是 T、`2 < 1` 是 NIL，順序反了會對調 |
| `fx_compare` | `fxlt`、`fxle`、`fxgt`、`fxge`、`fxeq` 返回 T / NIL（`fxlt`..`fxge` 在規格檔 v0.2.4 補上），用 signed 比 | 四條比較各比 1、2，2、2，2、1，再加 −1 和 1、`fxeq`。16 個結果都留在 stack；相等時只有 `fxle`、`fxge` 是 T；−1 < 1 用 unsigned 比會變成 NIL |
| `tag_convert` | `rawfix`、`fixraw`、`codeaddr`、`ptraddr` 在 raw 和 tagged 之間轉換 | 結果 `0x28 0xffffffff 0xfffffff8 0x123 0x10000000 0x100 0x208 0x310`。`fixraw` 要算術右移（−1 得 `0xffffffff`）、`codeaddr` 要邏輯右移（`0x80000005` 得 `0x10000000`）；`rawfix` −1 不算 OVERFLOW |
| `tag_ops` | `tagof` 用 FIXNUM 返回 tag、`settag` 只換低 3 位元、`tagp` 和 `eq` 返回 T / NIL | 結果 `0x00 0x30 0x18 0x2c 0x00 0x0e 0x06 0x0e 0x0e 0x06 0x06`。`eq` 不檢查型別（NIL == NIL 是 T）；同位址不同 tag 是 NIL |
| `trap_overflow` | `fxadd` 溢位；fault 是 precise | 用 raw 指令拼出最大的 FIXNUM `0x7ffffff8` 再加 1。`CAUSE` = 2、`EPC` = `fxadd` 自己的位址、停在 `0x08`；兩個運算元還在 stack 上 |
| `trap_unimpl_reserved` | 規格檔沒定義的 opcode 觸發 UNIMPL | `0x2c` 是保留的 opcode。`CAUSE` = 9、`EPC` = 出錯的那條、停在 `0x24` |
| `trap_wrreg_tvec` | `TVEC` 固定是 0，`wrreg tvec` 觸發 INVALID；fault 是 precise | `CAUSE` = 6、`EPC` = `wrreg` 自己的位址 `0x48`、停在 `0x18`；要寫的值 `0x100` 還在 stack 上，`tvec` 還是 0 |
| `trap_wrreg_status_in_trap` | 在 trap 裡 `wrreg status` 不會清掉 in_trap | handler 寫 `0x0001`：IE 變 1、in_trap 保留 1，讀回 `0x3`。`CAUSE` = 1、`EPC` = `0x48`（`trap` 的下一條） |
| `trap_bad_frame` | `FP` = 0 時 `ret` 觸發 BAD_FRAME | `CAUSE` = 8、停在 `0x20`；`ret` 沒有拿走 stack 頂端的值 |
| `trap_ldarg_bounds` | `ldarg` 的格數 ≥ argc 觸發 BOUNDS；fault 是 precise | argc = 1 時 `ldarg 1`：`CAUSE` = 4、`EPC` = `0x58`、停在 `0x10`、`FP` = `0x00010004`。沒有 push，stack 印出 arg 0 和整個 frame header：`0x28 0 0x06 0x54 1` |
| `trap_starg_bounds` | `starg` 的格數 ≥ argc 觸發 BOUNDS；fault 是 precise | argc = 1 時 `starg 1`：`CAUSE` = 4、`EPC` = `0x5c`、停在 `0x10`。沒有 pop，要寫的值 `0x48` 還在 stack 頂端 |
| `trap_argref_bounds` | `argref` 的 index ≥ argc 觸發 BOUNDS | argc = 2、index 2（剛好等於 argc）：`CAUSE` = 4、`EPC` = `0x60`、停在 `0x10`。index `0x10` 還在 stack 頂端 |
| `trap_argref_type` | `argref` 的 index 不是 FIXNUM 觸發 TYPE_ERROR（規格檔 v0.2.4 補上） | index 是 NIL：`CAUSE` = 1、`EPC` = `0x5c`、停在 `0x04`。沒檢查 tag 的話 `0x06 >> 3` = 0，會讀到 arg 0 而不 trap |
| `trap_fxeq_type` | `fxeq` 的運算元不是 FIXNUM 觸發 TYPE_ERROR | 兩個 NIL：沒檢查 tag 的話會 push T。`CAUSE` = 1、`EPC` = `0x4c`、停在 `0x04`，兩個 NIL 還在 stack 上 |
| `trap_fxlt_type` | `fxlt` 下面的運算元 a 不是 FIXNUM 也要 TYPE_ERROR | a 是 NIL、b 是 1：只檢查頂端的話會漏掉。`CAUSE` = 1、`EPC` = `0x4c`、停在 `0x04`，stack 是 `0x06 0x08` |
| `trap_fxadd_type` | `fxadd` 的運算元不是 FIXNUM 觸發 TYPE_ERROR | 兩個 NIL：沒檢查 tag 的話會 push `0x0c`（char）。`CAUSE` = 1、`EPC` = `0x4c`、停在 `0x04`，兩個 NIL 還在 stack 上 |
| `trap_fxsub_type` | `fxsub` 頂端的 b 不是 FIXNUM 也要 TYPE_ERROR | a 是 1、b 是 NIL：沒檢查的話會 push `0x02`（object）。`CAUSE` = 1、`EPC` = `0x4c`、停在 `0x04`，stack 是 `0x08 0x06` |
| `trap_fxneg_type` | `fxneg` 的運算元不是 FIXNUM 觸發 TYPE_ERROR | NIL：沒檢查的話會 push `0xfffffffa`。`CAUSE` = 1、`EPC` = `0x48`、停在 `0x04`，NIL 還在 stack 上 |
| `trap_rawfix_overflow` | `rawfix` 的值超出 29-bit signed 觸發 OVERFLOW | `0x10000000`（2^28）：`CAUSE` = 2、`EPC` = `0x50`、停在 `0x08`，值還在 stack 上。沒檢查的話會變成 `0x80000000` |
| `trap_fixraw_type` | `fixraw` 的值不是 FIXNUM 觸發 TYPE_ERROR | NIL：`CAUSE` = 1、`EPC` = `0x48`、停在 `0x04`，NIL 還在 stack 上 |
| `trap_codeaddr_type` | `codeaddr` 的值不是 CODE 觸發 TYPE_ERROR | FIXNUM 5（`0x28`）：`CAUSE` = 1、`EPC` = `0x48`、停在 `0x04` |
| `trap_ptraddr_type` | `ptraddr` 的值不是 cons、object、closure 觸發 TYPE_ERROR | CODE `0x85`：CODE 也是位址但不是 pointer。`CAUSE` = 1、`EPC` = `0x48`、停在 `0x04` |
| `trap_instruction` | `trap` 指令的 `EPC` 是下一條 | `trap 5`：`EPC` = `0x48`（硬體 fault 的話會是 `0x44`）、停在 `0x14` |
| `trap_user` | cause 表裡的 `user`（128）照常 trap，不會被「名字欄位的值不在表裡」的檢查擋下來 | `trap 0x80`：`CAUSE` = `0x80`、`EPC` = `0x408`、停在第 128 號進入點 `0x200`，`status` = `0x2` |
| `double_fault` | 在 trap 裡再出錯就停機 | UNIMPL 的進入點放 `ret`，`FP` = 0 再觸發 BAD_FRAME。`CAUSE` 是第二次的 8、`EPC` 保留第一次的 `0x44`；第一行是 `double fault at 0x00000024`，狀態碼 1 |
| `double_fault_trap` | 在 trap 裡執行 `trap` 指令也算 double fault | 第 1 號進入點放 `trap bounds`。`CAUSE` 是第二次的 4、`EPC` 保留第一次的 `0x48`（不是第二個 `trap` 的下一條 `0x08`）；第一行是 `double fault at 0x00000004`，狀態碼 1 |
| `trap_iret` | `iret` 回到 `EPC`、清掉 in_trap、IE 不變 | 先設 IE = 1，`trap type_error` 進去，第 1 號進入點的 `iret` 回到 `0x50`，`rdreg status` 得 `0x1`。再 `trap bounds` 是正常進入（不是 double fault）：`CAUSE` = 4、`EPC` = `0x58`、停在 `0x10`、`status` = `0x3` |
| `iret_not_in_trap` | `iret` 不檢查 in_trap | `wrreg epc` 設成 `0x10` 再 `iret`，跳過 `0x0c` 的 `halt`，停在 `0x10`；不算出錯，狀態碼 0 |

### 比硬體嚴格的檢查（狀態碼 2）

原因的寫法照 emulator.md 的「終端機的輸出和狀態碼」。出錯時印出的是那條指令做之前的狀態，指令要 pop 的值還在 stack 上（emulator.md 的「比硬體嚴格的檢查」，2026-12-10 定）。`load_8` 這類以 byte 讀寫的指令出錯時，報的是字的位址（emulator.md 的「`[opt]` 的指令」，2026-12-11 定）。

位址解碼的測試照 interfaces.md 的位址表，用完整的範圍比：不在主記憶體、I/O、frame buffer 視窗、SDRAM 四個區域裡的位址都是 `unmapped address`。超過 64 KB 的位址用 `pushraw`、`rshl`、`ror` 拼出來，再交給 `load_32` 或 `store_32`。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `error_uninit_fetch` | 取指令時讀到沒初始化的記憶體 | `.hex` 只有 `0x00` 的 `nop`，去 `0x04` 取指令時停下來，報的位址和原因的值都是 `0x04` |
| `error_uninit_load` | 讀沒初始化的記憶體（emulator.md 的例子） | `load_abs 0x1000` 停在它自己的位址 `0x04`；它沒有 push，stack 上只有之前的 `0x08` |
| `error_misaligned_pc` | `PC` 不是 4 的倍數（emulator.md 的例子） | `jmp_star` 跳到 `0x46`，在取指令時才抓到，所以停在 `0x46`；`jmp_star` 已經做完，stack 是空的 |
| `error_unset_hp` | `rdreg` 讀沒設定過的暫存器 | `unset register hp`，停在 `rdreg` 自己的位址 |
| `error_unset_epc` | 指令自己讀到沒設定過的暫存器 | 沒進過 trap 就 `iret`，要讀 `EPC` |
| `error_unset_gb` | 讀全域變數時 `GB` 沒設定過 | `ldglobal 0` 的位址是 `GB + 0`，要讀 `GB` |
| `error_misaligned_gb` | `GB` 不是 4 的倍數 | `wrreg gb` 設成 2 時不停，用到它的 `ldglobal`（`0x08`）才停；`gb` 印 `0x00000002` |
| `error_misaligned_sp` | `SP` 不是 4 的倍數 | `wrreg sp` 設成 `0x00010006` 時不停，用到它的 `pushi`（`0x18`）才停：`misaligned sp 0x00010006`。沒檢查的話字編號丟掉低 2 bit，`0x38` 會悄悄寫進 `0x00010004`。stack 照「`0x00010000` 印到 `SP − 4`」只印 `0x00010000` 那一格 |
| `error_misaligned_fp` | `FP` 不是 4 的倍數 | `wrreg fp` 設成 `0x2002` 時不停，用到它的 `ldarg 0`（`0x08`）才停：`misaligned fp 0x00002002`。`FP` 不是 0，所以不是 `no frame`；沒檢查的話會去讀 argc（`FP + 12`），變成 `uninitialized read` |
| `error_misaligned_pushptr` | `pushptr` 的位址不是 8 的倍數 | `pushptr cons 0x0004`，原因的值是指令裡的位址 4 |
| `error_pushptr_tag` | `pushptr` 的 tag 不是 cons、object、closure | `pushptr code 0x0008`：位址有對齊，只會碰到 tag 的檢查。原因是 `bad pushptr tag 0x00000005`（tag 欄位），停在 `pushptr` 自己的位址 `0x04`，stack 只有之前的 `0x08` |
| `error_unknown_cause` | `trap` 的 cause 不在 cause 表裡（1–9、16、128） | `trap 0x0a`：`unknown cause 0x0000000a`，停在 `0x04`。沒有進 trap：`epc`、`cause` 沒設定、`status` 是 0 |
| `error_trap_zero` | `trap 0` 也擋：0 不是 cause code，跳到 reset 的進入點也不是 reset | `unknown cause 0x00000000`，停在 `0x04` |
| `error_unknown_cause_irq` | 保留給外部中斷的 17–127 不能用 `trap` 觸發 | `trap 0x11`：`unknown cause 0x00000011` |
| `error_unknown_special` | `pushspecial` 的值不在 special 表裡（0–3） | `pushspecial 0x04`：`unknown special 0x00000004`，沒有 push，stack 只有之前的 `0x08` |
| `error_unknown_otype_alloc` | `alloc` 的 otype 不在 otype 表裡（1–7）；這個檢查在解碼時，排在 `HP` 沒設定過的檢查前面 | `alloc 0, 2`：報 `unknown otype 0x00000000`，不是 `unset register hp` |
| `error_unknown_otype_allocv` | `allocv` 的 otype 不在 otype 表裡 | `allocv 0x08`：`unknown otype 0x00000008`，長度 `0x10` 沒有被 pop |
| `error_ldarg_no_frame` | `FP` = 0（沒有 frame）時用到 frame | 沒 `call` 過就 `ldarg 0`。原因是 `no frame 0x00000000`（值是 `FP`），停在 `ldarg` 自己的位址 `0x04`，stack 只有之前的 `0x08`。這個檢查排在 BOUNDS 前面 |
| `error_ldlocal_no_frame` | `FP` = 0 時 `ldlocal` | 和 `error_ldarg_no_frame` 一樣：原因是 `no frame 0x00000000`，停在 `0x04`，stack 只有之前的 `0x08` |
| `error_read_write_only_io` | 讀只能寫的 I/O 暫存器 | `load_abs 0xff08` 讀 `LEDR`（interfaces.md 的 I/O 表，位址是提案） |
| `error_write_read_only_io` | 寫只能讀的 I/O 暫存器 | `store_abs 0xff00` 寫 `SW`，停在 `0x04`，要寫的 `0x5` 還在 stack 上。和上一個一樣假設要停下來；emulator.md 寫這件事由組員 4 決定 |
| `error_read_frame_buffer` | 讀 frame buffer 視窗 | `load_32` 讀 `0x00100000`，停在 `0x0c`，位址還在 stack 上 |
| `error_fb_past_window` | 視窗結尾的下一個字不算 frame buffer | `store_32` 寫 `0x00102580`：硬體只看 bit 20 會接受，模擬器報 `unmapped address`。停在 `0x18`，位址和值還在 stack 上 |
| `error_write_sdram` | 寫 SDRAM | `store_32` 寫 `0x04000000`（SDRAM 的開頭），停在 `0x10`，位址和值還在 stack 上 |
| `error_no_sdram_data` | 沒有 SDRAM 資料檔時讀 SDRAM | `load_32` 讀 `0x07fffffc`（SDRAM 的最後一個字），所以也測範圍的結尾還算 SDRAM。停在 `0x14` |
| `error_unmapped_past_sdram` | SDRAM 結尾的下一個位址 | `load_32` 讀 `0x08000000`，`unmapped address`，停在 `0x0c` |
| `error_unmapped_address` | frame buffer 和 SDRAM 之間的空隙 | `store_32` 寫 `0x00200000`：超過主記憶體的 1 MB 位址區，也不在其他區域，`unmapped address`。不管主記憶體之後設成多大，答案都不變 |

### 位址解碼和 I/O（狀態碼 0）

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `load_store_32` | `store_32`、`load_32` 讀寫主記憶體；`store_32` 的值在 stack 頂端 | 寫 `0xbeef` 到 `0x1000` 再讀回來。順序反了會寫到位址 `0xbeef` |
| `bus_fb_store_window` | frame buffer 視窗的第一個字和最後一個字都可以寫；`0xFF40` 可以寫 | 先把目前 task 設成 0，再 `store_32` 寫 `0x00100000` 和 `0x0010257c`，停在 `0x38`，stack 是空的。這幾條指令遠不到一張畫面，不會存圖檔 |
| `io_read_key` | 讀 `KEY`：沒有腳本檔時 `KEY1` 沒按，讀到 1；`KEY0` 永遠是 1 | `rand 0x3` 只留有定義的 bit 1–0，答案是 `0x3` |
| `io_swap_flag` | 寫「請交換」（`0xFF48`）之後讀回來，bit 0 是 1 | 寫偶數 `0x1234`：如果 `0xFF48` 被當成一般記憶體，`rand 0x1` 會得到 0。記號到 vblank 才清掉，這幾條指令遠不到一張畫面 |

### 參數或檔案有問題（狀態碼 64）

stdout 要是空的，原因印到 stderr，judge 不比對 stderr。

| 測試 | 測什麼 |
| --- | --- |
| `input_bad_hex` | `.hex` 裡有一行 `nothex`，不是十六進位數字 |
| `input_missing_file` | 資料夾裡沒有 `prog.hex`，judge 照樣把路徑傳給模擬器 |

### 指令數上限（`--max-steps`，寫在 `args`）

規則見 emulator.md 的「終端機的輸出和狀態碼」：取一個字並處理完算一步，包括觸發 trap 的那一條；一條指令要開始前已經滿 N 步就停，印 `step limit at` 加上現在的 `PC`，狀態碼 3。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `step_limit_loop` | `jmp` 跳回自己的無窮迴圈，`--max-steps 5` | `step limit at 0x00000004`，狀態碼 3，stack 只有 `0x08`。`expected.trace` 剛好 5 行：第 6 步沒有執行，不寫紀錄 |
| `step_limit_halt_last` | 第 2 步剛好是 `halt`，`--max-steps 2` | 照 `halt` 結束：`halt at 0x00000004`，狀態碼 0，不算到了上限 |
| `step_limit_zero` | `--max-steps 0` | 一條都不執行：`step limit at 0x00000000`，reset 後的狀態，狀態碼 3 |
| `step_limit_counts_trap` | 觸發 trap 的那一條也算一步，`--max-steps 2` | 第 2 步是保留的 opcode，觸發 UNIMPL 跳到 `0x24`；第 3 步不執行：`step limit at 0x00000024`，`CAUSE` = 9、`EPC` = `0x44`、`status` = `0x2`。沒算 trap 的話會執行 `0x24` 的 `halt` |

### `[opt]` 開關（`--min`，寫在 `args`）

規則見 emulator.md 的「`[opt]` 的指令」：`--min` 打開時，`[opt]` 指令和規格檔沒定義的 opcode 一樣觸發 UNIMPL（`EPC` 是那條指令自己的位址，指令沒有效果）；`in` 不管開關一律觸發 UNIMPL。這幾個測試都用 trap 進入點表，停在第 9 號進入點 `0x24` 就是觸發了 UNIMPL。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `min_out_unimpl` | `--min` 時 `out` 觸發 UNIMPL，不印 `out` 那一行 | `CAUSE` = 9、`EPC` = `0x48`；沒有 pop，`0x28` 還在 stack 上。`expected.trace`：觸發 UNIMPL 的 `out` 也寫一行，下一行是 `0x24` 的 `halt` |
| `min_fxmul_unimpl` | `--min` 時 `fxmul` 也觸發 UNIMPL | `EPC` = `0x4c`；兩個運算元 `0x10 0x18` 都還在 stack 上 |
| `min_non_opt_runs` | `--min` 只擋 `[opt]`，`fxadd` 照常執行 | 2 + 3 = 5 → `0x28`，停在 `0x50` 的 `halt`，沒有進 trap |
| `in_unimpl` | 沒有 `--min` 時 `in` 也觸發 UNIMPL | `EPC` = `0x44`，沒有 push，stack 是空的 |
| `min_in_unimpl` | `--min` 時 `in` 一樣觸發 UNIMPL | 同 `in_unimpl` |

沒有 `--min` 時 `out` 照常印出值，由 `countdown_out` 測。

### vblank 中斷

規則見 emulator.md 的「時間和 vblank」和規格檔的「外部中斷」。這些測試依賴預設的時間：第 84,000 條指令做完後 vblank 待處理。程式都用 trap 進入點表，停在第 16 號進入點 `0x40` 就是進了中斷。空轉用 `jmp` 跳回自己。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `vblank_interrupt` | IE = 1、`in_trap` = 0 時接受中斷 | `CAUSE` = `0x10`、`EPC` = 還沒執行的 `0x4c`（不是加 4）、停在 `0x40`，`status` = `0x3` |
| `vblank_ie_off` | IE = 0 時不接受，`--max-steps 100000` | 跑到 `step limit at 0x00000044`，`CAUSE`、`EPC` 沒設定 |
| `vblank_pending_in_trap` | `in_trap` = 1 時保持待處理，`iret` 後在返回位置的指令執行前接受 | handler 倒數約 12 萬條指令後 `iret` 到 `0x48`；`0x48` 的 `halt` 沒執行就進中斷：`CAUSE` = `0x10`（不是 trap 留下的 1）、`EPC` = `0x48`、停在 `0x40` |
| `vblank_entry_not_a_step` | 進入中斷不算一步，`--max-steps 84001` | 84,000 條後進中斷，`0x40` 的 `halt` 是第 84,001 步，照 `halt` 結束。算一步的話會是 `step limit at 0x00000040` |
| `vblank_step_limit_first` | step limit 和中斷同一輪成立時 step limit 先，`--max-steps 84000` | `step limit at 0x0000004c`，沒進中斷：`CAUSE` 沒設定、`status` = `0x1` |

### FIXNUM 乘除（`fxmul`、`fxdiv`、`fxmod`，`[opt]`）

沒有 `--min` 時模擬器自己做。規則見規格檔的 FIXNUM ALU 和 emulator.md 的「`[opt]` 的指令」。FIXNUM n 是 `n << 3`；負數用 `pushi` 的 signed 立即值。trap 的測試用 trap 進入點表，兩個運算元都還在 stack 上（precise）。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `fx_mul` | 乘法，含負數和範圍的邊界 | 6 × 7 → `0x150`、−6 × 7 → `0xfffffeb0`、−2¹⁴ × 2¹⁴ = −2²⁸ 是 FIXNUM 最小值，不是 OVERFLOW → `0x80000000`。取值時沒保留正負號的話負數會錯 |
| `fx_div` | 往 0 截斷 | 7 ÷ 2 = 3、−7 ÷ 2 = −3（`0xffffffe8`，不是 −4）、7 ÷ −2 = −3、−8 ÷ −2 = 4 |
| `fx_mod` | 正負號跟著被除數 | 7 mod 2 = 1、−7 mod 2 = −1（`0xfffffff8`）、7 mod −2 = 1（跟著除數的話是 −1）、−8 mod 3 = −2 |
| `trap_fxmul_overflow` | 乘積超出 29 位元 signed | 2¹⁴ × 2¹⁴ = 2²⁸ > 2²⁸ − 1：`CAUSE` = 2、`EPC` = `0x4c`、停在 `0x08` |
| `trap_fxdiv_zero`、`trap_fxmod_zero` | 除以 0 | `CAUSE` = 3、`EPC` = `0x4c`、停在 `0x0c` |
| `trap_fxmul_type` | 運算元不是 FIXNUM | NIL × 1：`CAUSE` = 1、停在 `0x04` |
| `trap_fxdiv_type_before_zero` | 不是 FIXNUM 又除以 0 時先 TYPE_ERROR（emulator.md，提案） | NIL ÷ 0：`CAUSE` = 1，不是 3 |
| `trap_fxdiv_min_overflow` | MIN ÷ −1 觸發 OVERFLOW（規格檔沒寫，emulator.md，提案） | −2²⁸ 用 raw 指令組出 `0x80000000`，÷ −1：`CAUSE` = 2、`EPC` = `0x54`、停在 `0x08` |

`trap_fxdiv_type_before_zero` 和 `trap_fxdiv_min_overflow` 測的是提案，全組決定不一樣的話要改。

### byte / halfword 讀寫（`load_8`、`load_16`、`store_8`、`store_16`，`[opt]`）

規則見 emulator.md 的「`[opt]` 的指令」：以字為單位讀寫，小端（位址 `a + k` 是 bit `8k+7 : 8k`）；寫是 read-modify-write；匯流排的錯誤報字的位址。前四個先用 `store_32` 把 `0x44332211` 寫到 `0x1000`。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `load_8_bytes` | 一個字的 4 個 byte、小端、前面補 0 | 讀 `0x1000`–`0x1003` 得 `0x11 0x22 0x33 0x44`；大端的話順序相反 |
| `load_16_halves` | 低半和高半 | `load_16 0x1000` → `0x2211`、`load_16 0x1002` → `0x4433` |
| `store_8_one_byte` | 只改一個 byte、只寫值的低 8 位 | `store_8 0x1002` 寫 `0x01ab` → 字變成 `0x44ab2211`。寫錯位置會是 `0x4433ab11` 或 `0xab332211` |
| `store_16_half` | 只改半個字、只寫值的低 16 位 | `store_16 0x1002` 寫 `0x0001beef` → `0xbeef2211` |
| `trap_load_16_misaligned`、`trap_store_16_misaligned` | 16 位元的位址是奇數觸發 ALIGNMENT，在讀之前 | `CAUSE` = 7、停在 `0x1c`；那裡沒寫過，但不會報 `uninitialized read`；沒有 pop |
| `error_load_8_uninit` | 讀到沒寫過的字，報字的位址 | `load_8 0x1001` → `uninitialized read 0x00001000`，不是 `0x1001` |
| `error_store_8_uninit` | 寫進沒寫過的字：read-modify-write 的「讀」報錯 | `store_8 0x2001` → `uninitialized read 0x00002000`，位址和值還在 stack 上 |
| `error_store_8_frame_buffer` | 寫 frame buffer 也要先讀 | `store_8 0x00100001` → `read frame buffer 0x00100000` |

### `tailcall`（`[opt]`，規格檔 v0.2.4 的提案，2026-12-11）

規則見規格檔的 `tailcall`：frame 的底 B = `FP − 4 × 舊 argc` 不變；先讀出 saved FP、saved ENV、return PC，再由低往高把新參數搬到 B；`FP` = B + 4 × 新 argc，header 寫在那裡；`SP` = `FP` + 16。這個規則還沒經過全組同意，決定不一樣的話這幾個測試要改。程式開頭都用 `pushnil`、`wrreg env` 設好 `ENV`，`call` 才存得到它。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `tailcall_same_argc` | argc 不變；`ret` 回到原本的呼叫者 | f(5) tail call g(6)，g 回傳 16 → `0x80`；回到 main 的 `0x10`，`SP` = `0x00010004`、`ENV` = NIL |
| `tailcall_grow` | argc 1 → 3，新參數蓋到舊 header；local 和暫存值丟掉 | B = `0x00010004`，新 `FP` = `0x00010010`、`SP` = `0x00010020`；g 算 500 − 20 − 3 = 477（參數順序錯就不同）；回到 `0x14`，stack 是標記 `0x38` 和 `0xee8`。`expected.trace` 的 tailcall 那行 TOS 是新 header 的 argc 3 |
| `tailcall_shrink` | argc 3 → 1 | f(1, 2, 3) 算 6，tail call g(6) 得 106；B = `0x00010004`、新 `FP` = `0x00010008`；stack 是 `0x38 0x350` |
| `error_tailcall_no_frame` | `FP` = 0 時 tailcall | `no frame 0x00000000`，停在 `0x04` |
| `min_tailcall_unimpl` | `--min` 時觸發 UNIMPL，在檢查 frame 之前 | `FP` = 0 也不報 `no frame`：`CAUSE` = 9、`EPC` = `0x48`、停在 `0x24` |

### heap 指令

規則見 emulator.md 的「heap 指令」。程式開頭用 `wrreg hp`、`wrreg hl` 設 `HP` = `0x2000`、`HL` = `0x2100`（有的測試另外設 `HL`），最後的狀態也比 `hp`、`hl`，所以測得到 `HP` 有沒有照大小前進。trap 的測試用 trap 進入點表，trap 都是 precise：stack 和 `HP` 沒改。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `heap_cons_car_cdr` | `cons`、`car`、`cdr` | 結果 `0x2001`（tag 001）、`HP` = `0x2008`；car `0x08`、cdr `0x10` |
| `heap_rplac` | `rplaca`、`rplacd` 改兩格，pair 留在 stack 上 | 讀回 `0x28`、`0x30` |
| `trap_heap_full_cons` | 剛好用到 `HL` 不算超過，多一個 cons 就 HEAP_FULL | `HL` = `0x2008`：第一個成功，第二個 `CAUSE` = 5、停在 `0x14`，`HP` 還是 `0x2008`，3、4 還在 stack 上 |
| `trap_car_nil` | NIL 不是 cons | TYPE_ERROR，停在 `0x04` |
| `heap_alloc` | 大小取到 8 的倍數、header 的格式、`objlen`、`objtype` | `alloc 1, 2` 佔 16 byte → `HP` = `0x2010`；`alloc 1, 3` 佔 16 → `0x2020`；header `0x01000002`、`0x01000003` |
| `heap_objset_objref` | `objset` 後 `objref` 讀回，object 留在 stack 上 | 第 1 格 `0x48`、第 0 格 `0x38` |
| `heap_allocv` | `allocv` 從 stack 拿長度 | 長度 3、type 2 → `objlen` `0x18`、`objtype` `0x10` |
| `trap_objref_bounds` | index 等於長度 | BOUNDS，停在 `0x10` |
| `trap_objref_negative` | 負的 index（提案） | BOUNDS |
| `trap_objref_index_type` | index 不是 FIXNUM（提案） | TYPE_ERROR |
| `trap_objref_not_object` | 對 cons 做 `objref`，object 的 tag 最先檢查 | TYPE_ERROR |
| `trap_allocv_negative`、`trap_allocv_type` | `allocv` 的長度是 −1、NIL | BOUNDS、TYPE_ERROR，`HP` 還是 `0x2000` |
| `trap_allocv_too_long` | 長度 65,536 放不進 16 位元（提案） | BOUNDS |
| `trap_heap_full_alloc` | `alloc` 剛好用到 `HL` 可以，再配置 8 byte 就 HEAP_FULL | `HL` = `0x2010`；`alloc 1, 0` 也佔 8 byte |
| `error_objref_uninit` | payload 不初始化 | 讀 `0x2004` → `uninitialized read 0x00002004`，狀態碼 2 |
| `error_misaligned_hp` | `HP` 不是 8 的倍數，用到時才停 | `HP` = `0x2004`，`cons` 時 `misaligned hp 0x00002004`，狀態碼 2 |

標「提案」的三個測試，全組決定不一樣的話要改。

### closure 和 environment

規則見 emulator.md 的「closure 和 environment 的指令」。`HP`、`HL` 的設定和 heap 那組一樣；用到 `call`、`callc` 的測試開頭先把 `ENV` 設成 NIL。

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `env_makeenv_ldenv` | `makeenv` 的順序（最深的放第 0 格）、header、`ldenv` | `ldenv 0` → `0x08`、`ldenv 1` → `0x10`；header `0x05000002`、`HP` = `0x2010` |
| `env_stenv` | `stenv` 寫入、value 被拿掉 | 讀回 `0x38` |
| `env_makeenv_zero` | `makeenv 0` 合法 | 佔 8 byte；`objlen` 0、`objtype` 5（`0x28`） |
| `trap_heap_full_makeenv` | 空間不夠 | HEAP_FULL，capture 還在 stack 上，`HP` 沒動 |
| `trap_ldenv_nil` | `ENV` 是 NIL | TYPE_ERROR |
| `error_ldenv_unset_env` | `ENV` 沒設定過 | `unset register env` |
| `error_ldenv_not_environment` | `ENV` 是 vector，硬體不擋 | `env not environment 0x00002002` |
| `error_ldenv_slot_range`、`error_stenv_slot_range` | 格數超出長度 | `env slot out of range 0x00000001`；`stenv` 的 value 還在 stack 上 |
| `closure_make` | closure 的兩格、tag 011 | `0x2003`；`closurecode` 回傳 raw 的 `0x40`、`closureenv` 回傳 NIL |
| `closure_with_env` | closure 裡放 environment | closure `0x200b`，`closureenv` 讀回的 environment 第 0 格是 `0x18` |
| `trap_makeclosure_type` | environment 是 FIXNUM | TYPE_ERROR |
| `trap_makeclosure_type_before_heap_full` | 型別錯又沒空間（提案） | TYPE_ERROR，不是 HEAP_FULL |
| `trap_heap_full_makeclosure` | 空間不夠 | HEAP_FULL，NIL 還在 stack 上 |
| `error_makeclosure_not_environment` | environment 是 vector | `closure env not environment 0x00002002` |
| `trap_closureenv_type`、`trap_closurecode_type` | 拿到 NIL、一般 object | TYPE_ERROR |
| `callc_frame` | `callc` 拿掉 closure 再建 frame，停在本體裡看 frame | `FP` = `0x00010004`，header `0 0x06 0x2c 1`，`ENV` = `0x2002`，`PC` = `0x30` |
| `callc_two_args` | 兩個參數時新的 `FP` 是拿掉 closure 後的 `SP`，和參數個數無關 | `FP` = `0x00010008`，header `0 0x06 0x30 2`；本體 `ldarg 0` → `0x10`、`ldarg 1` → `0x08` |
| `callc_ret` | 本體用 `ldarg`、`ldenv`，`ret` 拿回呼叫前的 `ENV` | 結果 15（`0x78`），`ENV` 回到 NIL |
| `trap_callc_type` | 拿到的不是 closure | TYPE_ERROR，參數和那個值都還在 stack 上，沒有建 frame |
| `error_callc_unset_env` | `callc` 也算讀 `ENV` | `unset register env` |
| `tailcallc_ret` | `call` 進 f，f 用 `tailcallc` 換成 g | g 的結果 106（`0x350`），回到 main 的 `0x20`，`ENV` 回到 NIL |
| `trap_tailcallc_type` | 沒有 frame 又不是 closure（提案的順序） | TYPE_ERROR，不是 `no frame` |
| `error_tailcallc_no_frame` | closure 對，但 `FP` = 0 | `no frame 0x00000000` |
| `min_tailcallc_unimpl` | `--min` 時 UNIMPL 最先 | `CAUSE` = 9，不檢查 closure 和 frame |

標「提案」的兩個測試測的是檢查的順序，全組決定不一樣的話要改。

## 還沒有的測試

下面這些要等格式或功能先定，emulator.md 的「怎麼測」列了完整的清單：

- 模擬器怎麼找到規格檔和設定檔還沒定。如果是用參數給，judge 要改成每個測試都加上那些參數。
- `wrreg sp` 換過 stack 之後，最後的狀態怎麼印 stack 還沒定。現在的答案都假設 stack 底是 `0x00010000`。
- 「比硬體嚴格的檢查」的其他情況：
  - I/O 範圍內沒列在表上的位址（例如 `0xFF0C`）：要等組員 4 決定。
  - 讀 `SW`：指令列參數的名字還沒定。
  - 超過主記憶體大小的位址：主記憶體大小的預設值還沒定。
  - `SP`、`FP`、`HP` 沒對齊：`SP` 比 `0x00010000` 低時 stack 怎麼印還沒定；`FP`、`HP` 要用到 frame 或配置記憶體的指令，比較複雜，之後再寫。
  - `ldenv`、`stenv`、`makeclosure` 的 environment 檢查：要先在 heap 上配置 object。
- 參數或檔案有問題：程式大到放不進主記憶體（主記憶體大小還沒定）、不認得的參數（參數還沒定）。
- `[opt]` 指令的開關、腳本檔：第二版才有。
- 畫面存成圖檔、vblank 中斷：圖檔的格式和設定檔還沒定。
- LED、七段：印出來的那一行格式還沒定。
