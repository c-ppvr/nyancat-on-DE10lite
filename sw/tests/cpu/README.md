# CPU 指令測試程式（第一批）

這個資料夾放 CPU 的指令測試程式，用組合語言寫，一支程式一個檔案。載入這些程式、檢查結果的 testbench 不在這裡。

範圍是 spec「CPU 的指令分兩批做」的第一批：規格檔裡不是 alias、不是 `[opt]`、也不在第二批 18 條裡的 64 條指令，加上第一批會碰到的 trap 和 vblank 中斷。第二批的指令（`cons`、`callc` 這類）12/22 前在 CPU 上會觸發 UNIMPL，模擬器卻會執行，所以這裡的程式一條都不用。

## 怎麼跑

```bash
python3 sw/tests/cpu/check.py              # 全部
python3 sw/tests/cpu/check.py trap_        # 只跑名稱含有 trap_ 的
```

`check.py` 對每支 `.asm`：

1. 用 `tools/asm` 組譯成 `build/hex/tests/cpu/<名稱>.hex`（[project-structure.md](../../../docs/project-structure.md) 定的位置）。
2. 用 `emu --min` 執行，因為 CPU 是 min 版，`[opt]` 的指令要觸發 UNIMPL。
3. 拿模擬器的 stdout 和檔案開頭寫的答案比。

另外它會擋三件事：

- 有程式用到第二批的指令。
- 名稱不是 `unimpl_` 開頭的程式用到 `[opt]` 的指令。
- 有第一批的指令沒有任何一支程式在 `; tests:` 裡列它。第一批的清單從 `docs/slm32-v0.2.4.toml` 算出來，不是手抄的；第二批的 18 條寫在 `check.py` 的 `BATCH2`，照抄 spec。

全部通過時最後一行是 `all 64 batch-1 instructions have a test`，狀態碼 0。

`check.py` 會先在 `tools/` 跑 `cargo build`。工作區的 `tools/` 改到一半、編不過的時候，可以用環境變數 `CPU_TEST_TOOLS` 指向另一份 `tools/`（例如從某個 commit 解出來的），改用那一份的 assembler 和模擬器。

## 一支程式的開頭

```asm
; dup: ... a -- ... a a
; Copies the top. The value under it must not change.
; Uses: pushi, halt.
; tests: dup
; end: halt
; expect: sp     0x0001000c
; expect: stack  0x00000008 0x00000028 0x00000028
```

| 行 | 意思 |
| --- | --- |
| 開頭的說明 | 測什麼、答案怎麼算出來的 |
| `Uses:` | 除了被測的指令，這支程式還用到哪些指令。上板時這些要先會 |
| `tests:` | 這支程式在測哪幾條指令，`check.py` 用它算有沒有漏掉的指令 |
| `end:` | `halt`（狀態碼 0）或 `double fault`（狀態碼 1） |
| `expect:` | 模擬器的 stdout 裡要有這一行，空白多少不管。格式見 [emulator.md](../../../docs/emulator.md) 的「終端機的輸出和狀態碼」 |
| `max-steps:` | （可以沒有）指令數上限，沒寫是 100,000 |

`expect:` 的答案是照規格檔手算的，不是把模擬器的輸出抄過來。寫這些程式的時候，90 支的手算答案和模擬器全部一致，沒有發現模擬器或 assembler 的錯誤。

## CPU 的 testbench 怎麼用

照 [emulator.md](../../../docs/emulator.md) 的「和 CPU 比對」：

1. testbench 用 `$readmemh` 讀 `build/hex/tests/cpu/<名稱>.hex`，跑到 `halt` 或停機。
2. 每做完一條指令印一行 `PC 機器碼 SP TOS`，和 `emu --min --trace <檔案> <名稱>.hex` 的紀錄比。第一行不一樣的地方，就是 CPU 做錯的那條指令。
3. 停下來時再印一次系統暫存器和 stack，和 `expect:` 比。

