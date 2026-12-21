# SLM32 堆疊機與多工 OS — 專題 Spec

Nov 21, 2026 建立 · Dec 8, 2026 改版 · [Brian Duan](https://github.com/iceice666)

> 本檔是專題規格的正式版本，內容以 repo 為準。原題目是「彩虹貓 VGA 動畫系統」，12/8 提案後整份改版。

**狀態（2026-12-08）**：新的功能清單還沒經過助教核准，要問助教的事列在最後的「待確認事項」。文中寫「還沒定」或 `[?]` 的地方都還沒決定，不要當成定案的規格來實作。標「提案」的地方是 Brian 在 12/8 選的做法，還沒經過全組同意，全組同意後才算定案。

**變更紀錄（v26，2026-12-21）**：在 trap 裡執行的程式改成可以用 Lisp 寫，不再一律用組合語言，好在模擬器上寫、測，也能用 IDE 的積木（提案）。代價是 trap 裡的 Lisp 只能用一部分寫法：不配置記憶體、不用 `[opt]` 指令、不能出錯；trap 的進出、換到 OS 的 stack、切換 task 這幾小段仍用組合語言。trap 的進入點表和呼叫 Lisp handler 的程式在 `tools/lispc/rt/handlers.asm`。由組員 1 決定，見「程式用什麼語言寫」和 [os.md](os.md) 第 7、9 題。OS 的 I/O 程式要不要改用 Lisp 由組員 4 決定。

**變更紀錄（v25，2026-12-14）**：CPU 的 TOS cache 從「一級」改成兩格、可以是空的：stack 最上面兩個值可以留在 CPU 裡，二元運算的兩個運算元都在時不用讀記憶體。這是 CPU 內部的做法，匯流排和其他模組的線都不變，程式一樣看不到它。`wrreg sp` 的代價也跟著變：不用多的 FSM state，最多多一次寫入。由組員 1 決定，CPU 內部的模組和每條指令的做法見 [cpu-internals.md](cpu/cpu-internals.md)。

**變更紀錄（v24，2026-12-13）**：AI 使用的規則再放寬一小塊：Verilog testbench 讀的測資檔（例如 ALU 的 `sim/golden/alu.csv`）可以用 AI 產生，預期答案要從 SLM32 模擬器或規格檔來；testbench 本身照舊自己寫。由 Brian 決定，見「哪些軟體可以用 AI 寫」和 [ai-policy.md](ai-policy.md) 使用規則 11。

**變更紀錄（v23，2026-12-12）**：CPU 的加法器不再限定全機一個，需要的地方就放一個。這是 CPU 內部的做法，匯流排和其他模組的線都不變。原因：只用一個加法器時，每個 state 都要選這一拍給誰用，同一條指令要算兩個加法就得拆成兩拍；在 FPGA 上 32 位元加法器有專用的進位線，很小，共用它要加的選擇器反而可能更大。barrel shifter 仍是全機一個。由組員 1 決定，見 [interfaces.md](interfaces.md) 的 Q2。

**變更紀錄（v22，2026-12-12）**：分工表填上組員 4 是 [vcbdj](https://github.com/kevinde4u5wshrs)。他在 2026-12-10 口頭認領，由 Brian 代為記錄。組員 2、3 還沒有人認領。

**變更紀錄（v21，2026-12-12）**：CPU 的線由組員 1 定案：匯流排（B1–B5，包括「等一下」線和匯流排的節奏）、vblank 待處理、已接受中斷、已停機（I2–I4）。原本的提案 P2、P16 移到 [interfaces.md](interfaces.md) 的「已決定事項」Q12、Q13。

**變更紀錄（v20，2026-12-12）**：「每個模組通過自己的 testbench」從 12/15 的檢查點移到 12/22，12/15 只剩 CPU 的第一批指令和 assembler；代價是模組的 testbench 和整合上板擠在同一週，見「時程與里程碑」。AI 使用的規則放寬一小塊：spec 和 [interfaces.md](interfaces.md) 已經定好的介面，可以用 AI 照抄成 Verilog 的模組宣告，模組的內容和 testbench 照舊自己寫，見「哪些軟體可以用 AI 寫」和 [ai-policy.md](ai-policy.md) 使用規則 10。兩項都是 Brian 的決定。

**變更紀錄（v19，2026-12-11）**：全組同意正式採用 SLM32 模擬器，由組員 1 負責，當作 CPU 的行為對照：同一支程式在 CPU 上跑出來的結果要和模擬器一樣；兩邊和規格檔不一致時，仍以規格檔為準。[emulator.md](emulator.md) 裡模擬器已經實作的做法都已接受，包括 16 色調色盤、像素順序和 frame buffer 初始內容全部是 0（組員 2 照這個做）；還沒實作的（編碼從規格檔讀、設定檔、`SW` 的固定值、開關和按鈕的腳本檔、assembler 的對照表、SDRAM 的資料檔）仍是提案。見「工具」和「待確認事項」。

**變更紀錄（v18，2026-12-09）**：AI 使用的規則再放寬一點：assembler、模擬器、Lisp compiler 和 OS 本體裡的機械性改動（不改行為的結構調整、照抄 spec 已經定好的表）可以用 AI 做，負責人自己寫的是核心邏輯。紀錄表只記 AI 產生的內容。Verilog 和 testbench 不變。見「哪些軟體可以用 AI 寫」和 [ai-policy.md](ai-policy.md) 使用規則 5、9。

**變更紀錄（v17，2026-12-09）**：彩虹貓改成跑在 OS 上，不再是 reset 後直接執行的裸機程式。核心多一項 N5「OS v1」（提案）：只有一個 task，開機後啟動彩虹貓，vblank 中斷時讀按鈕、更新七段，程式出錯時在七段顯示 `CAUSE`。排程器、切換 task、GC 留在 X1。所以 vblank 中斷從延伸變成核心要用的東西，組員 4 在中斷裡執行的 I/O 程式也提早到 12/22 前。中斷上板出問題時，彩虹貓可以不開中斷直接跑，退回裸機版本。OS v1 碰到 UNIMPL 當成錯誤，模擬指令的 handler 12/22 之後再寫。見「功能清單」和「OS」。

**變更紀錄（v16，2026-12-09）**：AI 使用的規則改了，並寫進 [ai-policy.md](ai-policy.md) 的政策表。12/8 的版本是電腦上跑的工具可以用 AI 寫；現在是 assembler、模擬器、Lisp compiler 和 OS 本體由負責人自己寫，它們的測試可以用 AI 寫。測試用的組合語言程式和 Bad Apple 壓縮工具也可以用 AI 寫。OS 以外、在 SLM32 上跑的程式不限制。OS 本體包含 OS 核心和 OS 的 I/O 程式。見「哪些軟體可以用 AI 寫」。風險表加一列：工具都由組員 1 手寫。

**變更紀錄（v15，2026-12-09）**：把 SLM32 規格檔沒寫清楚的地方逐題選了做法，升成 v0.2.4，都是提案：`SP` 指下一個空格；`FP` = 0 代表沒有 frame，`ret` 這時觸發 BAD_FRAME；`ldarg`、`starg` 每次讀 `argc` 來檢查，之後再改成 CPU 自己記一份；不認得的 opcode 一律 UNIMPL；`ldenv`、`stenv`、`makeclosure` 硬體只檢查 tag；位元組順序是小端；stack 滿了硬體不擋，由 OS 放哨兵。見「SLM32 為這個專題補的部分」。CPU 的指令分兩批做：12/15 前做完組合語言用得到的，12/22 前補完 heap 和 closure 的 18 條，見「時程與里程碑」。12/22 之後所有人新寫的程式都用 Lisp，Lisp compiler 從 X3 提早到 12/22 前要能用，X3 改成只有 TinyLM；彩虹貓和在 trap 裡執行的程式留在組合語言，見「功能清單」。介面多一條「已停機」的線：CPU 停機時 `io_periph` 點亮一顆固定的 LED，見 [interfaces.md](interfaces.md) 的 P16。

**變更紀錄（v14，2026-12-08）**：Lisp compiler 從「一趟做完、不做最佳化」改成「先建 AST，再跑 pass」，都是提案：算術最佳化用 egg，規定最佳化前後 trap 行為不變；tail call 用另一個 pass 標出來，自己呼叫自己編成 `starg` 加 `jmp`，其他的輸出 `tailcall`、`tailcallc`（min 版 CPU 上由 OS 的 UNIMPL handler 做）；compiler 用 Rust 寫；closure 和外層要共用可以改的狀態時，用明確的 `ref`；`lambda` 可以呼叫自己，寫法用 named let。設計見 [lispc/README.md](lispc/README.md)。

**變更紀錄（v13，2026-12-08）**：SLM32 模擬器的設計逐題選了做法，寫成 [emulator.md](emulator.md)，都是提案：`[opt]` 的指令預設由模擬器自己做，加一個開關讓它和 CPU 一樣觸發 UNIMPL；vblank 用指令數換算；和 CPU 比對時兩邊每條指令各印一行；畫面只存圖檔；開關和按鈕用腳本檔；比硬體嚴格的檢查；`out` 當除錯輸出；用 Rust 寫，編碼從規格檔讀；分三版做。assembler 多輸出一份給模擬器讀的對照表。

**變更紀錄（v12，2026-12-08）**：assembler 的設計逐題選了做法，寫成 [assembler.md](assembler.md)，都是提案：用 Rust 重寫，執行時讀 SLM32 的規格檔當指令表；`.org`、`.word`、`.equ` 三個指示詞；所有檔案一次組成一份 `.hex`；GIF 工具改成輸出組合語言檔。SLM32 的規格檔把 `pushi` 的運算元改標 `S16`，升成 v0.2.3。

**變更紀錄（v11，2026-12-08）**：把專案層面還沒定的事也逐題選了做法，寫成提案：主記憶體、`clk_gen`、reset 產生交給組員 3；12/15 檢查點、12/22 完成核心；寫一個電腦上跑的 SLM32 模擬器，由組員 1 負責；電腦上跑的工具可以用 AI 寫，SLM32 上跑的程式自己寫；效能提升的 bonus 用「軟體模擬的指令改成硬體做」；降低資源的 bonus 不排專門的工作，只訂打 tag 的規則。reset 後的狀態和 `in`、`out` 寫進 SLM32 的規格檔，升成 v0.2.2。

**變更紀錄（v10，2026-12-08）**：把介面上還沒定的事逐題選了做法，寫成提案：CPU 和 VGA 共用 25 MHz；匯流排用「等一下」線；記憶體配置和 I/O 暫存器的位址；一次寫入 8 個像素；交換在 vblank 生效；程式讀寫的暫存器都在 I/O 周邊；匯流排解碼器由組員 4 做；reset 是第 0 號進入點；`KEY0` 是硬體 reset；`in`、`out` 當成 UNIMPL；固定的 16 色調色盤；SDRAM 一次讀 32 bit。每一題的理由見 [interfaces.md](interfaces.md) 的「提案」。

**變更紀錄（v9，2026-12-08）**：提案後整份改版。原本的設計是「硬體即時繪圖器 + SDRAM frame buffer」，改成「自己設計的 32 位元堆疊機 CPU + 多工 OS，彩虹貓變成 CPU 上跑的程式」。功能編號從 C1–C5、E1–E2 改成 N1–N4、X1–X3；模組、介面、分工全部重寫。v8 以前的內容不再適用，要看舊版請查 git 紀錄（`git show 3f3d337:docs/spec.md`）。

相關文件：

- [介面關係圖與接線表](interfaces.md)：每一條線的名稱、寬度、方向
- [SLM32 v0.2.4](slm32-v0.2.4.toml)：指令集的正式定義
- [Assembler 設計](assembler.md)：組合語言的寫法、指示詞、怎麼產生 `.hex`（提案）
- [SLM32 模擬器設計](emulator.md)：模擬到多細、和 CPU 怎麼比對、畫面和按鈕怎麼進出（已實作的部分已接受，其他是提案）
- [Lisp compiler 設計](lispc/README.md)：接受哪些寫法、各自變成哪些指令、最佳化的規定（提案）
- [AI 使用政策](ai-policy.md)：AI 可以用在哪裡；[AI 使用紀錄](ai-usage-log.md)
- [專案結構與工具流程](project-structure.md)：目錄和指令
- [proposal.pdf](proposal.pdf)：12/8 的提案簡報，內容是改版前的設計

## 題目與目標

**題目：SLM32 堆疊機與多工 OS。** 在 DE10-Lite 上用自己寫的 Verilog 實作一顆 32 位元的堆疊機（stack machine），指令集以 SLM32 為基礎。CPU 上跑一個小 OS，用 vblank 中斷輪流執行最多 4 個程式：彩虹貓、Bad Apple、TinyLM。每個程式有自己的畫面，用開關切換要看哪一個。

### 設計原則

- 分層承諾：功能清單是評分依據，所以只把一定做得到的放進核心，其他寫成延伸，依順序做。
- 核心功能只用 FPGA 內部記憶體（M9K），不依賴 SDRAM。SDRAM 從 X2 才出現。
- 硬體只做軟體做不到或太慢的事：CPU、顯示、同步、暫存器。控制邏輯、七段解碼、按鈕的邊緣偵測都改由程式做。
- 每個模組都有 testbench，上板前先模擬。
- 跨人的介面先定好，每個人可以平行開發。目前還有幾個介面沒定，見「待確認事項」。

## 功能清單

核心 N1–N5 全部不用 SDRAM；延伸 X1–X3 依順序做。驗收條件還是草稿，等助教確認功能清單後再寫具體。

| 編號 | 層級 | 內容 | 驗收條件（草稿） |
| --- | --- | --- | --- |
| N1 | 核心 | SLM32 CPU（min profile）：多週期 FSM、TOS cache、trap。程式和資料放在 M9K | 指令測試程式在模擬和上板都通過；錯誤會觸發正確的 trap |
| N2 | 核心 | 顯示：VGA 640×480 @ 60 Hz；frame buffer 是 160×120、每像素 4-bit 調色盤索引，放大成 4×4 輸出；ping-pong 交換 | 畫面穩定，沒有撕裂 |
| N3 | 核心 | I/O：SW、KEY、HEX、LED 都對應到記憶體位址，由程式控制 | 程式能讀開關和按鈕，也能控制七段和 LED |
| N4 | 核心 | 彩虹貓程式：在 OS v1 上跑，畫出會動的彩虹貓 | 貓的動畫連續播放 |
| N5 | 核心 | OS v1（提案）：只有一個 task。開機後啟動彩虹貓；每次 vblank 中斷讀按鈕、更新七段，再回到彩虹貓；程式出錯觸發 trap 時，在七段顯示 `CAUSE` | 貓的動畫播放時，按按鈕七段會跟著變；故意觸發一個錯誤，七段顯示對的 `CAUSE` |
| X1 | 延伸 1 | 搶占式多工：在 OS v1 上加排程器，最多 4 個 task，每個 task 有自己的 ping-pong frame buffer，用 2 個開關選要看哪個 | 切換後看到不同 task 的畫面；切回來時，背景 task 的動畫已經往前走 |
| X2 | 延伸 2 | Bad Apple：影格存在 SDRAM，由程式讀出來播放 | 影片連續播放；解析度和 fps 還沒定 |
| X3 | 延伸 3 | TinyLM：用 Lisp 寫的很小的語言模型，把產生的文字顯示在畫面上 | 能產生並顯示文字；模型大小和速度還沒定 |

只做到核心，就已經是「自己的 CPU 跑自己的 OS，OS 上跑彩虹貓」。做到 X1，OS 才有多工。

為什麼 OS v1 放進核心（提案，2026-12-09）：v16 以前核心沒有 OS，reset 後 CPU 直接執行彩虹貓，OS 要到 X1 才出現；只做到核心的話，題目裡的「OS」一行都沒有。OS v1 只放一定做得到的部分：trap 的進出和 vblank 中斷本來就在 CPU 的第一批指令和 N1 的驗收裡，I/O 程式本來就要在 12/22 前寫；排程器、`wrreg sp` 換 stack、GC 這些難的部分留在 X1。代價是核心要靠中斷，組員 1 和組員 4 在 12/22 前的程式變多。退路：彩虹貓等交換時是自己讀記號，不靠中斷（[interfaces.md](interfaces.md) 的 P6），所以中斷上板出問題時，可以不開中斷直接跑彩虹貓，N4 還在，只是少了 N5。沒選的做法是把整個 X1 搬進核心：demo 比較完整，但核心的範圍大很多，又多壓在組員 1 身上。

程式用什麼語言寫（提案，2026-12-09，待全組同意）：

- **12/22 之後，所有人新寫的程式都用 Lisp**。Bad Apple 播放程式和 TinyLM 都是。所以 Lisp compiler 不再排在最後，12/22 前就要能用；v14 以前寫的是「compiler 排在 X3，N4、X1、X2 只靠 assembler」。
- **12/22 前上板的程式用組合語言**：彩虹貓（N4）、N3 的 I/O 程式和 OS v1（N5）。核心不靠 Lisp compiler 這一點沒有變。
- **在 trap 裡執行的程式可以用 Lisp 寫，但只能用一部分寫法**（2026-12-21 組員 1 改，提案）：trap 的 handler、UNIMPL 的模擬、GC、排程器可以用 Lisp；trap 的進出、換到 OS 的 stack、切換 task 這幾小段仍用組合語言（`tools/lispc/rt/handlers.asm` 和 OS 自己的組合語言函式）。為什麼：想在模擬器上寫、測 OS，也能用 IDE 的積木，少掉手寫組合語言的麻煩。
  - 原本一律用組合語言的兩個理由還在，改成這樣處理：
    - 在 trap 裡再觸發一次 trap，CPU 會 HALT。所以 trap 裡的 Lisp 不能配置記憶體（`cons`、會抓變數的 `lambda`、被抓又被 `set!` 的變數、用到外面變數的 named let 都會配置），要用 `min-profile` 編、不能用 `*`、`/`、`mod`（`[opt]` 指令在 min 版是 UNIMPL），也不能出現型別錯誤或 overflow。違反時模擬器會 double fault（狀態碼 1），用 `emu --min` 跑和 min 版 CPU 一樣；但只抓得到測試有跑到的路徑。
    - 切換 task 要換掉整個 stack。trap 一進來、還沒推東西之前，組合語言先存下被中斷的 task 的狀態、換到 OS 的 stack，Lisp 的 frame 都在 OS 的 stack 上；切換 task 由一個不會回來的組合語言函式做。
  - 代價：寫 handler 的人要記得這些限制，compiler 不檢查；handler 用到 OS 的全域變數時要自己換 `GB`（[os.md](os.md) 第 9b 題）；比手寫的組合語言慢。
  - 沒選的做法：照 12/9 的提案一律用組合語言。限制最少、最快，但 OS 只能手寫組合語言，也不能用積木。
- 好處：12/22 之後全組用同一種語言，「自己的 CPU 跑自己的 Lisp」在 demo 上看得到的部分變多。
- 代價：四個人的進度都靠 compiler，它有 bug 時全組一起被卡住；其他三位要學這個 Lisp 的寫法；Lisp 程式比手寫的組合語言慢，Bad Apple 的 fps 會受影響；FIXNUM 只有 29 位元，Lisp 程式不能直接拿一個完整的 32 位元的字（8 個像素），要拆成兩個 16 位元來讀寫，寫法見 [lispc/codegen.md](lispc/codegen.md) 的「32 位元的字」（提案）。
- 沒選的做法：只有組員 1 的程式用 Lisp，其他人自己選。compiler 出問題時不會卡住別人，但專題裡會有兩種語言寫的程式。

## 使用的 I/O

核心就用到開關、按鈕、七段、LED 四種基本 I/O 和進階的 VGA，符合「至少 3 種、其中 1 種進階」。X2 再加上 SDRAM。

| 裝置 | 類別 | 訊號 | 用途 |
| --- | --- | --- | --- |
| 滑動開關 | 基本 | `SW[9:0]` | 程式從記憶體位址讀。X1 用其中 2 個選 VGA 顯示哪個 task（哪 2 個還沒定） |
| 按鈕 | 基本 | `KEY0` | 硬體 reset（按下為低電位）：整台機器從頭開機（提案） |
| 按鈕 | 基本 | `KEY1` | 程式從記憶體位址讀（按下為低電位）。邊緣偵測由軟體做 |
| 七段顯示器 | 基本 | `HEX5`–`HEX0` | 程式寫記憶體位址來控制，每個七段一個暫存器（提案）。七段編碼、二進位轉十進位都由軟體做 |
| LED | 基本 | `LEDR[9:0]` | 程式寫記憶體位址來控制 |
| VGA | 進階 | `VGA_R/G/B[3:0]`、`VGA_HS`、`VGA_VS` | 畫面輸出，每個顏色 4 bit |
| SDRAM | 進階 | `DRAM_*`（16-bit 資料、13-bit 位址、2-bit bank） | 唯讀的大資料：Bad Apple 影格（X2）、TinyLM 權重（X3） |

各個程式用哪些開關和按鈕、七段和 LED 顯示什麼，由寫程式的人決定，還沒定。舊版寫死在硬體的用法（`SW[3:0]` 速度、`SW4` 暫停、`KEY1` 切換配色、`LEDR9` 心跳）都不再適用。

## 系統方塊圖

![系統方塊圖 · 框線顏色代表負責人，虛線框內是延伸功能 X2、X3](block-diagram.svg)

每一條線的名稱、寬度和方向見[介面關係圖與接線表](interfaces.md)。

資料怎麼流：

1. CPU 從主記憶體（M9K）取指令執行。程式碼、stack、heap 都在 M9K。
2. 程式需要影格或權重時，CPU 從 SDRAM 讀，讀的時候停下來等。
3. 程式透過 I/O 周邊讀 SW、KEY，寫 HEX、LED。
4. 程式把像素寫進目前 task 的背面 buffer，一次寫入是橫向相鄰的 8 個像素。8 張 frame buffer 是 4 個 task × ping-pong。
5. 顯示端把 `vga_timing` 的螢幕座標除以 4，讀出「顯示中的 task」的正面 buffer，經過調色盤送到 VGA。
6. 每張畫面掃完時，`vga_timing` 送出 vblank。frame buffer 在這時候把請求交換的 task 對調；I/O 周邊記下「vblank 待處理」，CPU 進入中斷。

## 模組規格與介面

最重要的介面只有一個：**CPU 對外只有一組記憶體匯流排，再加上中斷的兩條線。** 主記憶體、frame buffer、SDRAM、開關和七段，對程式來說都是記憶體位址，用一般的 load、store 指令存取。所以每個人的硬體只要回答同一個問題：「CPU 讀或寫我的位址時，我要做什麼」。

下表的模組名稱除了 `clk_gen`、`vga_timing`、`palette` 沿用舊版以外，都是為了寫這份文件暫時取的，由負責人定案。每個人的區塊裡面要不要再拆小模組，也由負責人決定。

| 模組（暫定名稱） | 負責 | 主要輸入 | 主要輸出 | 說明 |
| --- | --- | --- | --- | --- |
| `clk_gen` | 組員 3（提案） | `CLOCK_50` | `clk`（25 MHz）、`locked`；X2 再加 SDRAM 用的時脈 `[?]` | 包一個 Intel PLL IP（報告註明） |
| `cpu` | 組員 1 | 讀回資料、「等一下」、vblank 待處理 | 位址、寫入資料、讀取請求、寫入請求、「已接受中斷」、「已停機」（2026-12-12 由組員 1 定案） | SLM32-min。多週期 FSM，不做 pipeline；兩格、可以是空的 TOS cache（2026-12-14 由組員 1 決定，原本是一級，見 [cpu-internals.md](cpu/cpu-internals.md)）；trap、`status` 暫存器、中斷進入。加法器不限定數量，需要的地方就放一個（2026-12-12 由組員 1 決定）；全機一個 barrel shifter，固定量的移位直接用接線。`in`、`out` 不實作，當成 UNIMPL（提案） |
| `main_ram` | 組員 3（提案） | 位址、寫入資料、寫入請求 | 讀回資料 | M9K。程式碼、stack、heap、全域區共用同一個位址空間。用 `$readmemh` 讀 assembler 產生的 `.hex` 當初始內容。M9K 是同步讀取，資料晚一拍出來 |
| `reset_gen` | 組員 3（提案） | `KEY0`、`locked`（都是非同步） | reset | 把「`KEY0` 按下或 PLL `locked` 還沒拉高」用 2 級正反器同步成內部的 reset |
| `bus_decoder` | 組員 4（提案） | CPU 的位址和讀寫請求；各對象的讀回資料；`sdram_bridge` 的「等一下」 | 給各對象的讀寫請求；給 CPU 的讀回資料和「等一下」 | 看位址決定這次讀寫是給主記憶體、frame buffer、SDRAM 還是 I/O，並把被選到的對象的資料送回 CPU。資料晚一拍，所以「選誰」也要記一拍 |
| `io_periph` | 組員 4 | `SW`、`KEY1`（非同步）、匯流排、vblank 脈波、「已接受中斷」、「已停機」、4 個交換記號 | 讀回資料、`HEX0`–`HEX5`、`LEDR`、vblank 待處理、「目前 task」、「顯示中的 task」、「請交換」 | 程式讀寫的暫存器全部在這裡（提案）：SW、KEY 的 2 級正反器同步；HEX、LED 暫存器；vblank 待處理位元；和畫面有關的三個暫存器，用線接到 `frame_buffer`。讀回資料和 M9K 一樣晚一拍 |
| `vga_timing` | 組員 2 | reset | `x[9:0]`、`y[9:0]`、`active`、`hsync`、`vsync`、vblank 脈波 | sync 為負極性；vblank 在可見區域結束時（第 480 行畫完、進入垂直遮沒區）出一個脈波，和舊版的 `frame_tick` 是同一個時間點 |
| `frame_buffer` | 組員 2 | 寫像素的位址和資料、「目前 task」、「顯示中的 task」、「請交換」、vblank 脈波、`x`、`y` | 調色盤索引 `idx[3:0]`、4 個交換記號 | 8 張 M9K buffer（4 個 task × ping-pong），每張 160×120 × 4 bit，排成 2,400 個 32 位元的字，一個字是橫向相鄰的 8 個像素（提案）。寫入一律進「目前 task」的背面；讀出一律讀「顯示中的 task」的正面，座標是螢幕座標右移 2 位（每個邏輯像素放大成 4×4）。收到「請交換」只記下記號，等 vblank 脈波才把正面和背面對調（提案）。在匯流排上只能寫，不能讀 |
| `palette` | 組員 2 | `idx[3:0]` | `rgb[11:0]` | 一組固定的 16 色，寫死在硬體裡，所有 task 共用（提案）。輸出到 `VGA_R/G/B`，非 active 區域輸出黑色。M9K 讀取會晚一拍，`hsync`、`vsync`、`active` 要延遲同樣的拍數再送出去，這個對齊在組員 2 自己的範圍內處理 |
| SDRAM IP（X2） | 組員 3 整合 | Avalon-MM：位址、讀取請求 | `readdata[15:0]`、`readdatavalid`、`waitrequest`、`DRAM_*` | Intel SDRAM Controller IP，用 Platform Designer 產生（報告註明）。IP 沒有「初始化完成」的訊號，初始化期間用 `waitrequest` 讓存取等待。用什麼時脈還沒定 |
| `sdram_bridge`（X2） | 組員 3 | SDRAM 讀取請求和位址；IP 的 `readdata`、`readdatavalid`、`waitrequest` | 32 位元的資料、「等一下」；給 IP 的位址和讀取請求 | 把 CPU 的一次讀取轉成兩次 16 位元的讀取，合成 32 位元（提案）。資料回來之前拉著「等一下」，CPU 停住。不做 cache。SDRAM 如果用別的時脈，跨時脈在這個模組裡處理 |
| 頂層 `nyancat_top` | 組員 1 | 板上腳位 | 板上腳位 | 把上面的模組接起來；腳位對應 |

共同規則：

- 核心的模組全部用同一個 25 MHz 的時脈 `clk`，它同時是 VGA 的像素時脈（提案）。核心功能沒有跨時脈域的訊號。
- 匯流排的節奏（2026-12-12 由組員 1 定案）：CPU 送出讀取請求，下一拍看「等一下」。是 0 就拿讀回資料；是 1 就停在原地，等它變 0 的那一拍再拿。主記憶體和 I/O 永遠下一拍就給資料，不用管這條線。只有 `sdram_bridge` 會拉它，核心階段這條線接 0。
- 匯流排只做 32 位元整字的讀寫，沒有 byte enable。8、16 位元的存取（`load_8`、`store_16` 這類）在 min profile 是 UNIMPL，由軟體模擬。
- 硬體沒實作的指令一律觸發 UNIMPL trap，由軟體模擬。這樣同一份 binary 在 min 和完整版 CPU 上都能跑，差別只有速度。
- reset（提案）：內部 reset 為高電位有效、同步 reset。`reset_gen` 把「`KEY0` 按下或 PLL `locked` 還沒拉高」合成 reset 請求，用 2 級正反器同步後給所有模組。
- 非同步的輸入（SW、`KEY1`）只在 `io_periph` 裡同步一次，其他模組拿到的都是同步後的值。
- 介面一旦定案，要改必須全組同意，並更新這份 spec。

### SLM32 為這個專題補的部分

指令集以 SLM32 v0.2 為基礎，用 SLM32-min profile。下面的修改已寫成 [SLM32 v0.2.4](slm32-v0.2.4.toml)（前七點是 v0.2.1 加的，接著兩點是 v0.2.2 加的，再一點是 v0.2.3 加的，最後七點是 v0.2.4 加的），encoding 不變，也沒有新增 opcode。指令的細節以那份檔案為準。

1. **新增 cause `vblank` = `00010000`**：進入點照舊是 `TVEC + 4 × cause`。
2. **新增系統暫存器 `status` = `1001`**：bit 0 是 IE（中斷開關），可讀可寫，reset 後是 0；bit 1 唯讀地顯示 `in_trap`。開關中斷用現有的 `rdreg`、`wrreg`。
3. **接受中斷的條件**：一條指令做完、下一條還沒開始時，「vblank 待處理」、「IE = 1」、「`in_trap = 0`」三個條件都成立。
4. **進入中斷**：`CAUSE = vblank`；`EPC` 指向下一條還沒執行的指令；`PC = TVEC + 4 × vblank`；`in_trap = 1`；同時通知周邊清掉「vblank 待處理」。用 `iret` 返回。
5. **在 trap 裡時，vblank 先等**：GC 或 UNIMPL 模擬執行時，vblank 只記下來，等 `iret` 後再處理。這不算巢狀錯誤，不會 HALT。真正的巢狀錯誤照舊 HALT。
6. **`HL`、`GB` 必須可寫**：v0.2 允許 min profile 把它們做成唯讀常數，但每個 task 有自己的 heap 和全域區，切換 task 時要換掉這兩個暫存器。`TVEC` 全系統只有一個，可以維持唯讀。
7. **TOS cache 對軟體不可見**：`rdreg sp`、`wrreg sp` 的一致性由硬體負責。

下面兩點是 v0.2.2 加的，是提案，還沒經過全組同意：

1. **reset 後的狀態**：`TVEC` 固定是 0，做成唯讀。reset 後 `PC` = 0，也就是把 reset 當成第 0 號進入點；位址 0 放一條 `jmp` 跳到開機程式。`SP` 的 reset 值是 `0x0001_0000`，stack 往高位址長。IE 和 `in_trap` 都是 0。其他暫存器由開機程式自己設。
2. **`in`、`out`**：硬體不實作，觸發 UNIMPL。之後 OS 可以在 handler 裡給它們意義，例如讓 `out` 變成「在畫面上印一個字」。

下面一點是 v0.2.3 加的，是提案，還沒經過全組同意：

1. **`pushi` 的運算元改標 `S16`**：`pushi` 的立即值本來就是有號數，原本標的 `U16` 只表示寬度。assembler 把規格檔當指令表讀，改標之後才分得出 `pushi -1` 合法、`jmp -4` 不合法。只改標示，CPU 不受影響。理由見 [assembler.md](assembler.md)。

下面八點是 v0.2.4 加的（2026-12-09，第 8 點 2026-12-11），是提案，還沒經過全組同意。它們補的是規格檔原本沒寫清楚的地方；CPU 和模擬器要做得一模一樣，所以每一點都要有確定的答案：

1. **`SP` 指下一個空格**：push 是「寫在 `SP`，然後 `SP` 加 4」，stack 最上面的值在 `SP − 4`。reset 值 `0x0001_0000` 就是第一個值的位置；stack 的範圍是「底到 `SP`，不含 `SP`」，GC 照這個範圍掃；`call` 時新的 `FP` 就是當時的 `SP`。`rdreg sp` 讀到的是這條指令執行前的 `SP`。沒選的做法是 `SP` 指最上面的值：比較直覺，但 `0x0001_0000` 那格永遠空著，範圍的兩端都要加 4。CPU 內部有 TOS cache，用哪種指法都可以，只要 `rdreg sp`、`wrreg sp` 給出約定的值。
2. **`FP` = 0 代表沒有 frame**：reset 後 `FP` = 0，OS 啟動新 task 時也設成 0。`ret` 先看 `FP`，是 0 就觸發 BAD_FRAME，什麼都不動。`call` 會把舊的 `FP` 存進 frame，所以最外層的函式回傳後 `FP` 自動變回 0。代價是一個「是不是全 0」的比較。OS 可以把 BAD_FRAME 當成「這個 task 做完了」。沒選的做法是硬體不檢查：`main` 回傳時 CPU 會把不相干的資料當成位址跳過去。
3. **`ldarg`、`starg` 每次讀 `argc` 來檢查**：`argc` 存在 frame 裡，所以這兩條指令各讀兩次記憶體。這是最單純的 FSM，先這樣做。之後再讓 CPU 自己記一份 `argc`（軟體看不到，和 TOS cache 一樣），省掉一次讀取；那份副本在 `call`、`ret`、`wrreg fp` 時都要更新，`tailcall` 的 handler 用軟體改了記憶體裡的 `argc` 時也要跟上。沒選的做法是硬體不檢查：參數個數不對時板子上不會 trap。
4. **不認得的 opcode 一律 UNIMPL**：規格檔沒定義的 opcode 和沒實作的 `[opt]` 指令走同一條路。解碼器只要一條規則；handler 本來就要讀出指令來解碼，認得的就模擬，不認得的就結束那個 task。代價是 `CAUSE` 分不出「不是指令」和「沒實作」。沒選的做法是另外觸發 INVALID：解碼器要多一張「有定義但沒做」的清單。
5. **其他沒寫到的錯誤情況**：`rplaca`、`objref`、`closureenv` 這類指令拿到型別不對的值，觸發 TYPE_ERROR，和 `car`、`cdr` 一樣；在 trap 裡執行 `trap` 指令和在 trap 裡出錯一樣，HALT；不在 trap 裡執行 `iret` 不檢查，等於跳到 `EPC`；保留的系統暫存器編號觸發 INVALID；指令裡沒用到的 bit 硬體不看。
6. **`ldenv`、`stenv`、`makeclosure` 硬體只檢查 tag**：`ENV` 是不是 object 看最低 3 bit 就知道，不用讀記憶體；是不是 environment 這一種 object 寫在 header 裡，要多讀一次。常見的錯誤是環境是 NIL，只看 tag 就抓得到。種類不對只會來自 compiler 或 OS 的 bug，由模擬器檢查。代價是板子上 `ENV` 裡放了別種 object 時不會 trap。
7. **位元組順序是小端**：一格 32 位元佔 4 個位址，最低的位址對應最低的 8 位元，和 x86、ARM、RISC-V 一樣。`load_8` 這類指令在 min 版是 UNIMPL，硬體現在不受影響；模擬器、OS 的 handler 和之後做進硬體的人要用同一個答案。SDRAM 的兩格 16 位元哪一格是高位由組員 3 決定，建議也用「低位址放低位」，整台機器才一致。
8. **`tailcall` 時 `FP` 跟著 frame header 移**：參數放在 `FP` 下面，header 在 `FP` 上面。規格檔原本同時寫了「`FP` 保持不變」和「新的 argc 可以和原本不同，header 整體位移」，參數變多時兩句不能同時成立。改成：frame 的底（`FP − 4 × 舊 argc`）不變；先讀出 saved FP、saved ENV、return PC，再由低往高把新參數搬到底開始的位置；`FP` = 底 + 4 × 新 argc，在那裡寫回 header，argc 改成新的；`SP` = `FP` + 16；`ENV` 不變。header 裡的值不變，所以 `ret` 照樣退回底、回到原本的呼叫者。理由是 Lisp compiler 只有呼叫別的函式（互相遞迴、把下一步當參數傳）才用 `tailcall`，自己呼叫自己用 `starg` 加 `jmp`，所以 argc 通常不同。代價是每次要搬「新參數 + 3 格 header」。沒選的做法：規定新舊 argc 一樣，`FP` 真的不變，但 compiler 的用法大多不能用 `tailcall`；每個 frame 預留最多的參數格數，不用搬 header，但每次 `call` 都浪費 stack，`call`、`ret` 也要改。min 版的 CPU 把 `tailcall` 當 UNIMPL，由 OS 的 handler 照同一個定義搬；它也是效能 bonus 的候選。

stack 滿了硬體不擋（提案）：CPU 不知道每個 task 的 stack 到哪裡為止，push 太多會寫進相鄰的記憶體。做法是 OS 在每段 stack 的頂端放一格固定的值（哨兵），每次切換 task 時檢查它還在不在，不在就結束那個 task；記憶體排成每個 task 的 stack 上面接它自己的 heap，先被蓋掉的就是它自己的資料。代價是最晚要到下一次切換才發現。沒選的做法是加一個「stack 上限」的系統暫存器，硬體每次 push 都比：錯誤當場抓到，但要改指令集、多一個比較器，handler 開始執行時 stack 還是滿的。核心的 OS v1 只有一支程式，X1 多工才需要這個。

設計代價（Q&A 要能講）：

- GC 執行超過一張畫面的時間（約 16.8 ms）時，這段時間不會切換 task，畫面會停住一下。允許在 GC 中被中斷就要保存兩份 `EPC`、`CAUSE`，trap 機制會複雜很多，所以不做。
- 切換 task 時要用 `wrreg sp` 換掉整個 stack。換之前，TOS cache 裡的值要先寫回記憶體，否則新 task 會看到舊 task 的 stack 頂端。這件事由硬體在 `wrreg sp` 裡自動處理，代價是 `wrreg sp` 最多多一次寫入（2026-12-14：TOS cache 改成可以空的之後，寫回舊 stack 就好，不用重新載入，也不用多的 FSM state）。testbench 要專門測這一點。
- `jmp`、`call`、`pushraw`、`load_abs`、`store_abs` 的立即值只有 16 位元。程式碼要放在前 64 KB。所以 I/O 暫存器排在前 64 KB 的最後一小段，一條 `load_abs` 或 `store_abs` 就碰得到；frame buffer 和 SDRAM 在 64 KB 以上，程式要先把位址放上 stack。

### 跨人的介面

依提案，CPU 只接 `bus_decoder` 和中斷的兩條線，其他對象都接在解碼器後面。訊號的細節見 [interfaces.md](interfaces.md)。

- **CPU ↔ 組員 4（`bus_decoder`）**：整組匯流排：位址、寫入資料、讀寫請求、讀回資料、「等一下」。
- **CPU ↔ 組員 4（`io_periph`）**：「vblank 待處理」、「CPU 已接受，請清除」兩條訊號。待處理位元屬於周邊，要不要接受（IE、`in_trap`）屬於 CPU。兩條同一拍來時，待處理位元留著（提案）。
- **組員 4 ↔ 組員 2**：寫像素的位址和資料從 `bus_decoder` 接到 `frame_buffer`；「目前 task」、「顯示中的 task」、「請交換」從 `io_periph` 接到 `frame_buffer`，4 個交換記號接回來。
- **組員 4 ↔ 組員 3**：SDRAM 讀取請求和位址；32 位元的資料和「等一下」。
- **組員 2 → 組員 4**：`vga_timing` 的 vblank 脈波。

### 硬體與軟體的邊界

寫程式的人可以假設下面這些事，不用處理硬體的時序問題。前六點依提案寫：

- 所有 I/O 都是記憶體位址，位址見「記憶體配置」。I/O 暫存器用一條 `load_abs` 或 `store_abs` 就能讀寫。
- 程式只能寫「目前 task」的背面 buffer，不能讀回，也碰不到別的 task 的畫面。實際寫到 8 張裡的哪一張由硬體決定。
- 一次寫入是橫向相鄰的 8 個像素，不能只改其中一個。圖的位置對齊 8 的倍數最好畫；畫在任意位置的小圖，程式要自己把那 8 個像素的顏色都算出來再寫。
- 畫完一張後寫「請交換」，然後讀同一個暫存器，等記號消失再畫下一張。交換在 vblank 才生效，所以不管什麼時候寫都不會撕裂。
- 交換後拿到的背面是上上張的內容，不是剛畫好的那張。所以每張都要整張重畫，不能只改有變動的地方。
- 每個七段有自己的暫存器，互不影響。10 顆 LED 共用一個暫存器，多個 task 都要寫的話，要先約定由誰寫。OS v1 在中斷裡也會寫七段，所以核心就要約定 OS 和彩虹貓各用哪些七段和 LED（還沒定）。
- SDRAM 對程式是唯讀的。讀的時候 CPU 會停住等資料，程式看起來只是一條比較慢的 load。
- 程式看不到 TOS cache。
- SW、`KEY1` 讀到的是同步後的值。KEY 板上已有硬體防彈跳，硬體不做邊緣偵測；OS 在每次 vblank 中斷讀一次，用軟體比較前後兩次的值。一秒讀 60 次不會漏按。
- 「vblank 待處理」只有 1 bit。中斷來不及處理時，連續兩次 vblank 只會記成一次，所以 OS 不能用進中斷的次數來算時間。
- operand stack 上的 raw value 不能跨過可能觸發 GC 的指令（SLM32 的 raw value liveness rule）。這由 compiler 和寫組合語言的人保證，硬體不檢查。

## 軟體

### OS

OS 分兩版做（提案，2026-12-09）。這一節只寫 OS 要做到什麼；怎麼寫由負責人決定。

**OS v1（N5，12/22 前）**：只有一個 task，就是彩虹貓。

- **開機**：reset 後先進 OS，OS 準備好彩虹貓要用的 stack，打開中斷，再讓彩虹貓開始執行。「目前 task」和「顯示中的 task」都是 0。
- **vblank 中斷**：每張畫面進一次 OS。OS 讀按鈕、做邊緣偵測、更新七段，然後用 `iret` 回到彩虹貓。不切換 task。
- **出錯**：彩虹貓觸發 trap（型別錯誤、overflow 這類）時，OS 在七段顯示 `CAUSE`，不再回到彩虹貓。
- **UNIMPL 當成錯誤**：碰到硬體沒做的指令時，和其他錯誤一樣在七段顯示 `CAUSE`，不模擬那條指令。彩虹貓只用 CPU 的第一批指令，正常執行時不會碰到 UNIMPL；碰到了就是程式或 CPU 有 bug，停下來顯示原因比較好查。代價是 12/22 的核心版本跑不了用到 `[opt]` 指令的程式，例如 compiler 輸出的 `tailcall`、乘除法。沒選的做法是 OS v1 就附上模擬指令的 handler：之後的程式直接能用，但組員 1 在 12/22 前又多一塊。
- **不做**：排程器、切換 task、GC、stack 的哨兵、模擬 UNIMPL 指令。彩虹貓不用 heap，只有一支程式也不會有別的 task 被蓋掉。

OS v1 還沒定的事，見「待確認事項」：trap 的進出（組員 1）和中斷裡的 I/O 程式（組員 4）之間怎麼呼叫、各自能用哪些 stack 和暫存器；七段和 LED 在 OS 和彩虹貓之間怎麼分。

**X1 的 OS**：在 OS v1 上加下面這些。

- **task**：最多 4 個，程式都放在 M9K 裡，OS 的 task 表記錄每個 task 的起始位址和保存下來的狀態。
- **排程**：每次 vblank（每秒約 60 次）換下一個 task，輪流執行（round-robin）。
- **切換 task 時保存的狀態**：`SP`、`FP`、`HP`、`HL`、`ENV`、`GB`、`EPC`。TOS cache 由硬體在 `wrreg sp` 時處理，OS 不用管。
- **heap 和 GC**：每個 task 有自己的 heap 區段，GC 只掃自己的 stack 和 heap，時間比較短，出問題也只影響自己。不用 heap 的程式可以分到 0。代價是每個 task 的 heap 大小固定，不能互相借用。
- **畫面**：每個 task 畫自己的背面 buffer，畫完自己請求交換。OS 在切換 task 時寫「目前 task」暫存器，並依 SW 寫「顯示中的 task」暫存器。
- **I/O**：按鈕在 vblank 中斷裡用軟體讀，用軟體做邊緣偵測。

**UNIMPL 的 handler**：12/22 之後寫，讓 OS 模擬硬體沒做的指令。第一支用到 `[opt]` 指令的程式上板之前要寫好：Lisp 程式的 `tailcall` 和乘除法，還有效能提升 bonus 量速度的那支程式。哪一天要好還沒定。效能提升的 v1 是 12/22 的 CPU，handler 是軟體，晚一點寫不影響 v1 打 tag。

### 程式

| 程式 | 層級 | 負責 | 語言（提案） | 說明 |
| --- | --- | --- | --- | --- |
| 彩虹貓 | N4 | 組員 2 | 組合語言 | 畫出會動的彩虹貓。圖塊資料由 GIF 轉 `.hex` 工具產生 |
| OS 核心 | N5、X1 | 組員 1 | 組合語言、Lisp | 見上一節。N5（12/22 前）：開機、trap 和中斷的進出、出錯時顯示 `CAUSE`。12/22 之後：UNIMPL 的 handler。X1：排程器、切換 task、GC。在 trap 裡執行：trap 的進出、換 stack、切換 task 用組合語言，其他可以用 Lisp，但只能用「程式用什麼語言寫」列的那部分寫法（2026-12-21，提案） |
| OS 的 I/O 程式 | N3、N5、X1 | 組員 4 | 組合語言 | 讀按鈕、七段的二進位轉十進位、切換顯示的 task。12/22 前寫在 vblank 中斷裡讀按鈕和更新七段的部分（v16 以前排在 X1）；X1 再加切換顯示的 task。在 vblank 中斷裡執行。12/21 起 trap 裡可以用一部分 Lisp（見「程式用什麼語言寫」），要不要改用 Lisp 由組員 4 決定 |
| Bad Apple 播放程式 | X2 | 組員 3 | Lisp | 從 SDRAM 讀影格畫到 frame buffer。解析度、fps、壓縮方式還沒定 |
| TinyLM | X3 | 組員 2 | Lisp | 很小的語言模型，權重放 SDRAM，把產生的文字畫到畫面上。模型大小還沒定 |

### 工具

| 工具 | 負責 | 說明 |
| --- | --- | --- |
| assembler | 組員 1 | 用 Rust 重寫（提案）：執行時讀 SLM32 的規格檔當指令表，把多個組合語言檔一次組成一份 Quartus 和 Icarus 都能讀的 `.hex`。舊的 [turing-complete-assembler](https://github.com/iceice666/turing-complete-assembler) 讀過之後只沿用「掃兩遍」的做法，程式幾乎都要重寫。另外輸出一份給模擬器讀的對照表。設計見 [assembler.md](assembler.md) |
| SLM32 模擬器 | 組員 1 | 在電腦上跑的普通程式，不是 Verilog。讀 assembler 產生的同一份 `.hex`，一條一條執行指令，把 frame buffer 存成圖檔。不管時脈和 TOS cache，只管每條指令做完的結果。用 Rust 寫，分三版做。2026-12-11 全組同意正式採用，當作 CPU 的行為對照。設計和實作進度見 [emulator.md](emulator.md) |
| Lisp compiler | 組員 1 | 12/22 前要能用，之後所有人新寫的程式都靠它（提案）。用 Rust 寫；先建 AST，再跑幾個 pass 做最佳化（算術用 egg，tail call 另一個 pass），最佳化不能改變程式會不會觸發 trap；每一種 Lisp 寫法對應一段固定的堆疊機指令；輸出組合語言，再交給 assembler。設計見 [lispc/README.md](lispc/README.md) |
| GIF 轉 `.hex` 工具 | 還沒定 | 沿用舊版的工具，改成產生程式要用的圖塊資料。提案是輸出組合語言檔（label、`.word`、`.equ`），和程式一起交給 assembler，見 [assembler.md](assembler.md) |
| Bad Apple 壓縮工具（X2） | 組員 3 | 把影片轉成放進 SDRAM 的資料 |

模擬器有兩個用途（2026-12-11 全組接受）：

- 寫程式的人只要有 assembler 和模擬器就能開始，不用等 CPU。
- 當 CPU 的對照組：同一支程式在模擬器和 CPU 上各跑一次，結果不一樣就是其中一邊有 bug。

代價是多一個工具要寫，而且指令集有兩份實作，規格改了兩邊都要改。兩邊不一致時以 [SLM32 的規格檔](slm32-v0.2.4.toml)為準。沒選的做法是不寫模擬器、程式直接在 Icarus 裡跑 CPU；那樣程式要等 CPU 寫好才能測，出錯時也分不出是程式錯還是 CPU 錯。

### 哪些軟體可以用 AI 寫

[AI 使用政策](ai-policy.md)原本只規定了 Verilog、testbench 不能用 AI 寫，GIF 轉 `.hex` 的腳本可以。2026-12-09 政策表加上軟體的規則，取代 12/8 的提案：「程式本身自己寫，測試可以用 AI 寫」。以 [ai-policy.md](ai-policy.md) 為準，下表是同一件事的整理：

| 類別 | 有哪些 | 能不能用 AI 寫 |
| --- | --- | --- |
| 工具的核心邏輯 | assembler、SLM32 模擬器、Lisp compiler 裡決定程式怎麼運作的部分：解碼和執行指令、什麼時候報錯、assembler 的解析和編碼、compiler 產生指令 | 不行，由負責人自己寫。AI 只解釋 |
| OS 本體的核心邏輯 | OS 核心：trap 的進出、排程器、task 切換、GC、UNIMPL 的 handler。OS 的 I/O 程式：讀按鈕、七段的二進位轉十進位、切換顯示的 task | 不行，由負責人自己寫。AI 只解釋 |
| 上面兩類的機械性改動 | 不改行為的結構調整（拆檔、搬程式、改名）；把 spec、指令集檔裡已經定好的表照抄成程式（例如錯誤表變成 enum） | 可以（v18 加）。表沒寫清楚的地方由負責人決定，什麼情況用到哪個錯誤仍是核心邏輯 |
| OS 以外、在 SLM32 上跑的程式 | 彩虹貓、Bad Apple 播放程式、TinyLM，組合語言和 Lisp 都算 | 不限制。用了 AI，負責人要讀過，講得出程式怎麼運作 |
| 工具和 OS 本體的測試 | assembler、模擬器、compiler 的測試程式和測試資料；用來測 OS 的程式 | 可以。負責人要讀過，講得出每個測試在測什麼 |
| 測試用的組合語言程式 | CPU 的指令測試程式：每條指令、每種 trap 各測一次的那些組合語言程式 | 可以。它們在模擬器上跑，也在 CPU 的 testbench 裡跑。載入程式、檢查結果的 testbench 本身是 Verilog，照舊自己寫 |
| testbench 讀的測資檔 | 一行一筆輸入和預期輸出的資料檔，例如 ALU 的 `sim/golden/alu.csv` | 可以（v24 加）。預期答案從 SLM32 模擬器或規格檔來，不能拿被測的 Verilog 跑出來的結果；讀檔和比對的 testbench 照舊自己寫 |
| Verilog 的模組宣告 | 照 spec、[interfaces.md](interfaces.md) 已經定好的介面抄出模組名稱、埠的方向和寬度，例如 `clk_gen` | 可以（v20 加）。只到宣告，模組裡面的內容由負責人自己寫；文件沒寫清楚的埠和名字由負責人決定 |
| 轉檔工具 | GIF 轉 `.hex` 工具、Bad Apple 壓縮工具 | 可以。GIF 工具現行政策已經允許；壓縮工具是同一類，把資料轉成硬體讀得懂的格式。負責人要讀過、測過，講得出壓縮的方法 |

Verilog 和 testbench 照舊不能用 AI 寫，只有上表的模組宣告例外（v20，2026-12-12）；testbench 讀的測資檔是資料，不算 testbench（v24，2026-12-13）。上表的「測試」不包括 Verilog 的 testbench。

12/8 的版本是「電腦上跑的工具可以用 AI 寫，SLM32 上跑的程式自己寫」。現在反過來：三個工具和 OS 本體自己寫，其他程式不限制。改成現在這樣之後：

- 好處：assembler、模擬器、compiler 和 OS 本體裡都有 Q&A 可能會問的設計取捨，例如 Lisp 怎麼變成堆疊機指令、模擬器怎麼處理 trap、task 切換保存什麼。自己寫的才講得出來，commit 紀錄也是自己的。測試是用來檢查的，不是交出去的設計；讓 AI 寫測試，測得到的情況比較多。
- 代價：12/8 沒選「全部自己寫」，理由是組員 1 的工作量做不完，這個問題還在。組員 1 要手寫 CPU、assembler（12/15 要能產生 `.hex`）、模擬器、Lisp compiler（12/22 前要能用）和 OS 核心。組員 4 的 OS I/O 程式也要手寫。
- 要注意的邊界：CPU 的指令測試程式可以用 AI 寫，但它只是 testbench 讀進去的資料。testbench 怎麼載入、怎麼判斷對錯是 Verilog，由負責人自己寫；測試程式測了什麼、漏了什麼，負責人也要自己看過，因為 N1 的驗收靠它。

「Lisp 怎麼變成堆疊機指令」Q&A 可能會問，compiler 的負責人要能自己講。OS 以外的程式不限制，但 Q&A 一樣會問：彩虹貓怎麼畫、Bad Apple 怎麼解壓，負責人不管有沒有用 AI 都要能自己講。

這些規則已經寫進 [ai-policy.md](ai-policy.md) 的政策表和 `AGENTS.md`（2026-12-09）。測試、測試用的組合語言程式和轉檔工具現在就可以用 AI 寫。

v18 再放寬機械性改動。好處是拆檔、照抄錯誤表這種不需要判斷的工作不佔負責人的時間，負責人的時間留給核心邏輯。代價是程式碼裡有一部分不是負責人打的，所以這些改動分開 commit、在紀錄表記一列，Q&A 時講得出「這部分是 AI 搬的，邏輯是我寫的」。沒選的做法是連膠水程式（命令列參數、讀檔寫檔、輸出格式）也交給 AI；那樣省更多時間，但它和核心邏輯的界線比較模糊。

## 時脈與記憶體規劃

### 時脈域

核心功能只有一個時脈（提案）：CPU 和 VGA 共用 25 MHz 的 `clk`。

為什麼不讓 CPU 跑快一點：CPU 跑 50 MHz 的話指令數是兩倍，但 vblank 脈波、frame buffer、暫存器的線都要處理兩個時脈之間的關係，加法器和 barrel shifter 也要在 20 ns 內做完。核心的終點是彩虹貓動起來，單一時脈讓四個人的模組之間完全沒有跨時脈的問題。速度不夠時，先靠「一次寫 8 個像素」解決。

| 時脈 | 頻率 | 使用者 |
| --- | --- | --- |
| `CLOCK_50` | 50 MHz | 只給 PLL 用 |
| `clk` | 25 MHz（標準是 25.175 MHz，多數螢幕接受 25.000 MHz） | 核心的所有模組 |
| SDRAM 時脈、`DRAM_CLK`（X2） | `[?]`；`DRAM_CLK` 有相位偏移，偏移量要上板實測調整 | SDRAM IP、SDRAM 晶片 |

需要同步的地方：

- 按鈕、開關 → `clk`：2 級正反器，在 `io_periph` 裡。
- reset 請求（`KEY0`、`locked`）→ `clk`：2 級正反器，在 `reset_gen`。
- X2：SDRAM 如果不是用同一個 25 MHz，`sdram_bridge` 的兩邊要跨時脈。SDRAM 用什麼時脈還沒定。

frame buffer 用 M9K 的兩個埠，一個埠給 CPU 寫，一個埠給顯示端讀，兩個埠是同一個時脈。

### VGA 640×480 @ 60 Hz 時序

| 方向 | 可見 | front porch | sync | back porch | 總數 |
| --- | --- | --- | --- | --- | --- |
| 水平（像素） | 640 | 16 | 96 | 48 | 800 |
| 垂直（行） | 480 | 10 | 2 | 33 | 525 |

25 MHz ÷ (800 × 525) ≈ 59.5 Hz，一張畫面約 16.8 ms。這也是 vblank 中斷的間隔，也就是每個 task 一次能跑的時間。

vblank 在第 480 行畫完時發出。之後的 45 行（約 1.4 ms）是垂直遮沒區，螢幕上沒有東西在畫。

### 內部記憶體（M9K）預算

10M50 的 M9K 共約 1,638 Kbit（182 個 block）。下表是粗估：

| 用途 | 大小 | 計算 |
| --- | --- | --- |
| 8 張 frame buffer | 約 614 Kbit | 4 個 task × 2 張 × 160×120 × 4 bit；每張 76.8 Kbit |
| 主記憶體：程式碼、stack、heap、全域區（4 個 task 一起分） | 剩下約 1,000 Kbit（約 125 KB） | 1,638 − 614 |

換算成 block 會再少一點。一個 M9K block 是 9,216 bit，但資料寬度是 4 或 32 位元時只用得到 8,192 bit。一張 frame buffer（2,400 個字 × 32 bit）約要 10 個 block，8 張約 80 個；剩下約 100 個 block，當 32 位元寬的主記憶體約 100 KB。這是手算的估計，實際的 block 數以 Quartus 的 fitter report 為準。

為什麼 frame buffer 放 M9K：每張只有 76.8 Kbit，放得下；而且 M9K 有兩個埠，CPU 寫和 VGA 讀可以同時進行，不用排隊。

為什麼大資料一定要 SDRAM：Bad Apple 原片約 6,500 張，160×120 黑白不壓縮約 126 Mbit（約 16 MB）；TinyLM 如果是 26 萬個參數 × 8 bit 約 2 Mbit。兩個都超過 M9K 的 1.6 Mbit。

### 記憶體配置

位址空間是 32 位元。下面的配置是提案。

已經確定的限制：

- 程式碼和資料共用同一個位址空間（von Neumann），這是 SLM32 原本的假設：UNIMPL 的 handler 要從 `[EPC]` 讀出指令來模擬。
- 程式碼放在前 64 KB，因為 `jmp`、`call` 只帶 16 位元位址。
- 每個 task 有自己的 stack、heap（`HP`–`HL`）和全域區（`GB`）。

提案多加兩條：

- 所有位址都排在 256 MB 以下。SLM32 的 FIXNUM 只有 29 位元，最大到 `0x0FFF_FFFF`；位址超過這個數字，Lisp 程式就不能把位址當成一般的數字來算。
- I/O 暫存器放在前 64 KB 的最後 256 bytes，因為 `load_abs`、`store_abs` 只碰得到前 64 KB。

四個區域：

| 位址範圍 | 內容 | 讀寫 |
| --- | --- | --- |
| `0x0000_0000` – `0x000F_FFFF` | 主記憶體。實際裝多大看 fitter report，約 100 KB | 讀、寫 |
| 其中 `0x0000_FF00` – `0x0000_FFFF` | I/O 暫存器。主記憶體在這裡挖掉 256 bytes | 看暫存器 |
| `0x0010_0000` – `0x0010_257F` | frame buffer 視窗：2,400 個字 | 只能寫 |
| `0x0400_0000` – `0x07FF_FFFF` | SDRAM，64 MB（X2） | 只能讀 |

解碼只看三個地方：bit 26 是 1 就是 SDRAM；否則 bit 20 是 1 就是 frame buffer；否則看是不是落在 `0xFFxx`，是就是 I/O，不是就是主記憶體。

主記憶體裡面：

| 位址 | 內容 |
| --- | --- |
| `0x0000` – `0x03FF` | trap 進入點表，256 格，每格一條指令。第 0 格是 reset，第 16 格（`0x0040`）是 vblank |
| `0x0400` 起 | 程式碼，必須在 `0xFEFF` 以前 |
| `0x1_0000` | `SP` 的 reset 值。OS 開機後再用 `wrreg sp` 換到各 task 自己的 stack |

各 task 的 stack 和 heap 放在哪裡由 OS 決定，硬體不管。

frame buffer 視窗：第 y 行（0–119）的第 w 個字（0–19）在 `0x0010_0000 + 4 × (y × 20 + w)`，一行接一行，中間沒有空隙。一個字是 8 個像素，每個 4 bit；哪 4 bit 是最左邊的像素由組員 2 決定。程式要跳到任意一行時要自己算 `y × 20`（用 `y × 16 + y × 4`）；之後每換一行加 80。

I/O 暫存器：

| 位址 | 名稱 | 讀寫 | 內容 |
| --- | --- | --- | --- |
| `0xFF00` | `SW` | 讀 | bit 9–0，同步後的值 |
| `0xFF04` | `KEY` | 讀 | bit 1 是 `KEY1`，按下為 0。bit 0 是 `KEY0`；它是 reset，所以程式永遠讀到 1 |
| `0xFF08` | `LEDR` | 寫 | bit 9–0 |
| `0xFF10` – `0xFF24` | `HEX0` – `HEX5` | 寫 | 各用 bit 7–0，直接是每一段的亮滅，0 是亮；bit 7 是小數點 |
| `0xFF40` | 目前 task | 寫 | bit 1–0。OS 在切換 task 時寫 |
| `0xFF44` | 顯示中的 task | 寫 | bit 1–0。OS 依 SW 寫 |
| `0xFF48` | 請交換 | 寫、讀 | 寫任何值 = 目前 task 請求交換。讀回 bit 0 = 目前 task 的記號還在不在 |

### SDRAM 配置（X2、X3）

SDRAM 是 64 MB、16-bit 資料寬度：4 個 bank × 8,192 row × 1,024 column。

- 只放唯讀的大資料：影格和權重。
- CPU 用一般的 load 指令讀，讀的時候停下來等，不做 cache。程式碼、stack、heap 不放 SDRAM，所以平常執行不用等。
- CPU 的一次 load 讀兩格 16 位元，合成 32 位元（提案）。哪一格是高 16 位元由組員 3 決定，壓縮工具和播放程式照同一個約定。位址範圍見「記憶體配置」。
- 開機時怎麼把資料放進 SDRAM 還沒定：UART（從 GPIO 接 USB 轉 UART）、JTAG，或燒進晶片內的 flash。10M50 的使用者 flash 大小要查 datasheet。

## 分工

每個人都有自己寫的 Verilog，也有自己的程式。

| 人 | Verilog | 軟體 | 對應功能 | Q&A 準備範圍 |
| --- | --- | --- | --- | --- |
| 組員 1：[Brian Duan](https://github.com/iceice666) | CPU 核心：FSM、解碼器、ALU、TOS cache、trap、`status`、中斷進入；頂層整合 | Lisp compiler、assembler、SLM32 模擬器、OS 核心（N5：開機、trap 和中斷的進出；X1：排程器、GC） | N1、N5、X1、X3 | 堆疊機和多週期 FSM、TOS cache、trap 和中斷怎麼進出、加法器為什麼不共用、task 切換保存什麼 |
| 組員 2（姓名） | 顯示：`vga_timing`、8 張 ping-pong frame buffer 和交換、4×4 放大、調色盤 | 彩虹貓、TinyLM | N2、N4、X3 | VGA 時序、為什麼一定要 frame buffer 和 ping-pong、交換的時機、座標放大、調色盤索引 |
| 組員 3（姓名） | 主記憶體、`clk_gen`、reset 產生（提案）；SDRAM：Intel SDRAM IP 整合、CPU 讀取 SDRAM 的路徑 | Bad Apple 壓縮工具和播放程式 | N1 的記憶體和時脈、X2 | M9K 是怎麼推斷出來的、為什麼資料晚一拍、PLL 和 `locked`、reset 為什麼要同步；SDRAM 的讀取流程、CPU 為什麼要停下來等、不做 cache 的代價、影片怎麼壓縮 |
| 組員 4：[vcbdj](https://github.com/kevinde4u5wshrs) | 匯流排解碼器（提案）；I/O 周邊：SW 和 KEY 的兩級同步、HEX 和 LED 暫存器、和畫面有關的三個暫存器、vblank 待處理位元 | OS 的 I/O 程式：讀按鈕、七段的二進位轉十進位、切換顯示的 task | N3、N5、X1 | 為什麼要兩級同步、記憶體配置為什麼這樣排、匯流排的節奏、待處理位元怎麼設和清、軟體的邊緣偵測、二進位轉 BCD |

組員 3 原本的硬體和程式都在延伸功能，只做完核心時他沒有可以 demo 和被問的硬體。提案是把主記憶體、`clk_gen`、reset 產生從組員 1 交給組員 3：他在核心功能裡有自己的硬體，組員 1 的工作也少一點，之後接 SDRAM 時 PLL 本來就要一起調。代價是這三個模組都小，Q&A 能講的深度有限。沒選的做法是把 SDRAM 升成核心功能；SDRAM 上板是風險最高的一塊，卡住的話核心就不算完成。

分工規則：

- Verilog 和 testbench 由負責的人自己寫。
- 每人在自己的 branch 開發、自己 commit，用 pull request 合併，由另一位組員看過。commit 紀錄就是「程式是自己寫的」的證據。
- Q&A 也會問系統架構，每個人都要能講方塊圖和自己模組的上下游。
- 報告和簡報中「各模組設計」由負責人自己寫。

## 驗證計畫

每個模組先在電腦上模擬通過才上板。模擬用 Icarus Verilog + GTKWave，合成用 Quartus Prime Lite。Quartus 不支援 macOS，Icarus 在 macOS 和 Linux 都能跑，全組用 `flake.nix` 鎖定同一個版本；目錄和指令見 [project-structure.md](project-structure.md)。

下表是草稿，依功能清單的驗收條件和 SLM32 v0.2.4 的要求整理，由各負責人補齊。

| 模組 | testbench 做什麼 | 通過條件 | 負責 |
| --- | --- | --- | --- |
| `vga_timing` | 跑 2 張畫面，計算 hsync 週期、vsync 行數、active 區域、vblank 脈波 | 每行 800 個時脈、每張 525 行、active 剛好 640×480；每張畫面剛好一個 vblank 脈波 | 組員 2 |
| `frame_buffer`、`palette` | 從寫入端寫一張已知的圖，再照 VGA 的順序讀出來，寫成 `.ppm` 圖檔；換不同的「目前 task」和「顯示中的 task」重複 | 圖和預期一樣；寫入只進目前 task 的背面；「請交換」之後要等到 vblank 脈波才看得到新畫面，記號同時清掉 | 組員 2 |
| `cpu`：指令 | 跑指令測試程式，每條有實作的指令都測 | stack 和暫存器的結果和預期一樣；沒實作的指令觸發 UNIMPL | 組員 1 |
| `cpu`：匯流排 | 讀取時把「等一下」拉住不同的拍數 | CPU 停在原地，放掉後拿到正確的資料；結果和不用等的時候一樣 | 組員 1 |
| `cpu`：trap | 故意造成各種錯誤（型別錯誤、overflow、heap 滿）；在 trap 裡再出一次錯 | `CAUSE`、`EPC`、進入點正確；出錯的指令沒有留下任何效果；巢狀錯誤會 HALT | 組員 1 |
| `cpu`：中斷 | 在不同的時間點拉起「vblank 待處理」，包括 IE = 0 和 `in_trap = 1` 的時候 | 只在三個條件都成立時進入；`EPC` 指向下一條指令；被中斷的指令沒有只做一半；在 trap 裡時先等，`iret` 後才進入 | 組員 1 |
| `cpu`：`wrreg sp` | 用 `wrreg sp` 在兩個 stack 之間來回切換 | 切換前後兩邊的 stack 頂端都正確 | 組員 1 |
| `main_ram` | 載入一份 `.hex`，讀出初始內容；寫入後再讀回 | 內容和 `.hex` 一樣；讀回資料晚一拍；合成報告顯示用的是 M9K | 組員 3（提案） |
| `reset_gen` | 在不同的時間點按下和放開 `KEY0`、拉高 `locked` | `locked` 拉高之前一直是 reset；reset 的放開和時脈對齊 | 組員 3（提案） |
| `io_periph` | 模擬按住按鈕多個時脈；讀寫每個暫存器；送 vblank 脈波，再送「已接受」；兩個同一拍送 | 讀到同步後的值；HEX、LED 輸出等於寫入的值；待處理位元收到脈波後保持，收到「已接受」才清掉；同一拍來時位元留著 | 組員 4 |
| `bus_decoder` | 對每一區的位址讀和寫；讀 SDRAM 區時把「等一下」拉住幾拍 | 請求只送到對的對象；讀回資料來自上一拍選到的對象；「等一下」只在讀 SDRAM 時傳給 CPU | 組員 4 |
| SDRAM IP 整合、`sdram_bridge`（X2） | 接 Platform Designer 產生的 SDRAM 模擬模型，放入已知資料後讀回 | 資料一致；「等一下」拉著的時候 CPU 停住，放掉之後繼續 | 組員 3 |
| 頂層 | 在模擬裡跑 OS v1 和彩虹貓幾張畫面，把 VGA 輸出寫成 `.ppm` | 畫面和預期一樣 | 組員 1 |

`.ppm` 輸出這類全組共用的 testbench 工具由誰寫，還沒定。

上板順序（草稿，每一步通過才做下一步）：

1. 顯示：VGA 時序和腳位正確，看得到 frame buffer 的內容。
2. CPU + I/O：指令測試程式在板子上跑，結果顯示在七段或 LED。
3. 彩虹貓程式，先不開中斷直接跑。
4. OS v1：開中斷，彩虹貓改成由 OS 啟動。到這裡核心 N1–N5 完成。
5. 多工（X1）。
6. SDRAM 自我測試，然後 Bad Apple（X2）。播放程式用 Lisp 寫，這是第一支上板的 Lisp 程式（提案）。
7. TinyLM（X3）。

上板除錯用 Quartus 的 Signal Tap 看內部訊號。

## Bonus 計畫

下表是提案（2026-12-08），待全組同意。舊版的三個項目（SDRAM frame buffer、4-bit 調色盤索引、寫入管線化）跟著舊設計一起拿掉了。

課程的規定沒有變：

- 三項 bonus 是進階 I/O 整合（5%）、降低資源（最多 10%）、效能提升（最多 10%），加起來上限 20%。
- 降低資源和效能提升要有改善前（v1）和改善後（v2）兩個版本（和 OS v1 無關，只是名字撞到），兩個都要有 commit、打 tag，留 fitter report、timing report 和實測數據。
- 報告附兩個版本的關鍵 RTL，說明改了什麼、為什麼會比較好。
- v1 必須是合理的寫法，是否算數由助教判斷。

| 項目 | 上限 | 目前的想法 | 狀態 |
| --- | --- | --- | --- |
| 進階 I/O 整合 | 5% | X2：Bad Apple 從 SDRAM 讀影格，再由 CPU 畫到 VGA | 這樣算不算「VGA 和 SDRAM 有實質互動」要問助教 |
| 降低資源 | 10% | 不排專門的工作，只訂一條規則：任何人要把自己的模組改小之前，先 commit、打 tag、留 fitter report。核心完成後看 fitter report 哪個模組最大、開發過程有沒有自然出現「先寫直覺的版本、後來改小」的例子，有就拿來報 | 提案。可能最後沒有東西可以報 |
| 效能提升 | 10% | 把一條軟體模擬的指令改成硬體做。v1 是 12/22 的核心版本（min profile）：那條指令（例如 `fxmul`）觸發 UNIMPL，由軟體模擬。v2 在 CPU 裡把它做出來。兩版跑同一份 binary，量同一支程式的速度 | 提案。哪一條指令、用哪支程式量還沒定；彩虹貓不太用乘法，要另外有一支大量用到那條指令的程式 |

各項的理由：

- **效能提升**：SLM32 本來就設計成 min 和完整 profile 跑同一份程式，v1 是規格裡本來就有的 profile，比較不會被判定成不合理的寫法（最後仍由助教判斷），程式也不用改；只動 CPU，不動任何介面。沒選的做法：一次寫 1 個像素改成 8 個（frame buffer 和彩虹貓程式都要寫兩次，兩版位址排法不同）；CPU 改成 50 MHz（時序過不了就整個沒有）。
- **降低資源**：三項加起來上限 20%，另外兩項最多 15%，這一項實際上是補差額。現在的設計沒有現成的題目，frame buffer 和主記憶體佔的 M9K 看不出明顯能縮的地方。沒選的做法：核心完成後把 CPU 的加法器改成共用一個。要重寫 CPU 的 FSM，而且在 FPGA 上共用加法器要加的選擇器可能比省下的加法器還大，不一定會變小。

## 時程與里程碑

12/15 和 12/22 是提案，待全組同意；其他是確定的日期。

| 日期 | 事項 |
| --- | --- |
| 12/8 | 提案（已完成），之後改版 |
| 12/15（二） | 檢查點（提案）：CPU 做完第一批指令（見下）；assembler 能產生 `.hex` |
| 12/22（二） | 核心完成（提案）：每個模組通過自己的 testbench（2026-12-12 從 12/15 移過來）；CPU 補完第二批指令，min profile 全部做完；模組接起來，OS v1 和彩虹貓上板；Lisp compiler 能用，編出來的程式在模擬器上跑得對。效能提升 bonus 的 v1 打 tag |
| 12/22 之後 | 延伸功能 X1 → X2 → X3、報告、簡報、排練。細分的日期還沒排 |
| 12/25、1/1 | 放假 |
| 1/5（二） | 期末報告與 demo |

做的順序照分層承諾：核心 N1–N5 → X1 → X2 → X3。第一階段的終點是「彩虹貓在 OS v1 上、在 VGA 上動起來」。進度落後時不往下一層做，停在已經完成的那一層，把它修穩。

核心訂在 12/22 而不是 12/29，是因為整合通常比預期久：訂 12/22 晚一週還有救，訂 12/29 晚一週就是 demo 當天核心還沒好；而且延伸功能才是回應助教意見的部分，要留時間給它。代價是 CPU 的 FSM 和 assembler 要在一週內寫完。

「每個模組通過自己的 testbench」原本在 12/15 的檢查點，Brian 在 2026-12-12 把它移到 12/22，12/15 只剩 CPU 的第一批指令和 assembler。代價：模組通過自己的 testbench 和接起來上板落在同一天。「驗證計畫」的上板順序假設每個模組先各自通過 testbench 再接起來，所以 12/22 前要在同一週裡先過 testbench、再整合上板；testbench 晚過的模組會直接擠到整合。各模組要在 12/22 前哪一天先過 testbench，還沒定。

CPU 的指令分兩批做（提案，2026-12-09）：

- **第一批，12/15 前**：組合語言程式用得到的全部。包括 stack 和常數、raw 和 FIXNUM 的算術、tag 的操作、跳躍、`call` 和 `ret`、讀寫記憶體、frame 和全域變數、系統暫存器、trap 和中斷。彩虹貓只需要這一批。
- **第二批，12/22 前**：只有 Lisp 程式會用的 18 條。配置和讀寫 heap 的 `cons`、`car`、`cdr`、`rplaca`、`rplacd`、`alloc`、`allocv`、`objref`、`objset`、`objlen`、`objtype`；closure 和環境的 `makeenv`、`makeclosure`、`closureenv`、`closurecode`、`ldenv`、`stenv`、`callc`。

第二批做好之前，這些指令觸發 UNIMPL。規格檔 v0.2.4 規定沒實作的 opcode 一律 UNIMPL，所以分批不用多寫任何硬體。分批的理由：第二批是 FSM 裡步驟最多的指令（要比 heap 上限、要讀 header、出錯時不能留下任何效果），但彩虹貓用不到；先做第一批，寫程式的人和整合就不用等它們。N1 的驗收條件不變，12/22 還是 min profile 全部做完。代價是 12/15 到 12/22 這一週同時有第二批指令和整合上板兩件事，第二批落後時會擠到彩虹貓上板。

CPU 完成之前，寫程式的人用電腦上的 SLM32 模擬器開發和測試（2026-12-11 全組接受，見「工具」）。

還要回答的事：

- assembler 和 SLM32 模擬器哪一天要能用。寫程式的人在等這兩個，越早越好。
- 助教什麼時候能確認新的功能清單？

## 風險與備案

最大的風險是範圍：離 1/5 不到一個月，要做 CPU、OS、三個程式和工具鏈。所以用分層承諾，核心只放一定做得到的。

| 風險 | 影響 | 備案 |
| --- | --- | --- |
| 範圍太大，1/5 前做不完 | 延伸功能沒做完 | 分層承諾：核心 N1–N5 不靠 SDRAM、不靠 Lisp compiler；延伸依順序做，做不完就停在上一層 |
| 中斷或 OS v1 上板出問題（提案，2026-12-09） | 12/22 核心不完整 | 彩虹貓等交換時自己讀記號，不靠中斷（[interfaces.md](interfaces.md) 的 P6）：不開中斷直接跑彩虹貓，N4 還在，只少了 N5。上板順序也是先跑裸機的彩虹貓，再加 OS v1 |
| 助教不接受新的功能清單 | 要再改一次 | 盡快拿這份 spec 問助教；核准前先做新舊設計都用得到的部分（`vga_timing`） |
| CPU 進度落後，全組被卡住 | 其他人的程式沒有地方跑 | 寫程式的人用 SLM32 模擬器開發，只等 assembler，不等 CPU；各模組自己的 testbench 不用等 CPU，12/22 前各自完成；核心訂在 12/22，晚一週還有緩衝（都是提案） |
| assembler、模擬器、Lisp compiler 和 OS v1 都由組員 1 手寫，來不及 | assembler 晚了，12/15 沒有程式能組譯；模擬器晚了，寫程式的人要等 CPU；compiler 晚了見下一列 | 測試可以用 AI 寫，負責人的時間留給程式本身。assembler 和模擬器來不及時沒有備案，要全組討論 |
| Lisp compiler 來不及，或編出錯的程式 | 12/22 之後所有人的新程式都被卡住 | compiler 先用測試程式在模擬器上驗證；它輸出的是組合語言，被卡住的那支程式可以先改用手寫的組合語言（提案） |
| 模擬器和 CPU 的行為不一樣 | 程式在模擬器上對，上板卻錯 | 以 SLM32 的規格檔為準；同一支指令測試程式兩邊都跑，結果不同就查 |
| 每個 task 分到的 CPU 時間太少 | 動畫的 fps 很低 | 一次寫 8 個像素（提案），整張重畫只要 2,400 次寫入。實際的 fps 要等 CPU 每條指令幾拍確定後才能估 |
| GC 執行超過一張畫面 | 畫面停住一下 | 接受這個代價；每個 task 只掃自己的 heap，時間比較短 |
| `wrreg sp` 時 TOS cache 沒處理好 | 切換 task 後 stack 頂端錯誤，很難從畫面看出原因 | testbench 專門測切換前後的 stack 頂端 |
| `DRAM_CLK` 相位調不好 | X2、X3 做不出來 | 參考 Terasic 範例的設定再上板實測；SDRAM 只在延伸，核心不受影響 |
| 開機時資料放不進 SDRAM | X2、X3 做不出來 | 還沒定，見「SDRAM 配置」 |
| 螢幕不接受 25.000 MHz | 畫面不顯示 | PLL 調到接近 25.175 MHz；demo 前在教室的螢幕先測 |
| 跨時脈域沒處理好 | 偶發雜點或畫面錯亂 | 核心功能只有一個時脈（提案），除了 SW、KEY、reset 的同步以外沒有跨時脈域。X2 的 SDRAM 如果用別的時脈，只在 `sdram_bridge` 裡處理 |
| 被懷疑程式是 AI 產生 | 個人或全組扣分 | Verilog 和 testbench 由組員自己寫（AI 只照文件抄模組宣告，分開 commit）；持續小量 commit；報告註明用過的 AI 工具與用途（包括這份 spec） |
| 組員答不出別人模組的問題 | Q&A 個人分數 | demo 前互相講解自己的模組，每人都能講方塊圖 |

## 待確認事項

要問助教的事：

- [ ] 提案時說的「不是您想的那樣子」，是指專題太簡單，還是別的地方？
- [ ] 提案時提到的「PINK」是指 ping-pong buffer 嗎？如果不是，是什麼？
- [ ] 這份新的功能清單（核心 N1–N5、延伸 X1–X3）可以嗎？
- [ ] 分層承諾的做法可以嗎？只做到核心時，評分怎麼算？
- [ ] Bonus 的「進階 I/O 整合」：Bad Apple 從 SDRAM 讀影格，再由 CPU 畫到畫面上，這樣算 VGA 和 SDRAM 有實質互動嗎？
- [ ] 書面報告的繳交日期

Brian 的提案，要全組同意（每一題的理由見 [interfaces.md](interfaces.md) 的「提案」）：

- [ ] 核心功能只有一個 25 MHz 的時脈
- [x] 匯流排的節奏和「等一下」線（2026-12-12 由組員 1 定案）
- [ ] 記憶體配置和 I/O 暫存器的位址
- [ ] 一次寫入 8 個像素，一行接一行緊密排列
- [ ] 交換在 vblank 生效，程式自己讀記號
- [ ] 程式讀寫的暫存器都放在 `io_periph`
- [ ] `bus_decoder` 由組員 4 做
- [ ] reset 是第 0 號進入點；`TVEC` = 0；`SP` 的 reset 值
- [ ] SLM32 規格檔 v0.2.4 補的七點（見「SLM32 為這個專題補的部分」）：`SP` 指下一個空格；`FP` = 0 代表沒有 frame；`ldarg`、`starg` 每次讀 `argc`；不認得的 opcode 一律 UNIMPL；其他沒寫到的錯誤情況；`ldenv` 這類只檢查 tag；位元組順序是小端
- [ ] stack 滿了硬體不擋，OS 放哨兵
- [ ] `KEY0` 是硬體 reset
- [ ] `in`、`out` 當成 UNIMPL
- [ ] 每個七段一個暫存器
- [x] 一組固定的 16 色調色盤：用模擬器的色表，見 [emulator.md](emulator.md) 的「畫面」（2026-12-11 全組接受）
- [ ] vblank 脈波和「已接受中斷」同一拍來時，待處理位元留著
- [ ] SDRAM 一次 load 讀 32 位元
- [x] CPU 多一條「已停機」的線到 `io_periph`，點亮一顆固定的 LED（[interfaces.md](interfaces.md) 的 Q13，2026-12-12 由組員 1 定案）

專案層面的提案，也要全組同意（理由寫在各節）：

- [ ] 主記憶體、`clk_gen`、reset 產生交給組員 3（見「分工」）
- [ ] 12/15 檢查點（CPU 第一批指令、assembler）、12/22 完成核心（各模組通過自己的 testbench 也在這天，2026-12-12 從 12/15 移過來）；CPU 的指令分兩批，12/15 第一批、12/22 第二批（見「時程與里程碑」）
- [x] 寫一個電腦上跑的 SLM32 模擬器，由組員 1 負責，當作 CPU 的行為對照；和規格檔不一致時以規格檔為準（見「工具」，2026-12-11 全組同意）
- [ ] 12/22 之後所有人新寫的程式都用 Lisp；彩虹貓和在 trap 裡執行的程式用組合語言；Lisp compiler 12/22 前要能用（見「功能清單」下面的說明）
- [ ] Lisp compiler 的設計（見 [lispc/README.md](lispc/README.md)）：先建 AST 再跑 pass，最佳化不改變 trap 行為，用 Rust 寫
- [ ] assembler 的設計（見 [assembler.md](assembler.md)）：用 Rust 寫，預設開發環境加 Rust；GIF 工具改成輸出組合語言檔；label 用程式的名字當前綴；SLM32 規格檔 v0.2.3 把 `pushi` 改標 `S16`
- [x] 模擬器已經實作的設計（見 [emulator.md](emulator.md)，2026-12-11 全組接受）：`[opt]` 的指令預設由模擬器自己做，另有開關；vblank 用指令數換算；畫面只存圖檔；比硬體嚴格的檢查；`out` 當除錯輸出；用 Rust 寫
- [ ] 模擬器還沒實作的設計（見 [emulator.md](emulator.md)）：編碼從規格檔讀；設定檔；開關和按鈕用腳本檔；assembler 多輸出一份對照表；SDRAM 的內容從檔案讀
- [ ] 核心加入 OS v1（N5）：只有一個 task，開機、vblank 中斷時讀按鈕和更新七段、出錯時顯示 `CAUSE`，UNIMPL 也當成錯誤，模擬指令的 handler 12/22 之後再寫；組員 4 在中斷裡執行的 I/O 程式從 X1 提早到 12/22 前（見「功能清單」和「OS」）
- [ ] 效能提升的 bonus：把一條軟體模擬的指令改成硬體做
- [ ] 降低資源的 bonus：不排專門的工作，只訂「改小之前先打 tag、留報告」的規則

全組要決定的事：

- [ ] 組員姓名與角色對應（組員 2–4）：組員 4 是 vcbdj（2026-12-10 口頭認領）；組員 2、3 還沒有人認領
- [ ] 速度預算：4 個 task 共用 CPU，每個 task 能有幾 fps
- [ ] 開機時怎麼把資料放進 SDRAM
- [ ] SDRAM 用什麼時脈
- [ ] Bad Apple 的解析度、fps 和壓縮方式
- [ ] TinyLM 的模型大小；要不要用 MAX 10 內建的硬體乘法器
- [ ] assembler 和模擬器哪一天要能用
- [ ] 效能提升的 bonus 用哪一條指令、用哪支程式量
- [ ] OS v1 裡，trap 的進出（組員 1）和中斷裡的 I/O 程式（組員 4）怎麼接：怎麼呼叫、各自能用哪些 stack 和暫存器；出錯時顯示 `CAUSE` 的程式歸誰寫
- [ ] OS v1 裡，七段和 LED 哪些給 OS、哪些給彩虹貓
- [ ] UNIMPL 的 handler 哪一天要能用
- [ ] 12/22 之後延伸功能、報告、簡報的日期
- [ ] 介面上還沒定的細節，列在 [interfaces.md](interfaces.md) 的「還沒定的事」

已經確定的事：

- [x] CPU 用自己的 SLM32，min profile；Verilog 手寫
- [x] 程式碼、stack、heap 放 M9K；SDRAM 只放唯讀的大資料
- [x] SDRAM 控制器：用 Intel SDRAM Controller IP
- [x] 模擬工具：Icarus Verilog（macOS、Linux 都能跑），合成用 Quartus Prime Lite
- [x] 期末報告與 demo：1/5（二）
- [x] demo 用的螢幕和線材：教室提供；螢幕不能借回家，線材可以
- [x] repo 已加助教為 collaborator
- [x] AI 使用（2026-12-09 寫進 [ai-policy.md](ai-policy.md)）：assembler、模擬器、Lisp compiler 和 OS 本體（OS 核心和 OS 的 I/O 程式）自己寫；它們的測試、測試用的組合語言程式、Bad Apple 壓縮工具可以用 AI 寫；OS 以外、在 SLM32 上跑的程式不限制；Verilog 和 testbench 照舊自己寫。2026-12-12 加：照文件寫 Verilog 的模組宣告可以用 AI（ai-policy.md 使用規則 10）

---

本檔 v9–v17 由 Claude 依 2026-12-08、12-09 與 Brian Duan 的討論整理。
