# CPU 內部的模組和資料路徑

Dec 14, 2026 · [Brian Duan](https://github.com/iceice666)

> **狀態（2026-12-14）**：組員 1 在 12/14 逐題選定的設計，還沒有實作。本檔只有設計，沒有 Verilog。這些都是 CPU 內部的事，不改任何介面，所以不用全組同意。標「Claude 整理」的地方不是討論時選的，是整理時為了把表填完整補上的，要負責人確認；還沒定的事整理在最後一節。

這份文件回答四件事：CPU 裡面有哪些模組、每個模組放什麼、一條指令的每一拍誰在改什麼、每條指令要讀寫哪些位址。

和其他文件的關係：

- 指令的行為以 [slm32-v0.2.4.toml](../slm32-v0.2.4.toml) 為準。
- state 怎麼走、每個 strobe 什麼時候拉，以 [cpu-fsm.md](cpu-fsm.md) 和 [`rtl/cpu/fsm.v`](../../rtl/cpu/fsm.v) 為準。本檔對 `fsm.v` 只有一項改動：錯誤輸入的埠改成 `run_fault`、`exec_fault`，行為不變，見「錯誤在哪裡檢查」。組員 1 已經改好。
- CPU 對外的線以 [interfaces.md](../interfaces.md) 的 B1–B5、I2–I4 為準。
- CPU 裡面模組之間的線，照本檔一條一條列在 [cpu-interfaces.md](cpu-interfaces.md)（接線圖和接線表）。兩邊不一致時以本檔為準。
- 同時出現兩種錯誤時先報哪一個，以模擬器（`tools/emu/`）為準，因為 CPU 和模擬器的 trace 要一行一行比。

## 模組一覽

這張表用中文名稱。Verilog 的模組名和埠名見 [cpu-interfaces.md](cpu-interfaces.md) 的「名字表」和「各模組的埠」（2026-12-14 取的）。

| 模組 | 現況 | 有沒有暫存器 | 做什麼 |
| --- | --- | --- | --- |
| `fsm` | 已寫好 | 有 | 走 state，數讀寫次數，拉 strobe。不知道現在是哪一條指令 |
| `pc` | 已寫好 | 有 | 32 bit 的 `PC`，有 `write_enable` 和 `write_data` |
| `alu` | 已寫好 | 沒有 | 算術、邏輯、移位、比較、tag 操作。直接看 opcode |
| `decode` | 只有宣告（原本寫到一半，2026-12-14 稍晚組員 1 清掉重寫） | 沒有 | 唯一認得 opcode 的地方。看指令和「現在是第幾次讀寫」，輸出給各模組的選擇碼 |
| control unit | 還沒寫 | 沒有 | 把 `decode`、`fsm`、stack unit 接起來：算讀寫次數、分辨這一次讀寫是誰的、決定每個暫存器哪一拍寫入 |
| stack unit | 還沒寫 | 有 | `SP`、兩格 TOS cache、cache 裡有幾個值的計數器、比對位址 |
| 指令和讀取暫存器 | 還沒寫 | 有 | IR，加上 4 個讀取暫存器 `R0`–`R3` |
| 系統暫存器 | 還沒寫 | 有 | `FP`、`HP`、`HL`、`ENV`、`GB` |
| trap 模組 | 還沒寫 | 有 | `EPC`、`CAUSE`、`STATUS`，和進出 trap 的規則 |
| 檢查模組 | 還沒寫 | 沒有 | 判斷這條指令有沒有錯、cause 是多少 |
| 位址選擇 | 還沒寫 | 沒有 | 這一拍送到匯流排的位址 |
| 寫入資料選擇 | 還沒寫 | 沒有 | 這一拍送到匯流排的寫入資料 |
| 下一個 `PC` 選擇 | 還沒寫 | 沒有 | `PC` 的新值 |
| 結果選擇 | 還沒寫 | 沒有 | 最後一拍寫進上格的值；`rdreg` 要讀哪個系統暫存器也在這裡選 |
| `alu` 輸入選擇 | 還沒寫 | 沒有 | `alu` 的兩個輸入各從哪來 |
| 新的 `SP` 選擇 | 還沒寫 | 沒有 | `call`、`callc`、`enter`、`ret`、`wrreg sp` 的新 `SP`（2026-12-14 加） |
| 新的 `HP` | 還沒寫 | 沒有 | 配置指令的 `HP + 大小`，給檢查模組和系統暫存器的新值選擇（2026-12-14 加） |
| 系統暫存器的新值選擇 | 還沒寫 | 沒有 | `FP`、`ENV`、`HP` 最後一拍要存的值（2026-12-14 加） |
| `cpu` | 只有宣告 | 沒有 | 只接線，裡面不放邏輯 |

三條分工的原則：

- **`fsm` 不知道指令，`decode` 不知道 cache。** 兩邊的事由 control unit 接起來。
- **只有 `decode` 認得 opcode。** 其他模組只照選擇碼做事。例外是 `alu`，它直接看 opcode 的高 3 bit 和低 5 bit，這是指令編碼本來就設計好的。
- **`cpu.v` 只接線。** 所有選擇器都在自己的模組裡，才能單獨用一張表測。

## 一條指令裡，哪一拍改什麼

指令執行期間，`SP`、手上的值、系統暫存器、`PC` 都維持舊的值，到最後一拍才一起換。所以位址和 ALU 的輸入不會中途變，`EXECUTE` 檢查時看到的結果和最後存進去的是同一個。

| 哪一拍（`fsm` 的訊號） | 誰被寫入 |
| --- | --- |
| `ir_load` | IR |
| `rd_data_load`，這次是補 | 讀回資料放進 cache，計數器加 1 |
| `rd_data_load`，這次是指令自己的第 k 次讀 | 讀回資料放進 `Rk` |
| `mem_wr` | 記憶體。位址對到 cache 裡的值時，cache 那一格也一起改（見「比對位址」） |
| `inst_commit` | 這條指令真正的效果：`SP`、cache、計數器、系統暫存器、`PC`；`iret` 把 `in_trap` 清成 0 |
| 在 `TRAP`，`in_trap` 是 0 | `CAUSE`、`EPC`、`in_trap` 設成 1、`PC` = 4 × cause |
| 在 `TRAP`，`in_trap` 是 1 | 只改 `CAUSE`。`EPC` 和 `PC` 不動，下一拍進 `HALT` |
| 在 `IRQ` | `CAUSE` = 16、`EPC` = `PC`、`in_trap` 設成 1、`PC` = 64 |
| 在 `JUMP`、`HALT` | 沒有 |

- **「補」是唯一提早改的東西。** 補只是把 stack 的值從記憶體搬到 cache，stack 的內容沒有變。補完才出錯進 trap 時，cache 多了值，但和記憶體一樣，所以還是 precise。
- **`inst_commit` 每條指令剛好一拍，走 `TRAP` 的路線不會拉。** 出錯一定發生在這一拍之前，所以出錯的指令自動沒有留下效果。
- **`EPC` 和 `PC` 在同一拍寫。** 兩個暫存器在同一個 clock 邊緣一起換，`EPC` 存到的是舊的 `PC`。
- **`PC` 不能等到 `JUMP` 才寫。** `jmp_star` 的目的地和 `brnil` 的條件都在上格，`inst_commit` 一過就被拿走了。
- 進中斷時 `EPC` = `PC` 是對的：前一條指令在它的 `inst_commit` 已經把 `PC` 改成下一條的位址。

reset 後：`PC` = 0、`SP` = `0x0001_0000`、cache 是空的、`FP` = 0、IE = 0、`in_trap` = 0。其他系統暫存器的值沒有定義。

## stack unit

### 放什麼

- `SP`：32 bit。
- 上格、下格：各 32 bit。本檔寫成 `T` 和 `N`。
- 計數器：cache 裡有幾個值，0、1 或 2。只有 1 個時，有值的是上格。

`SP` 存的是規格定義的值，也就是把 cache 裡的值算進去之後的 `SP`。所以兩格對應的記憶體位址是固定的：

| 格子 | 對應的位址 | 什麼時候有值 |
| --- | --- | --- |
| 上格 `T` | `SP − 4` | 計數器 ≥ 1 |
| 下格 `N` | `SP − 8` | 計數器 = 2 |

`rdreg sp`、`call`（`FP` = `SP`）、`ret`、trace 都直接用 `SP`，不用換算。

### 補和寫回

- **補**：指令要用的值不在 cache 時，從記憶體讀進來。每條指令在表裡有一欄「要用幾個」（0、1、2）。計數器比它小就補：計數器是 0 時讀 `SP − 4` 放進上格；計數器是 1、要用 2 個時讀 `SP − 8` 放進下格。
- **寫回**：兩格都有值，又要再放一個時，先把下格寫回 `SP − 8`。直接改 `SP` 的指令要把還留著的值全部寫回。
- 其他時候不碰記憶體。丟掉值的時候不補，例如 `drop` 在 cache 空的時候只把 `SP` 減 4。

每條指令要補幾次、寫回幾次，由 stack unit 照計數器和這條指令的動作算出來，交給 control unit。

補哪一格看計數器就知道，因為每補一次計數器就加 1。寫回的時候計數器不變，所以要寫回兩次時（`FLUSH_SET`，cache 有 2 個值），stack unit 自己分不出現在是第一次還是第二次。這由 control unit 告訴它：一條 1 bit 的線「第幾次寫回」（2026-12-14 定）。編法（2026-12-14，組員 1 定）：這條線是「還剩幾次寫回」的 bit 1，還剩 2 次是 1、還剩 1 次是 0；`FLUSH_SET` 的 1 寫下格、0 寫上格，所以要寫兩次時先寫下格。好處是 `FLUSH_SET` 不管 cache 有 1 個還是 2 個值，寫哪一格就是這條線的值，stack unit 不用再看計數器。沒選的做法是 0 代表第一次、1 代表第二次：照字面比較好懂，但只寫回一次時 stack unit 要另外看計數器決定哪一格。兩格寫的位址不同，先寫哪一格結果都一樣。

### stack 動作

`decode` 對每條指令給一個動作。下表的 c 是補完之後的計數器。「值」由結果選擇器給。所有改動都在 `inst_commit` 那一拍。

| 動作 | 用在哪 | `SP` | cache 怎麼變 | 寫回幾次 |
| --- | --- | --- | --- | --- |
| `KEEP` | `nop`、`jmp`、`iret` | 不變 | 不變 | 0 |
| `PUSH` | 放一個值上去 | +4 | `N` ← `T`，`T` ← 值；計數器加 1，最多 2 | c = 2 時 1 次（下格） |
| `DROP1` | 拿走最上面一個 | −4 | c = 2：`T` ← `N`，計數器 1。其他：計數器 0 | 0 |
| `DROP2` | 拿走最上面兩個 | −8 | 計數器 0 | 0 |
| `REPL` | 最上面的值換掉 | 不變 | `T` ← 值；計數器不變 | 0 |
| `BIN` | 兩個變一個 | −4 | `T` ← 值；計數器 1 | 0 |
| `REPL2` | 最上面兩個都換掉（`swap`、`rot`） | 不變 | `T` ← 值，`N` ← 舊的 `T`；計數器 2 | 0 |
| `FLUSH_SET` | `call`、`enter` | 指定的值 | 計數器 0 | c 次（有值的都寫回） |
| `POP_FLUSH_SET` | `callc`、`wrreg sp` | 指定的值 | 計數器 0 | c = 2 時 1 次（下格）。上格是被拿走的那個值，不寫回 |
| `SET1` | `ret` | 指定的值 | `T` ← 值；計數器 1。下格直接丟掉 | 0 |

- `PUSH` 在 c = 0 時只有 `T` ← 值，計數器變 1。
- `SET1` 丟掉下格是對的：那是已經結束的函式的暫存值。
- 表裡「指定的值」不是 stack unit 自己算的，由「新的 `SP` 選擇」給（2026-12-14 定，見「選擇器」的「新的 `SP`」）。加減一格、兩格的那幾種動作還是 stack unit 自己算。
- 動作的名字和編號是 Claude 整理的，負責人可以改。

### 直接改 `SP` 的指令

`SP` 一跳，兩格對應的位址就不是原來的值了，所以還留在 cache 的值要先寫回去。

| 指令 | 要用幾個 | 多出來的寫入 | 做完之後 |
| --- | --- | --- | --- |
| `call` | 0 | cache 有幾個寫幾個（0–2），加上 frame 的 4 個 | 空的 |
| `callc` | 1（closure） | closure 下面那個如果在 cache，寫 1 個；加上 frame 的 4 個 | 空的 |
| `enter` | 0 | cache 有幾個寫幾個（緊接在 `call` 後面時是 0），加上 n 個 NIL | 空的 |
| `wrreg sp` | 1（新的 `SP`） | 下面那個如果在 cache，寫 1 個到舊 stack | 空的 |
| `ret` | 1（result） | 0 | 1 個：result |

- `ret` 完全不寫記憶體。result 留在上格，對應的位址變成新的 `SP − 4`。
- `wrreg sp` 不用重新載入新 stack 的值，之後要用時才補。規格檔的實作說明 (7) 允許「標記為空」。
- 進 trap、進中斷、`iret` 都不動 `SP`，cache 原樣留著。

### 比對位址

程式看不到 cache，這件事由硬體保證：每一次讀取和寫入，都拿位址和 `SP − 4`、`SP − 8` 比（只比有值的那幾格）。要靠它才會對的是指令自己的讀寫；補和寫回也照比，結果不受影響，見下面的細節。

- **讀的位址對到**：用 cache 裡的值，不用記憶體讀回來的。
- **寫的位址對到**：記憶體照寫，cache 那一格在同一拍也改成新的值。

這樣其他指令可以把 stack 當成普通的記憶體來讀寫。例如 `pick n` 直接讀 `SP − 4 × (n + 1)`，值剛好在 cache 就自動拿到 cache 的；`rot` 的第三個值、OS 用 `load_32` 讀別的 task 的 stack，都不用另外的規則。

幾個細節：

- 指令自己的第 k 次讀在 `rd_data_load` 那一拍才往下一次走，所以等資料的期間位址不變，比對用的就是送出去的那個位址。
- 補的讀取不會對到，因為它讀的是沒有值的那一格。
- 寫回的寫入一定會對到，但寫進 cache 的就是那一格自己的值，等於沒變。所以 stack unit 不用分這一次寫入是誰的，直接看 `fsm` 的 `mem_wr`（2026-12-14 定）。
- 寫入對到時馬上改 cache，不等最後一拍。寫入都在檢查之後，所以不影響 precise。
- 取指令不比對。

讀回資料前面的那個選擇器放在 stack unit 裡，因為比對是它做的：stack unit 收匯流排的讀回資料和這一拍的位址，輸出換過的讀回資料給 `R0`–`R3`。IR 直接接匯流排的讀回資料。

硬體的代價：兩個 32 bit 的相等比較器、讀回資料前面一個選擇器、cache 多一個寫入來源。`fsm` 和拍數都不變。

### 已知的邊界情況

- **一條指令寫兩次以上，而且第一次寫的位址剛好是它第二次還要用的那一格**：第二次會寫出新的值，和模擬器不同。只有 `HP` 指進 stack 最上面兩格時才會發生（`cons`、`makeclosure`）。heap 和 stack 不會重疊，正常的程式不會碰到。不處理，指令測試程式也不測。
- **`cpu-fsm.md` 原本擔心的 `store_32` 寫到新的 stack 頂端**：不再是問題。`store_32` 做完之後 cache 是空的，下一條指令要用時從記憶體補，拿到的就是剛寫的值。

### trace 的 TOS

[emulator.md](../emulator.md) 規定 trace 的第四欄印 `SP − 4` 那個字。CPU 的 cache 可能是空的，這時候值只在記憶體裡。所以 testbench 印 trace 時：計數器 ≥ 1 印上格，計數器是 0 要從記憶體拿 `[SP − 4]`。這一段是 testbench，由組員 1 自己寫。

## 指令和讀取暫存器

- IR：`ir_load` 那一拍存取回來的指令。
- `R0`–`R3`：指令自己的第 k 次讀，讀回來放 `Rk`。值到最後一拍都還在。control unit 給一條「現在存」的線，k 用它本來就算好的「指令自己的第幾次讀」（2026-12-14 定）。
- 讀最多的是 `ret`，4 次：舊的 `FP`、舊的 `ENV`、返回的 `PC`、`argc`。
- 後面的讀取可以用前面讀回來的值當位址，例如 `objset` 先讀出物件的指標放 `R0`，再用它讀 header。
- 這個模組不接 reset（2026-12-14 定）。IR 和 `R0`–`R3` 沒有規定 reset 值，而且一定是先存後用。模擬時它們在第一次存之前是 X，哪條指令用了沒存過的 `Rk` 馬上看得出來。

## 系統暫存器和 trap 模組

### 誰會寫

| 暫存器 | 在哪個模組 | 誰會寫 |
| --- | --- | --- |
| `SP` | stack unit | stack 動作 |
| `FP` | 系統暫存器 | `wrreg`、`call`、`callc`、`ret` |
| `HP` | 系統暫存器 | `wrreg`、五條配置指令 |
| `ENV` | 系統暫存器 | `wrreg`、`callc`、`ret` |
| `HL`、`GB` | 系統暫存器 | `wrreg` |
| `EPC`、`CAUSE` | trap 模組 | `wrreg`、進 trap、進中斷 |
| `STATUS` | trap 模組 | `wrreg` 只改 IE（bit 0）；`in_trap`（bit 1）由進 trap、進中斷設成 1，`iret` 清成 0 |
| `TVEC` | 沒有暫存器 | 固定讀到 0，`wrreg tvec` 是 INVALID |

`FP`、`ENV`、`HP` 的新值不只一種來源，由「系統暫存器的新值選擇」選好（見「選擇器」的「系統暫存器的新值」），系統暫存器只在最後一拍把它存進去。配置指令寫進 `HP` 的值是「新的 `HP`」算好的 `HP + 大小`，也經過這個選擇器。`HL`、`GB` 只有 `wrreg` 會寫，直接存 `T`。

`rdreg` 的選擇放在結果選擇模組裡，從三個地方拿值：stack unit、系統暫存器、trap 模組。讀哪一個由 `decode` 的結果選擇碼直接指定，每個暫存器一個碼，`rdreg tvec` 的 0 也是一個碼；結果選擇不用自己看指令裡的編號（2026-12-14 定）。`rdreg status` 讀到的是 bit 1 `in_trap`、bit 0 IE，其他是 0。

### 暫存器動作

`decode` 對每條指令給一個動作，說明最後一拍對系統暫存器做什麼（2026-12-14 定）。和 stack 動作是同一種做法：一條指令一個號碼，4 bit。同一條線接到系統暫存器、trap 模組、系統暫存器的新值選擇，各自看和自己有關的那幾種。

| 動作 | 用在哪 | 寫誰、從哪來 |
| --- | --- | --- |
| 不寫 | 其他指令 | — |
| 寫一個暫存器，共 8 種 | `wrreg` 的 `fp`、`hp`、`hl`、`env`、`gb`、`epc`、`cause`、`status` | 那個暫存器 ← `T`。`status` 只改 IE |
| 呼叫 | `call` | `FP` ← `SP` |
| 呼叫 closure | `callc` | `FP` ← `SP − 4`、`ENV` ← `R1` |
| 返回 | `ret` | `FP` ← `R0`、`ENV` ← `R1` |
| 配置 | `cons`、`alloc`、`allocv`、`makeclosure`、`makeenv` | `HP` ← 新的 `HP` |
| 離開 trap | `iret` | `in_trap` ← 0 |

- 一共 14 種，剩 2 個空號。
- `wrreg sp` 不在這裡：`SP` 在 stack unit，走 stack 動作。`wrreg tvec` 和保留的編號是 INVALID，不會走到最後一拍。
- `PC` 的改動不在這裡，由下一個 `PC` 的來源另外給。
- 這張表和動作的叫法是 Claude 照「每條指令的表」的「還要改」那一欄整理的，名字和號碼由負責人定。

### trap 模組的規則

- 一般 fault 和中斷：`EPC` = `PC`。`trap` 指令：`EPC` = `PC + 4`。
- 已經 `in_trap` 時又進 `TRAP`：`CAUSE` 改成新的，`EPC` 不動。`fsm` 會接著去 `HALT`。
- `iret` 在 `inst_commit` 把 `in_trap` 清成 0。`PC` = `EPC` 由下一個 `PC` 選擇器做。
- 輸出 `ie`、`in_trap` 給 `fsm`，輸出進入點位址 4 × cause 給下一個 `PC` 選擇器。

cause 的數字在 `TRAP`、`IRQ` 那一拍選：

| 情況 | cause |
| --- | --- |
| `trap_src` = 0（從 `DECODE` 來） | 9（UNIMPL） |
| `trap_src` = 1（`RUN` 的錯誤） | 檢查模組「早」的那一組 |
| `trap_src` = 2（`trap` 指令） | 指令裡的 `%a` |
| `trap_src` = 3（`EXECUTE` 的錯誤） | 檢查模組「晚」的那一組 |
| 在 `IRQ` | 16（VBLANK） |

檢查模組的輸出在 `TRAP` 那一拍還是對的，不用另外存：出錯的指令沒有改任何東西，檢查模組的輸入都沒變。

## 錯誤在哪裡檢查

| 入口 | 檢查什麼 | 為什麼在這裡 |
| --- | --- | --- |
| `DECODE` | UNIMPL | 看指令就知道 |
| `RUN` | `trap` 指令、`halt`、INVALID、BAD_FRAME、`ldenv`／`stenv` 的 `ENV` 型別、`load_abs`／`store_abs` 的 ALIGNMENT、大小寫在指令裡的 HEAP_FULL（`cons`、`alloc`、`makeenv`） | 只看指令和系統暫存器就知道，讀記憶體之前就擋掉 |
| `EXECUTE` | 運算元的型別、`load_32`／`store_32` 的 ALIGNMENT、BOUNDS、OVERFLOW、`allocv` 和 `makeclosure` 的 HEAP_FULL | 要看 stack 上的值，或要先讀記憶體才知道 |

- 看 stack 上的值可能要先從記憶體補，所以這類檢查排在讀完之後。`EXECUTE` 第一次進來是在全部讀完之後、任何寫入之前，這時候要用的值一定都在 cache 了。
- 其他的在讀之前就擋掉。例如 `ret` 在 `FP` 是 0 時完全不會去讀記憶體。
- 檢查模組有兩組輸出，各帶一個 cause：早的一組接 `fsm` 的 `run_fault`，晚的一組接 `exec_fault`。cause 各 8 bit，和規格檔的 cause 欄位一樣寬（2026-12-14 定）。
- `fsm.v` 原本在 `RUN` 有兩個錯誤輸入，`type_error` 和 `heap_full`，`fsm` 對它們做的事完全一樣。但從 `RUN` 進來的錯誤有五種，只有一種是型別錯誤。2026-12-14 把這兩個埠合成 `run_fault`，`EXECUTE` 那邊的 `runtime_fault` 改成 `exec_fault`。兩個埠照「在哪個 state 檢查」命名，和 `trap_src` 的常數 `TS_RUN_FAULT`、`TS_EXEC_FAULT` 對得上，也剛好對上檢查模組的兩組輸出。行為不變。

### 檢查的號碼

`decode` 給檢查模組兩個號碼，早的一個、晚的一個（2026-12-14 定）。一個號碼代表一整組檢查，同一組裡有好幾項時照表裡寫的順序報第一個。檢查模組的兩組輸出各看各的號碼。

早的，7 種，3 bit：

| 檢查 | 用在哪 |
| --- | --- |
| 不檢查 | 其他指令 |
| `%a` 是保留的編號 → INVALID | `rdreg` |
| `%a` 是保留的編號或 `tvec` → INVALID | `wrreg`（`wrreg sp` 不會中，給這個號碼或「不檢查」都一樣） |
| `FP` 是 0 → BAD_FRAME | `ret` |
| `imm16` 低 2 bit 不是 0 → ALIGNMENT | `load_abs`、`store_abs` |
| 新的 `HP` > `HL` → HEAP_FULL | `cons`、`alloc`、`makeenv` |
| `ENV` 不是 OBJECT → TYPE_ERROR | `ldenv`、`stenv` |

晚的，20 種，5 bit，剩 12 個空號：

| 檢查，照順序 | 用在哪 |
| --- | --- |
| 不檢查 | 其他指令 |
| `T`、`N` 是 FIXNUM；溢位 | `fxadd`、`fxsub` |
| `T`、`N` 是 FIXNUM | `fxeq`、`fxlt`、`fxle`、`fxgt`、`fxge` |
| `T` 是 FIXNUM；溢位 | `fxneg` |
| 溢位 | `rawfix` |
| `T` 是 FIXNUM | `fixraw` |
| `T` 是 CODE | `codeaddr` |
| `T` 是 CONS、OBJECT 或 CLOSURE | `ptraddr` |
| `T` 低 2 bit 是 0 | `load_32` |
| `N` 低 2 bit 是 0 | `store_32` |
| `byte2` < `R0` | `ldarg`、`starg` |
| `T` 是 FIXNUM；`T` 右移 3 位 < `R0`（當成無號數比） | `argref` |
| `T` 是 CONS | `car`、`cdr` |
| `N` 是 CONS | `rplaca`、`rplacd` |
| `T` 是 FIXNUM；length 在 0–65535；新的 `HP` ≤ `HL` | `allocv` |
| `N` 是 OBJECT；`T` 是 FIXNUM；index 在範圍內（看 `R0`） | `objref` |
| `R0` 是 OBJECT；`N` 是 FIXNUM；index 在範圍內（看 `R1`） | `objset` |
| `T` 是 OBJECT | `objlen`、`objtype` |
| `T` 是 NIL 或 OBJECT；新的 `HP` ≤ `HL` | `makeclosure` |
| `T` 是 CLOSURE | `closureenv`、`closurecode`、`callc` |

- 表裡寫的是「要成立的條件」，不成立就報錯；每一項報哪個 cause 見下面的「各種錯誤的條件」。
- `makeclosure` 只有晚的：型別先查，HEAP_FULL 排在後面（2026-12-16，組員 1 定，見「還沒定的事」）。早的給「不檢查」。
- 兩張表是 Claude 照「每條指令的表」的「檢查」那一欄整理的，負責人要對過；號碼由負責人定。
- `makeenv` 只用早的 HEAP_FULL，晚的不用多一種（2026-12-16）。

### 讀了才發現錯

`car`、`load_32`、`objref` 這類指令，讀取的位址來自運算元，檢查卻在讀完之後。所以運算元型別不對時，CPU 會先用那個值當位址讀一次記憶體，然後才進 trap。

這樣還是 precise，前提是**讀任何位址都不會改變任何東西**。[interfaces.md](../interfaces.md) 的 I/O 暫存器表目前符合：`SW`、`KEY`、`0xFF48` 讀了都不會變。以後有人加「讀了就會變」的暫存器時，這裡要重看。

### 各種錯誤的條件

| cause | 條件 |
| --- | --- |
| TYPE_ERROR（1） | 運算元的 tag 不是指令要的。各指令要的 tag 見「每條指令的表」 |
| OVERFLOW（2） | `alu` 的 `overflow` 輸出：`fxadd`、`fxsub`、`fxneg`、`rawfix` |
| BOUNDS（4） | `ldarg`／`starg`：`%a` ≥ `argc`。`argref`：index ≥ `argc`（當成無號數比，負的也算超出）。`objref`／`objset`：index 不在 0 到 length − 1。`allocv`：length 不在 0 到 65535 |
| HEAP_FULL（5） | `HP + 大小 > HL`。大小見 [cpu-fsm.md](cpu-fsm.md) 的「出錯和 trap 從哪裡進 `TRAP`」。`HP + 大小` 由「新的 `HP`」算，檢查模組只拿它和 `HL` 比 |
| INVALID（6） | `rdreg`／`wrreg` 的 `%a` 是 1010–1111；`wrreg tvec` |
| ALIGNMENT（7） | 位址的低 2 bit 不是 0 |
| BAD_FRAME（8） | `ret` 時 `FP` 是 0 |
| UNIMPL（9） | 不認得的 opcode、`[opt]` 指令 |

一條指令同時有兩種錯時，照表裡寫的順序報第一個。順序是照模擬器排的。

[`alu.v`](../../rtl/cpu/alu.v) 只報溢位（2026-12-14 下午組員 1 改的）：輸出原本叫 `trap`，現在叫 `overflow`；8 bit 的 `cause` 輸出拿掉了。`fxmul`、`fxdiv`、`fxmod` 原本在 `alu` 裡輸出 cause 9，那三行也拿掉了：這三條是 `[opt]`，在 `DECODE` 就被 `decode` 擋成 UNIMPL，走不到 `alu`。

檢查模組只收 `alu` 的 `overflow`，而且只在這條指令要檢查 OVERFLOW 時才看它，cause 的 2 由檢查模組自己給（2026-12-14 定；當時 `alu` 還有 `cause` 輸出，定為不接，後來組員 1 把它拿掉了）。

## 選擇器

下一個 `PC`、位址、寫入資料三個是一開始討論時定的。第四個「結果」是整理文件時發現還缺的：寫進上格的值也有十種來源，組員 1 同日確認照同一個原則放成小模組。「新的 `SP`」和「新的 `HP`」是整理接線表（[cpu-interfaces.md](cpu-interfaces.md)）時發現沒有人負責的，組員 1 在 2026-12-14 選了各自一個小模組。「系統暫存器的新值」原本畫成在系統暫存器裡面選，同日組員 1 改成也用一個小選擇器。都是純組合邏輯，選擇碼由 `decode` 給，可以像 `alu` 一樣用一張表單獨測。

符號：`imm16` 是指令的低 16 bit，`byte2` 是指令的 bit 23–16（2026-12-14 定名，照 `decode.v`；原本寫 `b2`），`ptr(x)` 是把 x 的低 3 bit 清成 0。

### 下一個 `PC`

| 情況 | 新的 `PC` |
| --- | --- |
| 一般指令 | `PC + 4` |
| `jmp`、`call` | `imm16` |
| `brnil` | `T` 等於 NIL 時 `imm16`，否則 `PC + 4` |
| `brtrue` | `T` 不等於 NIL 時 `imm16`，否則 `PC + 4` |
| `jmp_star` | `T` |
| `ret` | `R2` |
| `callc` | `R0` |
| `iret` | `EPC` |
| 進 trap、進中斷 | 4 × cause |

`PC` 的寫入時機由 control unit 決定：`inst_commit`、`TRAP`（`in_trap` 是 0 時）、`IRQ`。

### 位址

| 來源 | 用在哪 |
| --- | --- |
| `PC` | 取指令 |
| `SP − 4` 或 `SP − 8`，照 stack unit 給的「哪一格」 | 補、寫回 |
| `SP` 加上小的常數 | `call`／`callc` 的 frame、`rot` 和 `objset` 的第三個值（`SP − 12`）、`pick` |
| `FP` 加上小的常數 | frame header、local、argument |
| `FP − 4 − (T >> 1)` | `argref` |
| `FP + 16 + 4 × loop_n` | `enter`。`loop_n` 是 `fsm` 的圈數計數器 |
| `SP − 4 × (byte2 − loop_n)`、`HP + 4 + 4 × loop_n` | `makeenv` |
| `HP`、`HP + 4` | 配置指令 |
| `GB + 4 × imm16` | 全域變數 |
| `ptr(ENV) + 4 + 4 × byte2` | `ldenv`、`stenv` |
| `T`、`N` | `load_32`、`store_32` |
| `ptr(T)`、`ptr(N)`、`ptr(R0)`，加 0 或 4 | cons、closure、物件的 header |
| `ptr(N) + 4 + (T >> 1)`、`ptr(R0) + 4 + (N >> 1)` | `objref`、`objset` 的元素 |
| `imm16` | `load_abs`、`store_abs` |

這些都是「一個底加一個位移」。底有 `SP`、`FP`、`HP`、`GB`、`ENV`、`T`、`N`、`R0`、0；位移是常數或從 `byte2`、`imm16`、`loop_n` 算出來的值，有三條指令還要再加上或減掉 `T`、`N` 右移 1 位：`objref`、`objset` 是加，`argref` 是減。（2026-12-14 更正：原本寫成常數和右移的值二選一，和上表不合。）

#### 位址的號碼

`decode` 對指令自己的每一次讀寫給一個號碼，一種算式一個號碼，5 bit（2026-12-14 定）。位移不由 `decode` 算：`byte2`、`imm16`、`loop_n` 原樣接給位址選擇，由它照號碼算。位址選擇裡面要寫成「選底、選位移、相加」還是別的寫法，由負責人定，號碼只是外面的介面。

| 算式 | 用在哪 |
| --- | --- |
| `SP − 12` | `rot` 的讀和寫、`objset` 的第一次讀 |
| `SP − 4 × (byte2 + 1)` | `pick` |
| `SP − 4` | `callc` 的第一次寫 |
| `SP` | `call` 的第一次寫、`callc` 的第二次寫 |
| `SP + 4` | `call` 的第二次寫、`callc` 的第三次寫 |
| `SP + 8` | `call` 的第三次寫、`callc` 的第四次寫 |
| `SP + 12` | `call` 的第四次寫 |
| `FP` | `ret` 的第一次讀 |
| `FP + 4` | `ret` 的第二次讀 |
| `FP + 8` | `ret` 的第三次讀 |
| `FP + 12` | `ret` 的第四次讀；`ldarg`、`starg`、`argc`、`argref` 讀 argc |
| `FP + 16 + 4 × byte2` | `ldlocal`、`stlocal` |
| `FP + 16 + 4 × loop_n` | `enter` |
| `FP − 4 × (byte2 + 1)` | `ldarg`、`starg` |
| `FP − 4 − (T >> 1)` | `argref` |
| `GB + 4 × imm16` | `ldglobal`、`stglobal` |
| `imm16` | `load_abs`、`store_abs` |
| `T` | `load_32` |
| `N` | `store_32` |
| `HP` | `cons`、`alloc`、`allocv`、`makeclosure` 的第一次寫；`makeenv` 的 header |
| `HP + 4` | `cons`、`makeclosure` 的第二次寫 |
| `ptr(T)` | `car`、`objlen`、`objtype`、`closurecode`、`callc` 的第一次讀 |
| `ptr(T) + 4` | `cdr`、`closureenv`、`callc` 的第二次讀 |
| `ptr(N)` | `rplaca`、`objref` 的第一次讀 |
| `ptr(N) + 4` | `rplacd` |
| `ptr(N) + 4 + (T >> 1)` | `objref` 的第二次讀 |
| `ptr(R0)` | `objset` 的第二次讀 |
| `ptr(R0) + 4 + (N >> 1)` | `objset` 的寫 |
| `ptr(ENV) + 4 + 4 × byte2` | `ldenv`、`stenv` |
| `SP − 4 × (byte2 − loop_n)` | `makeenv` 的讀 |
| `HP + 4 + 4 × loop_n` | `makeenv` 的第 0 次寫 |

- 一共 31 種，剩 1 個空號（2026-12-16 `makeenv` 加了 2 種）。超過 32 種要加到 6 bit，`decode` 和位址選擇都要改。
- 取指令的 `PC`、補和寫回的位址不在這張表裡，那兩種由 control unit 的「匯流排聽誰的」決定。
- `imm16` 和 `byte2` 當位址或位移時補 0，不做符號擴充：規格檔裡這幾條指令的運算元是 U16、U8。
- 這張表是 Claude 照「每條指令的表」的「讀」和「寫」兩欄整理的，負責人要對過；號碼由負責人定。

取指令時用 `PC`、補和寫回時用 `SP − 4` 或 `SP − 8`，這兩種由 control unit 決定；其他時候照 `decode` 的選擇碼。補和寫回是哪一格由 stack unit 給 1 bit，0 是上格、1 是下格（2026-12-14 改；原本是 stack unit 算好位址給出來）。

### 寫入資料

| 來源 | 用在哪 |
| --- | --- |
| `T` 或 `N`，照 stack unit 給的「哪一格」 | 寫回 |
| `T`、`N` | `store_32`、`stlocal`、`cons` 等 |
| `FP`、`ENV`、`PC + 4`、`byte2` | `call`／`callc` 的 frame（`byte2` 是 `argc`） |
| NIL | `enter` |
| header：type 在 bit 31–24、bit 23–16 是 0、length 在 bit 15–0 | `alloc`（type 是 `byte2`、length 是 `imm16`）、`allocv`（length 是 `T` 右移 3 位） |
| `imm16` | `makeclosure` 的程式位址 |
| `R0` | `makeenv` 搬到 heap 的值 |
| environment 的 header：type 5、length 是 `byte2` | `makeenv` |

### 結果

最後一拍寫進上格的值。

| 來源 | 用在哪 |
| --- | --- |
| `alu` 的輸出 | 算術、邏輯、比較、tag 操作 |
| `T`、`N` | `dup`、`over`、`swap` |
| `R0`、`R1` | 從記憶體讀出來的值 |
| `decode` 給的常數 | `pushi`、`pushraw`、`pushspecial`、`pushcode`、`pushptr` |
| 系統暫存器的值，每個暫存器是一種來源；`tvec` 是 0 | `rdreg` |
| `HP` 加上 tag | 配置指令的結果 |
| `R0` 左移 3 位 | `argc` |
| `R0` 的 bit 15–0 左移 3 位 | `objlen` |
| `R0` 的 bit 31–24 左移 3 位 | `objtype` |

下格的新值只有一種來源：舊的 `T`（`PUSH`、`REPL2`）。

### 新的 `SP`

直接改 `SP` 的六條指令，最後一拍寫進 `SP` 的值。輸出接到 stack unit，stack 動作是 `FLUSH_SET`、`POP_FLUSH_SET`、`SET1` 時才用。

| 來源 | 用在哪 |
| --- | --- |
| `SP + 16` | `call` |
| `SP + 12` | `callc` |
| `T` | `wrreg sp` |
| `FP + 16 + 4 × byte2` | `enter` |
| `FP − 4 × R3 + 4` | `ret`。`R3` 是讀回來的 `argc` |
| `SP − 4 × byte2 + 4` | `makeenv`，n ≥ 2（2026-12-16） |

stack 動作分不出這五種（`call` 和 `enter` 都是 `FLUSH_SET`，`callc` 和 `wrreg sp` 都是 `POP_FLUSH_SET`），所以 `decode` 另外給一個選擇碼。

### 新的 `HP`

五條配置指令的 `HP + 大小`。大小是 4 × (n + 1) 補齊到 8 的倍數，差別只在 n 從哪來：

| n 的來源 | 用在哪 |
| --- | --- |
| 固定 8 bytes | `cons`、`makeclosure` |
| `imm16` | `alloc` |
| `byte2` | `makeenv` |
| `T` 右移 3 位 | `allocv`。`decode` 看不到 `T`，所以這個大小不能由 `decode` 算 |

輸出接到兩個地方：檢查模組拿它和 `HL` 比（HEAP_FULL），系統暫存器的新值選擇在配置指令時把它選成要存進 `HP` 的值。兩邊用的是同一個值，檢查過的和存進去的不會不一樣。

- `allocv` 的這個值在 `RUN` 還不能用：`T` 可能還沒從記憶體補進來。所以 `allocv` 的 HEAP_FULL 在 `EXECUTE` 檢查，其他四條在 `RUN`，和「錯誤在哪裡檢查」寫的一樣。
- 固定的 8 bytes 剛好等於 n = 1 時的 4 × (n + 1)，所以五條可以共用同一條公式、只換 n。這是 Claude 整理時注意到的，要不要這樣寫由負責人定。
- `wrreg hp` 寫進 `HP` 的是 `T`，不經過這個模組。

### 系統暫存器的新值

`FP`、`ENV`、`HP` 最後一拍要存的值。純組合邏輯，輸出三個值給系統暫存器；來源和存不存都照 `decode` 給的「暫存器動作」，見「系統暫存器和 trap 模組」的「暫存器動作」；存的那一拍是「生效」（2026-12-14 定）。

| 暫存器 | 來源 | 用在哪 |
| --- | --- | --- |
| `FP` | `T` | `wrreg fp` |
| `FP` | `SP` | `call` |
| `FP` | `SP − 4` | `callc` |
| `FP` | `R0` | `ret` |
| `ENV` | `T` | `wrreg env` |
| `ENV` | `R1` | `callc`、`ret` |
| `HP` | `T` | `wrreg hp` |
| `HP` | 新的 `HP` | 五條配置指令 |

- `HL`、`GB` 只有 `wrreg` 會寫，來源只有 `T`，不經過這個選擇器，直接在系統暫存器存 `T`。
- `EPC`、`CAUSE`、`STATUS` 的新值還是在 trap 模組裡面選：它們的來源跟進 trap 的規則綁在一起（`EPC` 是 `PC` 還是 `PC + 4`、cause 用哪一個）。
- 來源表是 Claude 照「每條指令的表」整理的。

### `alu` 的輸入

`alu` 的 `in1` 是 a、`in2` 是 b，算的是 a OP b。

- 二元運算：`in1` = `N`，`in2` = `T`（先放上去的是 a）。
- 一元運算：`in1` = `T`。`settag`、`tagp` 的 `in2` 是指令裡的 tag（bit 23–21）。`rawfix`、`codeaddr`、`fixraw` 的移位量 3 已經寫在 `alu` 裡面。

所以只要一條選擇線：這條指令要用 2 個值，還是 1 個。

| | `in1` | `in2` |
| --- | --- | --- |
| 用 2 個值 | `N` | `T` |
| 用 1 個值 | `T` | 指令裡的 tag |

這兩個二選一自己一個小模組（2026-12-14 定），不寫進 `alu.v`，也不和結果選擇器合在一起。

## `decode` 和 control unit

### `decode`

輸入：指令（IR），加上「現在是指令自己的第幾次讀」「第幾次寫」各 2 bit。這兩個編號是 control unit 扣掉補和寫回之後算出來的，所以 `decode` 不用知道 cache。

輸出：

| 給誰 | 內容 |
| --- | --- |
| `fsm` | `inst_undefined`、`inst_halt`、`inst_trap`、`loop_init`（迴圈指令第一圈之後還要幾圈） |
| control unit | 指令自己每圈讀幾次、寫幾次 |
| stack unit | stack 動作、要用幾個 |
| 位址選擇 | 這一次讀或寫的位址選擇碼和常數 |
| 寫入資料選擇 | 這一次寫的資料選擇碼 |
| 結果選擇 | 上格的新值從哪來，`rdreg` 讀哪個暫存器也在這個碼裡；`pushi` 這類指令的常數 |
| 下一個 `PC` 選擇 | `PC` 的來源 |
| 系統暫存器、trap 模組、系統暫存器的新值選擇 | 暫存器動作：這條指令最後一拍對系統暫存器做什麼，一個號碼。三個模組收同一條線 |
| 檢查模組 | 早的檢查、晚的檢查，各一個號碼，見「檢查的號碼」 |
| 新的 `SP` 選擇 | 新的 `SP` 是五種裡的哪一種 |
| 新的 `HP` | n 從哪來（固定、`imm16`、`byte2`、`T`） |
| `alu` 的輸入選擇 | 用 2 個值還是 1 個 |

[`decode.v`](../../rtl/cpu/decode.v) 原本輸出的 `trap`、`cause` 對應 `inst_undefined`；cause 固定是 9，由 trap 模組照 `trap_src` 給，`decode` 不用輸出。這個埠的名字定為 `inst_undefined`（2026-12-14），和 `fsm.v` 那一頭一樣。`decode.v` 同日已經改名；稍晚重寫宣告時 `cause` 這個輸出沒有留。

「每條指令的表」就是 `decode` 的真值表：一列對 `decode` 裡的一段。

### control unit

純組合邏輯。輸入是 `decode` 給的指令自己讀寫幾次、`fsm` 的 `state`、計數器和 strobe、stack unit 算好的「要補幾次」「要寫回幾次」。`decode` 的「要用幾個」和 stack unit 的計數器不接進來：它們只用來算要補幾次，那是 stack unit 的事（2026-12-14 定）。

- **算讀寫次數給 `fsm`。** 讀 = 要補的 + 指令自己的；寫 = 要寫回的 + 指令自己的。補和寫回的次數由 stack unit 給。`fsm` 的 `rd_cnt_init` 在 `DECODE` 載入，`wr_cnt_init` 在 `RUN → EXECUTE` 載入，這兩個時間點計數器都是穩定的。迴圈指令的寫回只算在第一圈（`wr_cnt_init`），第二圈以後（`wr_cnt_loop`）只有指令自己的次數。
- **分辨這一次讀寫是誰的。** 順序是 stack unit 的先做、指令自己的後做：先補、再做指令自己的讀取；先寫回、再做指令自己的寫入。所以「`fsm` 剩下的次數 > 指令自己的次數」就代表現在是 stack unit 的。指令自己的第幾次 = 指令自己的次數 − 剩下的次數。
- **告訴 stack unit 這是第幾次寫回。** 同一個減法反過來用：剩下的次數 − 指令自己的次數 = 還剩幾次寫回。要寫回兩次時，還剩 2 次是第一次，還剩 1 次是第二次；只寫回一次時 stack unit 不用看這條線。輸出 1 bit 給 stack unit，就是「還剩幾次寫回」的 bit 1：還剩 2 次是 1，還剩 1 次是 0（2026-12-14 加，同日組員 1 定編法，見「補和寫回」）。
- **把 strobe 變成各模組的寫入訊號。** `rd_data_load` 時決定放進 cache 還是 `Rk`。`inst_commit` 時讓 stack 動作、系統暫存器的寫入生效。`ir_load` 是例外，從 `fsm` 直接接到 IR，不經過 control unit：它是 1 時 IR 一定要存，不用再加條件（2026-12-14 定）。
- **`PC` 和 trap 模組的時機。** 見「一條指令裡，哪一拍改什麼」。
- **匯流排這一拍聽誰的。** 取指令用 `PC`；補和寫回用 `SP − 4`／`SP − 8` 和 `T`／`N`，哪一格看 stack unit；其他照 `decode`。`read_enable`、`write_enable` 直接接 `fsm` 的 `mem_rd`、`mem_wr`。
- **沒有人看的拍是不在乎。** `bus_select` 只在取指令、讀、寫的拍有意義；指令自己的第幾次讀、寫只在指令自己的讀寫拍有意義；第幾次寫回只在寫回的拍有意義。其他拍這四條線給什麼都可以，cpu-codes.md 的原則 2 不管它們（2026-12-14，組員 1 定）。

讀的順序沒得選：指令自己的讀取可能要用補進來的值當位址，例如 `load_32`。寫的順序對 `enter` 有差別：萬一 cache 裡的值對應的位址落在新的 local 範圍裡，先寫回、後寫 NIL，最後那一格是 NIL，和模擬器一樣。

## 每條指令的表

欄位：

- **要用**：執行前要在 cache 裡的值有幾個。不夠就補。
- **讀**：指令自己的讀取，照順序。`[x] → R0` 是讀位址 x、放進 `R0`。
- **檢查**：`R:` 在 `RUN`，`E:` 在 `EXECUTE`。同一條有好幾項時，照寫的順序報第一個。
- **寫**：指令自己的寫入，照順序。
- **stack**：stack 動作，括號裡是上格的新值。
- **還要改**：最後一拍其他暫存器的改動。沒寫 `PC` 的都是 `PC + 4`。

符號：`T` 上格、`N` 下格、`imm16` 指令低 16 bit、`byte2` 指令 bit 23–16、`ptr(x)` 清掉低 3 bit、`alu(a, b)` 是 `alu` 的輸出。`[opt]` 指令和保留的 opcode 都是 UNIMPL，不列。

這張表是 Claude 照規格檔和模擬器整理的，負責人要逐條檢查。

### 第一批（12/15）

系統和常數：

| 指令 | 要用 | 讀 | 檢查 | 寫 | stack | 還要改 |
| --- | --- | --- | --- | --- | --- | --- |
| `nop` | 0 | — | — | — | `KEEP` | — |
| `halt` | 0 | — | `R:` 去 `HALT` | — | — | — |
| `trap %a` | 0 | — | `R:` 去 `TRAP`，cause = `byte2`，`EPC` = `PC + 4` | — | — | — |
| `iret` | 0 | — | — | — | `KEEP` | `PC` ← `EPC`；`in_trap` ← 0 |
| `rdreg %a` | 0 | — | `R:` `%a` 是保留的編號 → INVALID | — | `PUSH`（那個暫存器的值） | — |
| `wrreg %a`（不是 `sp`） | 1 | — | `R:` `%a` 是保留的編號或 `tvec` → INVALID | — | `DROP1` | 那個暫存器 ← `T`；`status` 只改 IE ← `T` 的 bit 0 |
| `wrreg sp` | 1 | — | — | — | `POP_FLUSH_SET`（`SP` ← `T`） | — |
| `pushi %a` | 0 | — | — | — | `PUSH`（`imm16` 符號擴充後左移 3 位） | — |
| `pushraw %a` | 0 | — | — | — | `PUSH`（`imm16` 補 0） | — |
| `pushspecial %a` | 0 | — | — | — | `PUSH`（`byte2` 左移 3 位，低 3 bit 是 110） | — |
| `pushcode %a` | 0 | — | — | — | `PUSH`（`imm16` 左移 3 位，低 3 bit 是 101） | — |
| `pushptr %a, %b` | 0 | — | — | — | `PUSH`（`imm16`，低 3 bit 換成指令 bit 23–21） | — |

- `rdreg sp` 放上去的是這條指令執行前的 `SP`。`SP` 在指令期間不變，直接拿就是。
- `pushptr` 的 tag 和對齊、`pushspecial` 的編號，硬體不檢查。模擬器有比硬體嚴格的檢查，會停下來。

stack 操作：

| 指令 | 要用 | 讀 | 檢查 | 寫 | stack | 還要改 |
| --- | --- | --- | --- | --- | --- | --- |
| `dup` | 1 | — | — | — | `PUSH`（`T`） | — |
| `drop` | 0 | — | — | — | `DROP1` | — |
| `swap` | 2 | — | — | — | `REPL2`（`N`） | — |
| `over` | 2 | — | — | — | `PUSH`（`N`） | — |
| `rot` | 2 | `[SP − 12] → R0` | — | `[SP − 12] ← N` | `REPL2`（`R0`） | — |
| `pick %a` | 0 | `[SP − 4 × (byte2 + 1)] → R0` | — | — | `PUSH`（`R0`） | — |

- `rot` 是 a b c 變成 b c a：a 在 `SP − 12`，b 是 `N`，c 是 `T`。做完 `SP − 12` 是 b、下格是 c、上格是 a。
- `pick 0` 會讀一次 `SP − 4`。值在 cache 時靠比對位址拿到 cache 的，結果和 `dup` 一樣，只是多一次讀取。

算術和 tag：

| 指令 | 要用 | 讀 | 檢查 | 寫 | stack | 還要改 |
| --- | --- | --- | --- | --- | --- | --- |
| `radd` `rsub` `rand` `ror` `rxor` `rshl` `rshr` `rsar` `req` `rult` `rslt` `eq` | 2 | — | — | — | `BIN`（`alu(N, T)`） | — |
| `rnot` `tagof` | 1 | — | — | — | `REPL`（`alu(T)`） | — |
| `settag %a` `tagp %a` | 1 | — | — | — | `REPL`（`alu(T, 指令裡的 tag)`） | — |
| `fxadd` `fxsub` | 2 | — | `E:` `T` 或 `N` 不是 FIXNUM → TYPE_ERROR；`alu` 溢位 → OVERFLOW | — | `BIN`（`alu(N, T)`） | — |
| `fxeq` `fxlt` `fxle` `fxgt` `fxge` | 2 | — | `E:` `T` 或 `N` 不是 FIXNUM → TYPE_ERROR | — | `BIN`（`alu(N, T)`） | — |
| `fxneg` | 1 | — | `E:` `T` 不是 FIXNUM → TYPE_ERROR；溢位 → OVERFLOW | — | `REPL`（`alu(T)`） | — |
| `rawfix` | 1 | — | `E:` 溢位 → OVERFLOW | — | `REPL`（`alu(T)`） | — |
| `fixraw` | 1 | — | `E:` `T` 不是 FIXNUM → TYPE_ERROR | — | `REPL`（`alu(T)`） | — |
| `codeaddr` | 1 | — | `E:` `T` 不是 CODE → TYPE_ERROR | — | `REPL`（`alu(T)`） | — |
| `ptraddr` | 1 | — | `E:` `T` 不是 CONS、OBJECT、CLOSURE → TYPE_ERROR | — | `REPL`（`alu(T)`） | — |

跳躍和呼叫：

| 指令 | 要用 | 讀 | 檢查 | 寫 | stack | 還要改 |
| --- | --- | --- | --- | --- | --- | --- |
| `jmp %a` | 0 | — | — | — | `KEEP` | `PC` ← `imm16` |
| `jmp_star` | 1 | — | — | — | `DROP1` | `PC` ← `T` |
| `brnil %a` | 1 | — | — | — | `DROP1` | `T` 是 NIL 時 `PC` ← `imm16` |
| `brtrue %a` | 1 | — | — | — | `DROP1` | `T` 不是 NIL 時 `PC` ← `imm16` |
| `call %a, %b` | 0 | — | — | `[SP] ← FP`；`[SP + 4] ← ENV`；`[SP + 8] ← PC + 4`；`[SP + 12] ← byte2` | `FLUSH_SET`（`SP` ← `SP + 16`） | `FP` ← `SP`；`PC` ← `imm16` |
| `ret` | 1 | `[FP] → R0`；`[FP + 4] → R1`；`[FP + 8] → R2`；`[FP + 12] → R3` | `R:` `FP` 是 0 → BAD_FRAME | — | `SET1`（`SP` ← `FP − 4 × R3 + 4`，上格不變） | `FP` ← `R0`；`ENV` ← `R1`；`PC` ← `R2` |

- `call` 的寫回寫在舊的 `SP − 4`、`SP − 8`，那是最後放上去的兩個 argument。做完之後它們是 `FP − 4`、`FP − 8`，也就是 arg[0]、arg[1]。
- `ret` 的 `SP` 是「`FP − 4 × argc`，再放一個 result」，所以是 `FP − 4 × R3 + 4`。

記憶體、frame、全域變數：

| 指令 | 要用 | 讀 | 檢查 | 寫 | stack | 還要改 |
| --- | --- | --- | --- | --- | --- | --- |
| `load_32` | 1 | `[T] → R0` | `E:` `T` 低 2 bit 不是 0 → ALIGNMENT | — | `REPL`（`R0`） | — |
| `store_32` | 2 | — | `E:` `N` 低 2 bit 不是 0 → ALIGNMENT | `[N] ← T` | `DROP2` | — |
| `load_abs %a` | 0 | `[imm16] → R0` | `R:` `imm16` 低 2 bit 不是 0 → ALIGNMENT | — | `PUSH`（`R0`） | — |
| `store_abs %a` | 1 | — | `R:` `imm16` 低 2 bit 不是 0 → ALIGNMENT | `[imm16] ← T` | `DROP1` | — |
| `enter %a` | 0 | — | — | 每圈一次：`[FP + 16 + 4 × loop_n] ← NIL`，共 `byte2` 圈 | `FLUSH_SET`（`SP` ← `FP + 16 + 4 × byte2`） | — |
| `ldarg %a` | 0 | `[FP + 12] → R0`；`[FP − 4 × (byte2 + 1)] → R1` | `E:` `byte2` ≥ `R0` → BOUNDS | — | `PUSH`（`R1`） | — |
| `starg %a` | 1 | `[FP + 12] → R0` | `E:` `byte2` ≥ `R0` → BOUNDS | `[FP − 4 × (byte2 + 1)] ← T` | `DROP1` | — |
| `ldlocal %a` | 0 | `[FP + 16 + 4 × byte2] → R0` | — | — | `PUSH`（`R0`） | — |
| `stlocal %a` | 1 | — | — | `[FP + 16 + 4 × byte2] ← T` | `DROP1` | — |
| `ldglobal %a` | 0 | `[GB + 4 × imm16] → R0` | — | — | `PUSH`（`R0`） | — |
| `stglobal %a` | 1 | — | — | `[GB + 4 × imm16] ← T` | `DROP1` | — |
| `argc` | 0 | `[FP + 12] → R0` | — | — | `PUSH`（`R0` 左移 3 位） | — |
| `argref` | 1 | `[FP + 12] → R0`；`[FP − 4 − (T >> 1)] → R1` | `E:` `T` 不是 FIXNUM → TYPE_ERROR；`T` 右移 3 位 ≥ `R0`（無號數）→ BOUNDS | — | `REPL`（`R1`） | — |

- `enter` 的位址和新的 `SP` 都從 `FP` 算，照模擬器的做法。緊接在 `call` 後面時 `SP` 就是 `FP + 16`，兩種算法一樣。`enter` 是迴圈指令，見下面「`enter` 的迴圈」。
- `ldarg` 的第二次讀取在檢查之前，`%a` 超出時會讀到 frame 外面，讀完才進 trap。讀了不會改變任何東西。
- **`starg` 的讀和寫用 `inst_nth_rd` 分**（2026-12-15，組員 1 定）。`decode` 只看 IR、`inst_nth_rd`、`inst_nth_wr`，不知道這一拍是讀還是寫。`starg` 讀 `argc`（位址 10）和寫 `T`（位址 13）用不同位址，所以 `inst_nth_rd` 是 0 時給 10、是 1 時給 13。寫的時候這一圈的讀都做完了，`fsm` 的「還要讀幾次」停在 0，`inst_nth_rd` 就是指令自己的讀取次數 1。和 `ldarg` 的「第 0 次讀給 10、第 1 次讀給 13」對法一樣，不用多一條線。這依賴 `inst_nth_rd` 在寫的時候也照這個算法算，改 `fsm` 或 `control_unit` 的計數方式時要一起看。第二批的 `objset` 也是先讀後寫、位址不同，可以用同一個做法。
- FIXNUM 是數值左移 3 位，所以 `T >> 1` 就是 4 × 數值。

### `enter` 的迴圈

`enter n` 要寫 n 格 NIL，n 最多 255，超過 `fsm` 一圈能寫的 7 次。2026-12-14 定為進迴圈、每圈寫一格，和 `makeenv` 用同一條 `EXECUTE → RUN` 的線。

| | n = 0 | n ≥ 1 |
| --- | --- | --- |
| `loop_init` | 0 | n − 1 |
| 指令自己每圈讀幾次 | 0 | 0 |
| 指令自己每圈寫幾次 | 0 | 1 |
| 一共幾圈 | 1 | n |

- **位址直接用 `loop_n`**：這一圈寫 `FP + 16 + 4 × loop_n`。`loop_n` 從 n − 1 數到 0，所以是從最後一格往回寫。每一格寫的都是 NIL，先寫哪一格都一樣，不用另外算「現在是第幾圈」。
- **`SP` 和 cache 中間都不動**，等 `inst_commit` 那一拍才改：`SP` ← `FP + 16 + 4 × n`，計數器清成 0。每圈的 `iter_commit` 用不到。
- **寫回只在第一圈，排在 NIL 前面**。緊接在 `call` 後面時 cache 是空的，不用寫回。
- `enter` 不會出錯，也不讀記憶體。
- `fsm.v` 不用改。

### 第二批（12/22）

| 指令 | 要用 | 讀 | 檢查 | 寫 | stack | 還要改 |
| --- | --- | --- | --- | --- | --- | --- |
| `cons` | 2 | — | `R:` `HP + 8 > HL` → HEAP_FULL | `[HP] ← N`；`[HP + 4] ← T` | `BIN`（`HP` 加 CONS tag） | `HP` ← `HP + 8` |
| `car` | 1 | `[ptr(T)] → R0` | `E:` `T` 不是 CONS → TYPE_ERROR | — | `REPL`（`R0`） | — |
| `cdr` | 1 | `[ptr(T) + 4] → R0` | `E:` `T` 不是 CONS → TYPE_ERROR | — | `REPL`（`R0`） | — |
| `rplaca` | 2 | — | `E:` `N` 不是 CONS → TYPE_ERROR | `[ptr(N)] ← T` | `DROP1` | — |
| `rplacd` | 2 | — | `E:` `N` 不是 CONS → TYPE_ERROR | `[ptr(N) + 4] ← T` | `DROP1` | — |
| `alloc %a, %b` | 0 | — | `R:` `HP + 大小 > HL` → HEAP_FULL | `[HP] ← header` | `PUSH`（`HP` 加 OBJECT tag） | `HP` ← `HP + 大小` |
| `allocv %a` | 1 | — | `E:` `T` 不是 FIXNUM → TYPE_ERROR；length 不在 0–65535 → BOUNDS；`HP + 大小 > HL` → HEAP_FULL | `[HP] ← header` | `REPL`（`HP` 加 OBJECT tag） | `HP` ← `HP + 大小` |
| `objref` | 2 | `[ptr(N)] → R0`；`[ptr(N) + 4 + (T >> 1)] → R1` | `E:` `N` 不是 OBJECT → TYPE_ERROR；`T` 不是 FIXNUM → TYPE_ERROR；index 不在 0 到 `R0` 的低 16 bit − 1 → BOUNDS | — | `BIN`（`R1`） | — |
| `objset` | 2 | `[SP − 12] → R0`；`[ptr(R0)] → R1` | `E:` `R0` 不是 OBJECT → TYPE_ERROR；`N` 不是 FIXNUM → TYPE_ERROR；index 不在 0 到 `R1` 的低 16 bit − 1 → BOUNDS | `[ptr(R0) + 4 + (N >> 1)] ← T` | `DROP2` | — |
| `objlen` | 1 | `[ptr(T)] → R0` | `E:` `T` 不是 OBJECT → TYPE_ERROR | — | `REPL`（`R0` 的 bit 15–0 左移 3 位） | — |
| `objtype` | 1 | `[ptr(T)] → R0` | `E:` `T` 不是 OBJECT → TYPE_ERROR | — | `REPL`（`R0` 的 bit 31–24 左移 3 位） | — |
| `makeclosure %a` | 1 | — | `E:` `T` 不是 NIL 而且不是 OBJECT → TYPE_ERROR；`HP + 8 > HL` → HEAP_FULL | `[HP] ← imm16`；`[HP + 4] ← T` | `REPL`（`HP` 加 CLOSURE tag） | `HP` ← `HP + 8` |
| `closureenv` | 1 | `[ptr(T) + 4] → R0` | `E:` `T` 不是 CLOSURE → TYPE_ERROR | — | `REPL`（`R0`） | — |
| `closurecode` | 1 | `[ptr(T)] → R0` | `E:` `T` 不是 CLOSURE → TYPE_ERROR | — | `REPL`（`R0`） | — |
| `ldenv %a` | 0 | `[ptr(ENV) + 4 + 4 × byte2] → R0` | `R:` `ENV` 不是 OBJECT → TYPE_ERROR | — | `PUSH`（`R0`） | — |
| `stenv %a` | 1 | — | `R:` `ENV` 不是 OBJECT → TYPE_ERROR | `[ptr(ENV) + 4 + 4 × byte2] ← T` | `DROP1` | — |
| `callc %a` | 1 | `[ptr(T)] → R0`；`[ptr(T) + 4] → R1` | `E:` `T` 不是 CLOSURE → TYPE_ERROR | `[SP − 4] ← FP`；`[SP] ← ENV`；`[SP + 4] ← PC + 4`；`[SP + 8] ← byte2` | `POP_FLUSH_SET`（`SP` ← `SP + 12`） | `FP` ← `SP − 4`；`ENV` ← `R1`；`PC` ← `R0` |
| `makeenv %a` | n = 1 時 1，其他 0 | n ≥ 1：每圈 `[SP − 4 × (byte2 − loop_n)] → R0` | `R:` `HP + 大小 > HL` → HEAP_FULL | n ≥ 1：每圈 `[HP + 4 + 4 × loop_n] ← R0`、`[HP] ← header`；n = 0：`[HP] ← header` | n = 0：`PUSH`；n = 1：`REPL`；n ≥ 2：`SET1`（`SP` ← `SP − 4 × byte2 + 4`）。三種都放 `HP` 加 OBJECT tag | `HP` ← 新的 `HP` |

- `objset` 有三個運算元：value 是 `T`，index 是 `N`，物件在 `SP − 12`，要讀出來。做完之後物件還在 stack 上（新的 `SP − 4`），但不在 cache。
- `callc` 的 frame 從 `SP − 4` 開始，也就是 closure 原本佔的那一格。第一次寫入的位址會對到上格，上格跟著變成舊的 `FP`；這時候 closure 的兩個欄位已經在 `R0`、`R1` 了，不受影響。
- `makeclosure` 的兩種錯都在 `EXECUTE` 檢查，同時發生時先報 TYPE_ERROR，和模擬器、`allocv` 一樣（2026-12-16，組員 1 定）。
- `makeenv` 是迴圈指令。stack 動作照 n 分三種、header 每圈都寫（2026-12-16，組員 1 定），見下面「`makeenv` 的 stack 動作」和「`makeenv` 的迴圈」。

### `makeenv` 的 stack 動作

2026-12-16 組員 1 定：照 n（`byte2`）分三種，都用現有的 stack 動作，`stack_unit.v` 不用改。

| n | stack 動作 | 要用 | 為什麼 |
| --- | --- | --- | --- |
| 0 | `PUSH` | 0 | 沒有要拿走的值，只放上 environment 的指標，和 `pushi` 一樣。cache 有 2 個時照 `PUSH` 的規則寫回一個 |
| 1 | `REPL` | 1 | 最上面那個值換成指標。要用 1：cache 空的時候先補一格，不然 `REPL` 只改 `tos`、計數器還是 0，值就不見了 |
| ≥ 2 | `SET1`，新的 `SP` = `SP − 4 × byte2 + 4` | 0 | cache 的兩格（`SP − 4`、`SP − 8`）一定都是要搬的值，直接丟掉、不用寫回，再放上指標 |

- 要搬的值每圈從記憶體位址讀。值在 cache 裡時，比對位址會直接拿到 cache 的值，所以 n ≥ 2 不用先補。
- `SP` 和 cache 只在 `inst_commit` 那一拍改，和 `enter` 一樣，所以「每一圈要不要改 `SP`」的答案是不改。
- 新的 `SP` 選擇要多一種算式 `SP − 4 × byte2 + 4`，從空號拿，和其他要多接的線一起補。
- 沒選的做法：不管 n 是多少，開始前一律把 cache 寫回，迴圈都從記憶體讀，最後一拍用一個新的 stack 動作設 `SP`、放指標。`decode` 不用分情況，但要加新的 stack 動作、改 `stack_unit.v` 並重測，最多多寫 2 次，寫回的值大多馬上被拿走。

### `makeenv` 的迴圈

和 `enter` 用同一條 `EXECUTE → RUN` 的線。`loop_n` 從 n − 1 數到 0，這一圈搬第 `loop_n` 個值（capture 的編號），所以和 `enter` 一樣從最後一個往回搬。先搬哪一個結果都一樣：heap 和 stack 不重疊。

| | n = 0 | n ≥ 1 |
| --- | --- | --- |
| `loop_init` | 0 | n − 1 |
| 指令自己每圈讀幾次 | 0 | 1：`[SP − 4 × (byte2 − loop_n)] → R0` |
| 指令自己每圈寫幾次 | 1：`[HP] ← header` | 2：第 0 次 `[HP + 4 + 4 × loop_n] ← R0`，第 1 次 `[HP] ← header` |
| 一共幾圈 | 1 | n |

- **header 每圈都寫**（2026-12-16，組員 1 定）。`control_unit.v` 每一圈的「自己寫幾次」只有一個值（`inst_wr_per_loop`），第一圈和之後一樣，所以每圈都寫一次 header，寫的是同一個值、同一個位址。`fsm.v`、`control_unit.v` 都不用改。代價是多寫 n − 1 次，每次 1 拍，n = 8 時多 7 拍。沒選的做法是只有第一圈多寫一次：`decode` 多一組「第一圈自己寫幾次」，`control_unit` 多接 `fsm` 的 `iter_first`；不會多寫，但兩個模組的埠、測資和 testbench 都要改。
- **header** 是 type 5（environment，規格檔的 otype）、flags 0、length n：`{8'h05, 8'h00, 8'h00, byte2}`。
- **讀的值在 cache 裡時**，比對位址會拿到 cache 的值，所以 n ≥ 2 不用先補。n = 1 先補一格（要用 1），讀的時候一樣從 cache 拿。
- **檢查只在第一圈的 `RUN`**（HEAP_FULL），之後的圈不會出錯，所以出錯時一定還沒寫任何東西。
- **`HP`、`SP` 和 cache 中間都不動**，等 `inst_commit` 那一拍才改，所以每一圈算出來的位址都用同一個 `HP`、`SP`。
- `makeenv` 每圈的拍數還沒照這個做法重算（[cpu-fsm.md](cpu-fsm.md) 的數字是舊的假設）。

## 讀寫次數和拍數

一條指令的讀寫次數不再是固定的，要看執行前 cache 裡有幾個值：

- 讀 = max(要用 − 計數器, 0) + 指令自己的讀取
- 寫 = stack 動作的寫回次數 + 指令自己的寫入

拍數的公式不變，見 [cpu-fsm.md](cpu-fsm.md) 的「每條指令幾拍」：7 + (r > 0 ? 2r + 2 : 0) + (w > 0 ? w + 2 : 0)。

| 指令 | 執行前 0 個 | 1 個 | 2 個 |
| --- | --- | --- | --- |
| 放常數（`pushi` 等）、`rdreg` | 7 | 7 | 10 |
| `dup` | 11 | 7 | 10 |
| `drop` | 7 | 7 | 7 |
| `swap`、二元運算 | 13 | 11 | 7 |
| `over` | 16 | 14 | 10 |
| 一元運算、`brnil`、`brtrue`、`jmp_star`、`wrreg` | 11 | 7 | 7 |
| `wrreg sp` | 11 | 7 | 10 |
| `ldlocal`、`ldglobal`、`load_abs`、`argc`、`pick` | 11 | 11 | 14 |
| `stlocal`、`stglobal`、`store_abs` | 14 | 10 | 10 |
| `load_32` | 13 | 11 | 11 |
| `store_32` | 16 | 14 | 10 |
| `ldarg` | 13 | 13 | 16 |
| `starg` | 16 | 14 | 14 |
| `rot` | 18 | 16 | 14 |
| `call` | 13 | 14 | 15 |
| `ret` | 19 | 17 | 17 |
| `cons` | 17 | 15 | 11 |
| `car`、`cdr` | 13 | 11 | 11 |
| `objref` | 17 | 15 | 13 |
| `objset` | 20 | 18 | 16 |
| `callc` | 21 | 19 | 20 |

- 次數固定的指令最多讀 5 次（`ret`，cache 空的時候）、寫 6 次（`call`，cache 有 2 個的時候），`fsm` 的 3 bit 計數器放得下。最多 21 拍（`callc`）。
- `enter n`（n ≥ 1）是 5n + 5 拍，每圈 5 拍；`enter 0` 是 7 拍。cache 裡有值要寫回時，n ≥ 1 每個多 1 拍，n = 0 多「個數 + 2」拍。`enter 4` 是 25 拍。
- 例子：`ldlocal a`、`ldlocal b`、`radd`、`stlocal c`，從空的 cache 開始是 11 + 11 + 7 + 10 = 39 拍。兩個值讀進來就留在 cache，`radd` 不碰記憶體。「一格、永遠有值」的做法是 53 拍。

## 為什麼這樣設計

每一列都是組員 1 在 2026-12-14 選的。

| 選擇 | 理由 | 沒選的做法和代價 |
| --- | --- | --- |
| cache 有 2 格，可以是空的 | 二元運算的兩個運算元都在 cache 時不用讀記憶體。stack 是空的就是計數器 0，reset 後不會把沒意義的值寫出去。`wrreg sp` 只要寫回、清空，不用重新載入 | 1 格、永遠有值：二元運算每次都要讀一次記憶體；reset 後第一個 push 會把沒意義的值寫到 `0xFFFC`，那裡是 I/O 區。2 格、永遠有值：拿走一個之後要馬上補，省不到讀取 |
| `SP` 存規格定義的值，兩格的位址固定是 `SP − 4`、`SP − 8` | `rdreg sp`、`call`、`ret`、trace 直接用 `SP`，不用換算 | `SP` 存「記憶體裡寫到哪」：每個要用 `SP` 的地方都要加回 cache 的個數，漏一個就錯 |
| 每次讀寫都比對位址 | 一條規則管全部指令，寫程式的人和 compiler 不用知道 cache。代價是兩個比較器和一個選擇器 | 會碰到 stack 位址的指令先把 cache 寫回：這些指令變慢，之後又要補。或規定程式不能讀寫 stack 最上面兩格：違反時硬體和模擬器結果不同，很難查 |
| 補的值讀回來就放進 cache，其他的改動等 `inst_commit` | 補完之後運算元一定在 cache，`alu` 的輸入固定是下格和上格。真正的效果只做一次，由 `fsm` 保證 | 補的值先放別的暫存器、最後一拍才進 cache：規則只有一句，但 `alu` 的輸入要看計數器選，每條指令的表要分 0、1、2 個三種情況寫 |
| 要看 stack 的檢查在 `EXECUTE`，其他在 `RUN` | 看 stack 可能要先讀記憶體，所以排在讀完之後。其他的在讀之前就擋掉，早幾拍抓到，也不會白讀。`fsm.v` 不用改 | 全部放 `EXECUTE`：檢查模組只要一組輸出，但 `ret` 在 `FP` 是 0 時會先讀 4 個字。先補、回 `RUN` 檢查、再讀：不會用沒檢查過的位址去讀，但要改 `fsm.v`，有補又有讀取的指令多 2 拍 |
| 4 個讀取暫存器，照讀取順序放 | 和「最後一拍一次改」是同一條規則。128 個 flip-flop 在 DE10-Lite 上不用在意 | 只放 2 個，`ret` 邊讀邊寫進 `ENV`、`PC`：多一個例外，`FP` 要排最後讀，執行到一半的暫存器新舊混在一起 |
| 系統暫存器分兩個模組，`SP` 放 stack unit | trap 的三條規則可以單獨測，不用把整顆 CPU 跑到出錯。`SP`、計數器、cache 要一起改，放同一個模組 | 8 個放一起：接線少，但普通暫存器和 trap 規則混在一個檔案 |
| 選擇器各自一個小模組，`cpu.v` 只接線 | 純組合邏輯，可以用一張表單獨測。位址那一組每條指令每次讀寫都不一樣，最容易錯 | 全部寫在 `cpu.v`：只能整顆 CPU 一起測，接錯一條線要跑程式比 trace 才看得出來 |
| 只有 `decode` 認得 opcode，另外有 control unit 協調 | 一條指令的行為只寫在一個地方，「每條指令的表」就是 `decode` 的真值表。`decode` 不知道 cache、`fsm` 不知道指令，中間的事交給 control unit | `decode` 只輸出指令的類別，各模組自己決定：一條指令的行為散在五六個檔案，漏改一個時每個模組單獨測都會過 |
| `rdreg` 讀哪個暫存器併進結果選擇碼 | 結果選擇只看一個選擇碼就決定輸出，和「其他模組只照選擇碼做事」一致。測試只要一張表，一個碼對一個來源 | 選擇碼只說「選系統暫存器」，結果選擇自己看指令的 bit 23–20：`decode` 裡 `rdreg` 只有一個碼，但結果選擇的輸出由兩個輸入決定，還要自己處理 `tvec`。選的做法的代價：選擇碼多大約 10 個值 |
| `byte2`、`imm16` 原樣送給要用的模組 | `decode` 只多 24 bit 的輸出，八個模組共用同一組線（位址選擇是後來加的）。各模組只做補 0 或拼接，怎麼用仍然由選擇碼決定，還是不認得 opcode。`allocv` 的 header 要拼 `T`，本來就只能在寫入資料選擇裡拼 | `decode` 替每個模組各算一個常數：各模組完全不碰指令的欄位，但 `decode` 要多好幾組 32 bit 的輸出，`allocv` 還是例外 |
| 「結果」選擇器自己一個小模組，`rdreg` 的選擇也放在裡面 | stack unit 只管「值放哪一格、`SP` 怎麼動」，不用知道值從哪來，它的 testbench 只要給一個值 | 放進 stack unit：少一個模組，但 stack unit 多十幾個輸入埠，測單純的放進去、拿出來也要先設定選擇碼 |
| `fsm` 在 `RUN` 的兩個錯誤輸入合成 `run_fault`，`EXECUTE` 的改名成 `exec_fault` | `fsm` 的埠和檢查模組的兩組輸出一對一。BAD_FRAME、INVALID 不用從一條叫 `type_error` 的線進去 | 不改 `fsm.v`，早的那一組接 `type_error`、`heap_full` 接 0：`fsm.v` 和它的測試不用動，但名字和用途對不上，每次都要多解釋一句 |
| `alu` 的輸入選擇器自己一個小模組 | `cpu.v` 維持只接線；每個選擇器都是一個檔案、一張表，不用記哪兩個合在一起 | 和結果選擇器合在一起：少一個檔案，但一個模組有兩組互不相干的輸出。寫進 `alu.v`：`alu` 已經寫好也測過，改埠要重測 |
| 新的 `SP` 用一個小選擇器算，stack unit 只收「指定的 `SP`」 | 和結果選擇是同一個理由：stack unit 只管值放哪一格、`SP` 怎麼動，不用知道 frame 的格式（`argc` 在哪、local 從 `FP + 16` 開始），它的 testbench 只要給一個值 | stack unit 自己算：少一個模組，`SP` 的算法都在同一個檔案，但 stack unit 要多接 `FP`、`R3`、`byte2`，測單純的放進去、拿出來也要給這三個輸入 |
| `HP + 大小` 用一個小模組算一次，檢查模組和系統暫存器都用它的輸出 | 大小只算一次、加法只做一次，檢查的和存進 `HP` 的不可能不一樣。可以用一張表單獨測 | 檢查模組算、順便輸出給系統暫存器：少一個模組，但檢查模組不再只回答「有沒有錯」，測 `HP` 的更新要連檢查模組一起看 |
| 寫回兩個值時，第幾次由 control unit 告訴 stack unit | control unit 本來就在算「剩下的次數 − 指令自己的次數」，給 `decode` 的「第幾次寫」是同一種算法。stack unit 不用多放暫存器，它的 testbench 直接給這 1 bit 就能測兩次寫回 | stack unit 自己放一個 1 bit 的暫存器，每寫回一次翻一次：它還是要 control unit 給一條「這一拍是寫回」的線，線沒有少，還多一個暫存器和它的 reset |
| `alu` 只給 1 bit 的 `overflow`，OVERFLOW 的 2 由檢查模組給 | 所有 cause 的數字都在檢查模組一個地方查得到，OVERFLOW 只是表裡多一列。檢查模組少一個 8 bit 的輸入。`alu` 不用知道 cause 的編號，UNIMPL 也只在 `decode` 一個地方擋 | `alu` 多一個 8 bit 的 `cause` 輸出，接過去直接傳出去（`alu.v` 原本是這樣寫的，2026-12-14 組員 1 拿掉了）：2 只寫在 `alu.v`，但檢查模組的 cause 有兩種來源，`alu` 還可能給走不到的 9 |
| stack unit 直接看 `mem_wr`，每一次寫入都比對 | control unit 少一個輸入和一個輸出。寫回對到時寫進 cache 的是同一個值，結果不變。和讀的那一邊一樣不分是誰的 | control unit 先確定是指令自己的寫入才告訴 stack unit：cache 只在真的要改時才寫，但多一條線。選的做法的代價：看波形時寫回的那幾拍 cache 也有寫入的動作 |
| `FP`、`ENV`、`HP` 的新值用一個小選擇器選，系統暫存器只管存 | 和新的 `SP`、新的 `HP` 是同一種做法。選擇的部分是純組合邏輯，可以用一張表單獨測；系統暫存器只剩「存或不存」 | 來源直接接進系統暫存器、在裡面選：少一個模組，和 trap 模組的做法一樣，但測選擇要給 clock。選的做法的代價：多一個模組和三條 32 bit 的線 |
| 選擇碼用二進位編號 | 線少：10 種 stack 動作是 4 bit，不是 10 條線。測資檔的一欄就是一個數字。同一時間只會選到一個，不用另外保證 | 一個選項一條線：波形一眼看得出選了哪個，選擇器不用解號碼，但 `decode` 的輸出寬很多，還要自己保證不會兩條同時是 1。選的做法的代價：看波形要對照號碼表，選項超過 2 的次方時兩頭的模組都要加 1 bit |
| 系統暫存器要寫誰、新值從哪來，合成一個「暫存器動作」碼 | 和 stack 動作一樣，一條指令一個號碼，「每條指令的表」的一欄對一個號碼。4 bit 接三個模組。不會有「要寫 `FP` 但來源選錯」這種兩組線對不上的情況 | 分成兩組：每個暫存器一條「要寫」的線加 `iret`（9 bit），再加三個來源的號碼（4 bit）。各模組不用解動作碼，但 `decode` 的輸出寬三倍，「要寫」那一組也不是二進位編號。選的做法的代價：三個模組都要認得和自己有關的號碼 |
| `decode` 給檢查模組的是兩個號碼，一個號碼一整組檢查 | 和 stack 動作、暫存器動作一樣，「每條指令的表」的「檢查」那一欄對一個號碼。同一條指令有好幾項時先報哪一個，直接寫在那個號碼底下。共 8 bit | 每個檢查項目一個欄位（`T` 要的 tag、`N` 要的 tag、BOUNDS 的比法等 7 個，共 16 bit）：每項檢查只寫一次，新指令多半是現有欄位的組合，但線多一倍，先報哪一個要另外定固定的順序。選的做法的代價：同樣的檢查在好幾個號碼裡各寫一次 |
| 位址的選擇碼是一個號碼，一種算式一個 | 5 bit。`decode` 不做加法，`byte2`、`imm16` 原樣給，和新的 `SP`、新的 `HP` 的做法一樣。測資檔一行是「號碼、輸入 → 位址」，每個號碼對到表裡的一條算式 | 拆成底、`decode` 算好的常數、加減項三個欄位（共 26 bit）：位址選擇只有一個選擇加兩次加法，不認得算式，新指令多半不用改它；但線是 5 倍，`decode` 要算 `16 + 4 × byte2` 這類常數，常數有正有負，寬度容易寫錯。選的做法的代價：位址選擇要認得 29 種算式，空號只剩 3 個 |
| 埠的名字：一條線一個名字，兩頭的模組都用它 | 要取的名字最少。`cpu.v` 接線時線和埠同名，不容易接錯，波形上也是同一個名字。`fsm.v` 本來就是這種取法 | 各模組照自己的角度取（像 `pc.v` 的 `write_data`、`out`）：單獨讀一個檔案比較自然，但同一條線兩頭名字不同，`cpu.v` 還要再取線名。選的做法的代價：選擇器的埠是具體的訊號名；`pc`、`alu` 已經用通用名字，不改，和新模組不一致 |
| 補和寫回時 stack unit 只給 1 bit「哪一格」，位址和資料由兩個選擇器自己出 | 兩格的位址是固定的，兩個選擇器本來就收 `SP`、`T`、`N`。少 63 條線，stack unit 少兩個 32 bit 的輸出，單獨測它時只要看 1 bit | stack unit 算好位址和資料給出來（各 32 bit）：cache 放在哪個位址只有 stack unit 知道，選擇器只是轉出去。選的做法的代價：「上格在 `SP − 4`、下格在 `SP − 8`」三個模組都知道，改 cache 的擺法要改三個地方 |
| IR 和 `R0`–`R3` 寫成一個模組 | `cpu.v` 裡只多一個方塊 | 不寫新模組，把 `pc.v` 那種 32 bit 暫存器在 `cpu.v` 放 5 份：不用寫新的程式，但 `cpu.v` 多 5 個方塊和 5 組線，`pc` 這個名字拿來當 IR 也要改 |
| 讀和寫都是 stack unit 的先做、指令自己的後做 | 讀和寫是同一條規則，control unit 的判斷也是同一句。`enter` 在 cache 有值時結果和模擬器一樣 | 先做指令自己的寫入、再寫回：`enter` 的 NIL 可能被寫回的舊值蓋掉，和模擬器不同；讀和寫的規則相反 |
| `enter` 進迴圈，每圈寫一格，位址用 `loop_n` | `fsm.v` 不用改，n 到 255 都能做，位址只有一條規則。慢的部分一次函式呼叫才發生一次；之後覺得慢再換，要改的只有 `fsm` 的計數器寬度和 `decode` 裡 `enter` 那一段 | 把 `fsm` 的寫入計數器加寬到 9 bit、一圈寫完：`enter 4` 從 25 拍變 13 拍，但要改 `fsm.v` 並重測。n 小的時候一圈寫完、n 大的時候進迴圈：一樣快又不用改 `fsm.v`，但同一條指令有兩種跑法，n = 5 和 6 的邊界最容易錯 |
| `decode` 的輸入加上「指令自己的第幾次讀寫」 | 輸出的埠少，表的一列對程式的一段 | `decode` 只看指令，一次輸出每一次的選擇碼：埠變成四倍寬，大部分欄位用不到 |

## 對測試和其他文件的影響

- 每條指令要從 cache 有 0、1、2 個三種情況各測一次，補和寫回的路才都走得到。
- `wrreg sp` 的測試照 spec 的驗證計畫：在兩段 stack 之間切換，兩邊的頂端都要對。
- testbench 印 trace 時，cache 空的時候要從記憶體拿 TOS。
- 純組合邏輯的模組（`decode`、檢查、各個選擇器、新的 `HP`）可以用 testbench 讀的測資檔測，一行是一組輸入和預期輸出；選擇碼的編號見 [cpu-codes.md](cpu-codes.md)（2026-12-14 定）。
- [cpu-fsm.md](cpu-fsm.md) 原本的讀寫次數和拍數表假設「一格、永遠有值」，已經改成指向本檔。
- [spec.md](../spec.md) 和 [interfaces.md](../interfaces.md) 原本寫「一級 TOS cache」，已經改成兩格。

## 還沒定的事

第一批指令開始寫之前要定的：

- [x] `enter n` 怎麼寫 n 次：進迴圈，每圈寫一格，位址用 `loop_n`（2026-12-14，見「`enter` 的迴圈」）
- [x] 選擇碼的編號：stack 動作、位址、寫入資料、結果、下一個 `PC`、檢查項目。測資檔要用。編法定為二進位編號（2026-12-14）：每個選項一個號碼，不是一個選項一條線。數得出選項的七條線已經定了寬度，見 [cpu-interfaces.md](cpu-interfaces.md) 的接線表；每個號碼代表什麼見 [cpu-codes.md](cpu-codes.md)（Claude 起草，組員 1 在 2026-12-14 確認定案）
- [ ] 各模組的名稱和埠。模組之間有哪些線已經列在 [cpu-interfaces.md](cpu-interfaces.md)。取法定為一條線一個名字、暫存器的值用小寫、上格和下格叫 `tos`、`nos`（2026-12-14），訊號和 14 個模組的名字都取了（2026-12-14），列在那份文件的「名字表」，每個模組的埠列在「各模組的埠」；有幾個名字打過問號可能再改，模組宣告還沒寫
- [x] 新的 `SP`（`FLUSH_SET`、`POP_FLUSH_SET`、`SET1` 的「指定的值」）由誰算：多一個小選擇器「新的 `SP` 選擇」，輸出給 stack unit（2026-12-14，見「選擇器」的「新的 `SP`」）
- [x] `allocv` 的配置大小由誰算：多一個小模組「新的 `HP`」算 `HP + 大小`，五條配置指令都用它，輸出給檢查模組和系統暫存器（2026-12-14，見「選擇器」的「新的 `HP`」）
- [x] 「結果選擇」這個模組、IR 和讀取暫存器放同一個模組、「先寫回再做指令自己的寫入」的順序：Claude 整理時補的，組員 1 在 2026-12-14 逐項確認，照原本寫的做
- [ ] stack 動作的名字和分法（`PUSH`、`DROP1`、`BIN` 等）是 Claude 整理的，負責人寫 `decode` 和 stack unit 時可以改
- [x] `alu` 的輸入選擇器放在哪個模組：自己一個小模組（2026-12-14）
- [x] 寫回兩個值時 stack unit 怎麼知道是第幾次：control unit 多給一條 1 bit 的線「第幾次寫回」（2026-12-14，見「補和寫回」）
- [x] `alu` 的 `cause` 接不接到檢查模組：不接，OVERFLOW 的 2 由檢查模組自己給（2026-12-14，見「各種錯誤的條件」）。同日下午組員 1 把 `alu.v` 的 `cause` 輸出拿掉，`trap` 改名成 `overflow`
- [x] 同一條線在 `decode.v` 和文件裡名字不同：指令的 bit 23–16 叫 `byte2`（照 `decode.v`，文件的 `b2` 已經換掉），不認得的 opcode 叫 `inst_undefined`（照文件和 `fsm.v`）（2026-12-14）。`decode.v` 同日已經照這兩個名字改好
- [x] 計數器和「要用幾個」要不要接到 control unit：都不接，control unit 只收 stack unit 算好的「要補幾次」「要寫回幾次」（2026-12-14，見「control unit」）
- [x] `fsm` 的 `type_error` 埠要不要改名：要改，和 `heap_full` 合成 `run_fault`；`runtime_fault` 一起改成 `exec_fault`（2026-12-14，`fsm.v` 已經改了）

第二批指令之前要定的：

- [x] `makeenv n` 的 stack 動作：照 n 分三種，n = 0 用 `PUSH`、n = 1 用 `REPL`（要用 1）、n ≥ 2 用 `SET1`（2026-12-16，組員 1 定，見「`makeenv` 的 stack 動作」）
- [x] `makeclosure` 同時 HEAP_FULL 和 TYPE_ERROR 時先報哪一個：改硬體，HEAP_FULL 移到 `EXECUTE`、排在型別檢查後面，先報 TYPE_ERROR（2026-12-16，組員 1 定）。和模擬器一致，也和 `allocv`（型別、BOUNDS、HEAP_FULL）一樣是「型別錯先報」。用現有的晚的號碼 18 多查一項，早的改成 0，不用新的號碼。代價：HEAP_FULL 晚幾拍才抓到，中間可能多補一次 `T`，但還在寫入之前，仍是 precise；「大小寫在指令裡的 HEAP_FULL 在 `RUN`」多一個例外。沒選的做法是改模擬器先查 HEAP_FULL：硬體不用動，但 `makeclosure` 和 `allocv` 的順序不一致，而且模擬器報錯的時機是核心邏輯，要負責人自己改
- [x] `makeenv` 每一圈要不要改 `SP`：不改，等 `inst_commit` 那一拍，和 `enter` 一樣（2026-12-16，跟著 stack 動作那一項定）
- [x] `makeenv` 要多接的線（2026-12-16，跟著 stack 動作和 header 的做法定）：寫入資料選擇多接 `R0`，多兩種來源（`R0`、environment 的 header）；位址選擇多兩種算式；新的 `SP` 選擇多一種 `SP − 4 × byte2 + 4`。`fsm`、`control_unit`、`stack_unit` 不用改。號碼見 [cpu-codes.md](cpu-codes.md)

前提，變了要回來重看：

- I/O 沒有「讀了就會變」的暫存器（見「讀了才發現錯」）
- heap 和 stack 不重疊（見「已知的邊界情況」）

---

本檔由 Claude 依 2026-12-14 與 Brian Duan 的討論起草。「為什麼這樣設計」裡的選擇是 Brian 逐題選的；control unit 是 Brian 加的。「每條指令的表」、stack 動作的整理、選擇器的來源清單、拍數是 Claude 照規格檔、`fsm.v`、`alu.v` 和模擬器整理和計算的，標「Claude 整理」的地方（stack 動作的名字、每條指令的表）還沒經過確認。內容是設計，沒有包含 Verilog。同日由 Claude 加上指向 [cpu-interfaces.md](cpu-interfaces.md) 的連結，和整理接線表時發現的兩項待定事項；Brian 逐題選了做法之後，再加上「新的 `SP`」「新的 `HP`」兩個模組（來源表是 Claude 照「每條指令的表」整理的）。同日 Brian 要 Claude 再檢查一次有沒有沒討論到的介面：Claude 指出寫回兩個值時 stack unit 分不出第幾次，Brian 選了由 control unit 給；Claude 把這個決定寫進「補和寫回」「control unit」「為什麼這樣設計」，更正位址位移的說明，並把檢查時找到的其他幾點加進「還沒定的事」；其中 `alu` 的 `cause` 不接到檢查模組、指令的 bit 23–16 叫 `byte2`（Claude 把本檔的 `b2` 全部換掉）、不認得的 opcode 叫 `inst_undefined`、control unit 不接計數器和「要用幾個」、`ir_load` 直接接到 IR、stack unit 直接看 `mem_wr`、`rdreg` 讀哪個暫存器併進結果選擇碼、`byte2` 和 `imm16` 原樣送給各模組、`FP`／`ENV`／`HP` 的新值另外用一個選擇器選（來源表是 Claude 照「每條指令的表」整理的）、IR 和 `R0`–`R3` 不接 reset、選擇碼用二進位編號、`Rk` 的載入用一條線加「第幾次讀」的編號、cause 給 8 bit、系統暫存器的寫入和來源合成一個暫存器動作碼（動作表是 Claude 整理的）、檢查用早的和晚的兩個號碼（兩張檢查表是 Claude 整理的）、位址用一個號碼（算式表是 Claude 整理的）、埠的名字一條線一個、暫存器的值當線名用小寫（上格、下格叫 `tos`、`nos`）、補和寫回時 stack unit 只給「哪一格」，也是 Brian 同日選的。 2026-12-16 Brian 逐題定了第二批之前要定的事：`makeenv` 的 stack 動作照 n 分三種、header 每圈都寫、`makeclosure` 的 HEAP_FULL 移到 `EXECUTE`；Claude 照這些決定寫了「`makeenv` 的 stack 動作」「`makeenv` 的迴圈」兩節，補了各張來源表和檢查表，多接的線和號碼是 Claude 照這些決定推的，負責人寫 `decode` 時可以改。