例外：`irq_` 開頭的三支要等 vblank，在 CPU 和模擬器上中斷不會落在同一條指令，所以只能比最後的狀態，不能比逐條的紀錄。這三支在 testbench 裡要由 testbench 自己拉「vblank 待處理」：在等待的迴圈裡拉起來，等 CPU 送出「已接受」再放掉。模擬器是在第 84,000 條指令做完後拉起。

這三支的最後狀態都和中斷剛好落在哪一條指令無關：`irq_vblank` 不留 `EPC`；`irq_ie_off` 和 `irq_in_trap` 裡，中斷一定在固定的位置被接受（`IE` 打開的下一條、`iret` 回去的那一條），所以留下的 `EPC` 是固定的。

### 在第幾拍拉起 vblank（2026-12-16，Brian 選照時脈數拉起）

testbench 在第 N 拍第一次把「vblank 待處理」設成 1，N 由命令列的 `+VBLANK_CLOCK=N` 給（單位是拍）。設成 1 之後一直保持，到 CPU 送出 `irq_accepted` 才清成 0，和組員 4 的待處理位元一樣。清掉之後重新數，再過 N 拍又設成 1（2026-12-16，Brian 的 `tb_cpu` 這樣做）。所以 N 要比 vblank handler 長，不然 `iret` 之前位元又變成 1，`irq_vblank` 的主程式會一直被中斷，走不下去。中斷落在哪一條指令要看 N，所以這三支只比最後的狀態（`expect:` 的 `epc`、`cause`、`status`、`stack`），不比 trace。

其他不用中斷的測試，`IE` = 1 的時間只要超過 N 拍，就會被中斷。這些程式沒有 vblank handler，CPU 會跳到 `0x40`，結果就不對了。現在的 89 支用預設的 84,000 拍都沒有碰到這種情況。

單位：`tb_cpu` 的 `` `timescale `` 是 1 ns，時脈週期 10 ns，所以 `#` 後面的數字是 ns，不是拍數。逾時的 `+MAX_STEPS` 就是這種，1,000,000 拍要給 `+MAX_STEPS=10000000`。

N 不能隨便給。拉起得太晚，`irq_ie_off` 就測不到「IE = 0 時不進入」；拉起得太早，`irq_in_trap` 會在進 trap 之前就進中斷。下表是 2026-12-16 量的：把程式在那個位置換成 `halt`，用當時 commit 的 `tb_cpu` 跑，看停下來的時間。CPU 改了以後拍數會變，數字只是參考，接近邊界的 N 要重量。

| 測試 | N 可以用的範圍 | 理由 |
| --- | --- | --- |
| `irq_vblank` | 都可以 | `IE` 約在第 40 拍打開。在這之前拉起的話，位元會一直保持，`IE` 一打開就進入 |
| `irq_ie_off` | 0 到約 980,000 | 等待迴圈 20,000 圈，每圈 49 拍，約在第 980,000 拍跑完，`IE` 在約第 980,060 拍打開。之後才拉起的話，`0x78` 那條 `ldglobal` 讀到的是 NIL，`EPC` 也不是 `0x78` |
| `irq_in_trap` | 約 50 到約 980,000 | `trap user` 約在第 50 拍進入 handler。handler 的迴圈和上一支一樣，每圈 49 拍，約在第 980,060 拍做完。太早拉起的話，`IE` 打開以後、`trap` 之前就會進中斷 |

三支都能用的是 100 到 970,000。`irq_ie_off` 和 `irq_in_trap` 不管 N 是多少都要跑約 980,000 拍，逾時要設在 1,000,000 拍（10 ms 模擬時間）以上。

驗證計畫要求「在不同的時間點拉起」，目的是讓 vblank 落在一條指令的每一個 state，確認被中斷的指令有做完、中斷在下一條指令開始前才進入。三支裡只有 `irq_vblank` 在等的時候 `IE` = 1、`in_trap` = 0，拉起後會馬上進入，所以 N 的掃描用它做。`irq_ie_off`、`irq_in_trap` 不管 N 落在哪一拍，中斷都要等到固定的位置才進入，掃描它們測不到新的東西。

做法：選一個起點（例如 1,000），往後一拍一拍加，涵蓋 `irq_vblank` 等待迴圈的一整圈。這一圈（`ldglobal 0`、`brnil loop`）量出來是 18 拍，所以 N 從 1,000 跑到 1,017。每一個 N 都要檢查兩件事：

1. 最後的狀態和 `expect:` 一樣。
2. 最後的 `epc` 等於 trace 裡 handler 的 `iret` 之後那一行的 `PC`，也就是中斷回到的那條指令。`irq_vblank` 的 `expect:` 沒有 `epc`，因為它跟 N 有關，所以要這樣比。testbench 結束時要印出 `epc`。

### 讀取要等的時候（2026-12-16）

驗證計畫的「`cpu`：匯流排」：`+MEM_WAIT=K` 讓 testbench 的記憶體在每次讀取（取指令也算）後拉住 `wait_request` K 拍，等待的那幾拍 `readback` 是 x，最後一拍才給資料。K 預設是 0，和不等的時候一樣。trace 不記時間，所以 K 是多少，trace 都要和模擬器一樣；`irq_` 那三支照樣只比最後的狀態。

每次讀取剛好多 K 拍：`bringup` 有 16 次取指令和 3 次補 cache，共 19 次讀取，K = 0、1、2、5 量到 133、152、171、228 拍，每多 1 個 K 剛好多 19 拍。

K 大的時候整支程式變慢，上面「在第幾拍拉起 vblank」那張表的拍數會跟著變大。K = 5 時 `irq_ie_off` 和 `irq_in_trap` 要跑約 1,680,000 拍，`+MAX_STEPS` 要給 17,000,000 以上。

這些程式的資料只寫在 `0x8000` 附近和程式後面的 `.word`，不會碰到 I/O 區（`0xFF00` 起）和 stack（`0x10000` 起往上）。

## 建議的上板順序

照下面的順序做，每一步只多用到前面已經通過的指令。被測的指令本身不算在「要先會的指令」裡。

### 0. 最小流程（2026-12-15 加）

這兩支是給 `decode` 只做了幾條指令時，先把取指令到最後一拍整個串起來用的，同時會用到 TOS cache 的補和寫回。

| 測試 | 測什麼 | 要先會的指令 |
| --- | --- | --- |
| `bringup` | 往前跳、往後跳各一次，各跳過一條 `pushi 9`；連續 push 4 個值寫回兩次，接著兩次 `radd` 要補；`0xfffffff8 + 8` 繞回 0 | `nop`、`halt`、`pushi`、`radd`、`jmp` 五條自己就夠 |
| `bringup_local` | 不用 `call`、`enter`，直接把 `FP` 設成 `0x8000`，寫 3 個 local（第三次要補）再換順序讀回；`stlocal 200` 的 `byte2` bit 7 是 1，要補 0 不能做符號擴充 | `pushraw`、`wrreg fp`、`pushi`、`halt` |

`bringup_local` 不能只用 `FP` = 0：reset 後 `FP` 是 0，模擬器在 `FP` = 0 時執行 `ldlocal`、`stlocal` 會停下來（「no frame」），硬體不檢查。所以要先用 `wrreg fp` 設一個 frame。

### 1. 停機和放常數

| 測試 | 測什麼 | 要先會的指令 |
| --- | --- | --- |
| `halt` | reset 後第一條就是 `halt`；所有暫存器保持 reset 值 | 無，最先做 |
| `nop` | 只有 `PC` 往前 | `pushi` |
| `pushi` | 16 位元有號數 sign-extend 再左移 3；0、1、−1、32767、−32768 | — |
| `pushraw` | zero-extend，`0xffff` 要變成 `0x0000ffff`；運算元可以是 label | — |
| `pushspecial` | 四個值 `(n << 3) \| 6`；四個 alias 是同一個 opcode，結果要一樣 | — |
| `pushcode` | `(位址 << 3) \| 5` | — |
| `pushptr` | `位址 \| tag`，cons、object、closure 各一次 | — |

### 2. stack 操作

| 測試 | 測什麼 | 要先會的指令 |
| --- | --- | --- |
| `dup` | 複製頂端，下面那格不變 | `pushi` |
| `drop` | 丟掉頂端 | `pushi` |
| `swap` | 對調頂端兩格，第三格不動 | `pushi` |
| `over` | 複製第二格 | `pushi` |
| `rot` | `a b c` 變成 `b c a`，第四格不動 | `pushi` |
| `pick` | `pick 0` 等於 `dup`；`pick 3` 拿到距離頂端 3 格的值 | `pushi` |

### 3. raw 算術

都用 `pushi`、`pushraw` 放運算元。`pushi -1` 是放 `0xfffffff8` 的簡單方法。

| 測試 | 測什麼 |
| --- | --- |
| `radd` | 一般相加；`0xfffffff8 + 8` 繞回 0，不 trap |
| `rsub` | 深的減頂端；`0 − 1` = `0xffffffff`，不 trap |
| `rand`、`ror`、`rxor` | 位元運算，包括高 16 位元也有 1 的值 |
| `rnot` | `~0`、`~0x1234` |
| `rshl` | 左移；移 33 只看低 5 位元，等於移 1 |
| `rshr` | 邏輯右移，左邊補 0；移 36 等於移 4 |
| `rsar` | 算術右移，補 bit 31；移 32 等於移 0 |
| `req` | 位元相等，回傳 T 或 NIL；`pushi 1` 和 `pushraw 8` 的位元一樣，算相等 |
| `rult` | 無號比較：`0xfffffff8 < 1` 是 NIL |
| `rslt` | 有號比較：`0xfffffff8`（−8）`< 1` 是 T，和 `rult` 對照 |

### 4. FIXNUM 算術

只用 `pushi`。overflow 和型別錯誤在第 11 步。

| 測試 | 測什麼 |
| --- | --- |
| `fxadd`、`fxsub` | 正數、負數的結果；tag 保持 000 |
| `fxneg` | −(5)；−(−32768) = 32768，比 `pushi` 放得到的還大 |
| `fxeq` | 相等、不相等 |
| `fxlt`、`fxle`、`fxgt`、`fxge` | 小於、大於、相等、負數各一次，四條的相等情況結果不同 |

### 5. tag 和轉換

| 測試 | 測什麼 | 要先會的指令 |
| --- | --- | --- |
| `rawfix` | 5 變成 FIXNUM 5；raw −8 變成 FIXNUM −8 | `pushraw`、`pushi` |
| `fixraw` | FIXNUM 5 變成 5；−3 保持負號 | `pushi` |
| `codeaddr` | CODE 值去掉 tag 右移 3 | `pushcode` |
| `eq` | 整個字比較；FIXNUM 0 和 NIL 不同；同位址不同 tag 的指標不同 | `pushi`、`pushnil`、`pushptr` |
| `tagof` | 回傳 tag × 8（FIXNUM 形式）：FIXNUM、NIL、CODE、cons | `pushi`、`pushnil`、`pushcode`、`pushptr` |
| `ptraddr` | 三種指標清掉低 3 位元 | `pushptr` |
| `settag` | 換掉低 3 位元，不做任何檢查 | `pushi`、`pushraw`、`pushptr` |
| `tagp` | tag 對的是 T、不對的是 NIL | `pushi`、`pushnil`、`pushcode`、`pushptr` |

### 6. 跳躍

| 測試 | 測什麼 | 要先會的指令 |
| --- | --- | --- |
| `jmp` | 跳到 label 和跳到數字，各跳過一條 `pushi 9` | `pushi` |
| `jmp_star` | pop 一個 raw 位址再跳過去；位址被 pop 掉 | `pushraw`、`pushi` |
| `brnil` | NIL 跳；T 不跳；FIXNUM 0 不是 NIL，不跳。三次都會 pop | `pushnil`、`pusht`、`pushi` |
| `brtrue` | T 跳；NIL 不跳；FIXNUM 0 跳 | `pusht`、`pushnil`、`pushi` |

### 7. 系統暫存器

| 測試 | 測什麼 | 要先會的指令 |
| --- | --- | --- |
| `rdreg` | reset 後有值的 `sp`、`fp`、`tvec`、`status`；`rdreg sp` 放的是這條指令之前的 `SP` | — |
| `wrreg` | 寫 `hp`、`hl`、`gb`、`env`、`epc`、`cause`、`status`、`fp` 再讀回；`status` 寫 3 只讀回 1，因為 bit 1（`in_trap`）唯讀 | `pushraw`、`pushnil`、`rdreg` |
| `iret` | 不在 trap 裡執行：`PC` = `EPC`，跳過一條 `pushi 9` | `pushraw`、`wrreg`、`pushi` |

### 8. 讀寫記憶體和全域變數

| 測試 | 測什麼 | 要先會的指令 |
| --- | --- | --- |
| `load_abs` | 從固定位址讀，讀程式後面的 `.word` | — |
| `store_abs` | 寫到數字位址和 label 位址，再讀回 | `pushraw`、`pushi`、`load_abs` |
| `load_32` | 位址在 stack 上；32 位元原樣讀出 | `pushraw` |
| `store_32` | 位址在深的那格、值在頂端；兩格都 pop | `pushraw`、`pushi`、`load_32` |
| `ldglobal` | 讀 `GB + 4n`，`GB` 指向程式後面的表 | `pushraw`、`wrreg` |
| `stglobal` | 寫 `GB + 4n`；第 3 格再用 `load_abs 0x800c` 讀一次，確認位址真的是 `GB + 12` | `pushraw`、`wrreg`、`pushi`、`ldglobal`、`load_abs` |

### 9. frame

`call` 會把 `ENV` 存進 frame，所以每支都先 `pushnil`、`wrreg env`：模擬器讀到沒設定過的 `ENV` 會停下來。被呼叫的函式大多直接 `halt`，讓整個 frame 留在 stack 上，從最後的 stack 就看得到每一格。

| 測試 | 測什麼 | 要先會的指令 |
| --- | --- | --- |
| `call` | frame 的每一格：兩個參數、saved FP、saved ENV、return PC、argc；`FP` 和 `SP` = `FP + 16` | `pushnil`、`wrreg`、`pushi`、`rdreg` |
| `ret` | `SP` 退到 `FP − 4 × argc` 再放結果；`FP`、`ENV`（函式裡改過）、`PC` 都恢復；參數下面那格不動 | 同上，加 `call` |
| `enter` | 3 個 local 都是 NIL，`SP` 往上 12 | `call`、`rdreg` |
| `ldarg` | 3 個參數讀出來是 1、2、3（由右往左 push） | `call` |
| `starg` | 改掉 arg1，再用 `ldarg` 讀回 | `call`、`ldarg` |
| `ldlocal` | `enter` 放的 NIL，和用 `store_32` 寫進 `FP + 20` 的值 | `call`、`enter`、`rdreg`、`radd`、`store_32` |
| `stlocal` | 寫兩個 local 再讀回 | `call`、`enter`、`ldlocal` |
| `argc` | 3 個參數得到 FIXNUM 3；frame 裡存的是 raw 3 | `call` |
| `argref` | 用 stack 上的 FIXNUM 當索引讀參數 | `call` |

### 10. 換 stack

| 測試 | 測什麼 | 要先會的指令 |
| --- | --- | --- |
| `wrreg_sp` | 在 `0x10000` 和 `0x8000` 兩個 stack 之間來回換兩次，每次換完都在新的 stack 上做 `fxadd`。有 TOS cache 時，這支測的就是規格檔實作說明 (7)：換之前要把舊的頂端寫回，換之後要重新載入或標成空的 | `pushi`、`pushraw`、`rdreg`、`store_abs`、`load_abs`、`fxadd` |

### 11. trap

每支都在進入點表放一條 `jmp handler`，handler 把 `CAUSE`、`EPC` push 上去再 `halt`。檢查三件事：進入點對、`CAUSE` 和 `EPC` 對、出錯的指令沒有留下任何效果（precise：運算元還在 stack 上，沒有多 push 或 pop）。

| 測試 | 測什麼 |
| --- | --- |
| `trap` | `trap user`：`EPC` 是下一條、進入點 `0x200`；handler `iret` 回去後 `in_trap` 清掉 |
| `trap_type_error_fxadd` | 頂端不是 FIXNUM |
| `trap_type_error_fxlt` | 深的那格不是 FIXNUM，比較指令 |
| `trap_type_error_codeaddr` | FIXNUM 不是 CODE |
| `trap_type_error_ptraddr` | CODE 不是指標 |
| `trap_overflow_fxadd` | 最大的 FIXNUM 加 1 |
| `trap_overflow_rawfix` | raw `0x10000000` 放不進 29 位元 |
| `trap_overflow_fxneg` | 最小的 FIXNUM 取負號 |
| `trap_bounds_ldarg` | argc = 2 時 `ldarg 2` |
| `trap_bounds_starg` | argc = 2 時 `starg 2`，要寫的值不能被 pop |
| `trap_bounds_argref` | argc = 2 時索引 2 |
| `trap_invalid_rdreg` | 保留的暫存器編號 1010，用 `.word` 手寫機器碼 |
| `trap_invalid_wrreg` | 保留的暫存器編號 1011，值不能被 pop |
| `trap_invalid_wrreg_tvec` | 本專題 `TVEC` 是唯讀的 0，寫它要 trap |
| `trap_alignment_load_32` | 讀 `0x8002` |
| `trap_alignment_store_32` | 寫 `0x8006`，位址和值都留著 |
| `trap_alignment_load_abs` | 指令裡的位址 `0x8001` |
| `trap_alignment_store_abs` | 指令裡的位址 `0x8002` |
| `trap_bad_frame` | 最外層函式 `ret` 之後 `FP` = 0，再 `ret` 一次 |
| `double_fault` | trap 裡又出錯（`ret` 時沒有 frame）：停機，`CAUSE` 是第二次的、`EPC` 是第一次的 |
| `double_fault_trap` | trap 裡執行 `trap`：一樣停機 |
| `unimpl_opt` | 11 條 `[opt]` 指令都觸發 UNIMPL；handler 數次數、把 `EPC` 加 4 再 `iret` 跳過；最後數到 11，stack 上只剩一開始放的記號 |
| `unimpl_reserved` | 規格檔沒定義的 8 個 opcode（每個保留的區段一個）也都是 UNIMPL |

### 12. 中斷（只比最後的狀態）

| 測試 | 測什麼 |
| --- | --- |
| `irq_vblank` | `IE` = 1 時 vblank 進 `0x40`，`CAUSE` = 16；`iret` 後 `STATUS` = 1（`IE` 還在、`in_trap` 清掉） |
| `irq_ie_off` | `IE` = 0 時不進中斷，但待處理一直留著；打開 `IE` 後下一條指令之前就進去，`EPC` = `0x78` |
| `irq_in_trap` | `in_trap` = 1 時（在 `trap user` 的 handler 裡）不進中斷；`iret` 後、回去的那條指令執行前就進去，`EPC` = `0x218` |

## 沒有測的

- 第二批的 18 條指令，和 `HEAP_FULL`。12/22 前 CPU 會對它們觸發 UNIMPL。
- `DIV_ZERO`：只有 `fxdiv`、`fxmod` 會觸發，它們在 min 版是 UNIMPL。
- 匯流排的「等一下」：這要 testbench 在讀取時拉住「等一下」，和程式無關。同一支程式在有等和沒等時結果要一樣，所以這裡任何一支都可以拿來用。
- 中斷在其他指令中間拉起的情況（「被中斷的指令沒有只做一半」）：這要 testbench 在不同的拍數拉起待處理。

## 寫的時候發現的事

規格檔的 UNIMPL handler 範例（「Profiles」一節）寫：

```asm
rdreg epc
pushi 4
radd
wrreg epc
iret
```

`pushi 4` 放的是 FIXNUM 4，也就是 `0x20`，`EPC` 會加 32，跳過 8 條指令。要加 4 應該用 `pushraw 4`。`unimpl_opt.asm` 和 `unimpl_reserved.asm` 用的是 `pushraw 4`。規格檔的範例要由負責人決定怎麼改。
