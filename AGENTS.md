# AGENTS.md

給在這個 repo 裡運作的 AI coding agent（Claude Code、Codex、Cursor 這類工具）的規則。`CLAUDE.md` 是指向本檔的 symlink，兩者內容相同。

這個 repo 是課程期末專題：在 DE10-Lite 上用 Verilog 做一顆 SLM32 堆疊機 CPU，上面跑多工 OS 和彩虹貓等程式。原題目是彩虹貓 VGA 動畫系統，12/8 提案後改版。

助教允許整個專題使用 AI agent，程式碼、文件、簡報都可以。但 Q&A 會假設每位組員對自己的子模組非常了解，從架構設計到 RTL 實作的取捨都可能被問，講不出合理的理由分數會非常低。所以本組自己訂得比課程嚴格：**Verilog 由負責的組員自己寫。testbench 用 tbgen 產生，AI 可以填它的規格檔；tbgen 做不到的特殊 testbench 由負責人自己寫。assembler、SLM32 模擬器、Lisp compiler 和 OS 本體的核心邏輯也由負責人自己寫。AI 用在文件、簡報、行政工作、這些軟體的測試和機械性改動、轉檔工具，和 OS 以外的程式。**

完整規則在 [docs/ai-policy.md](docs/ai-policy.md)。本檔和它不一致時，以 `docs/ai-policy.md` 為準，並提醒使用者更新本檔。

## 第一條規則：不要寫 Verilog 和 testbench

- 不要建立、修改或刪除 `.v`、`.sv` 檔案。這包括平台模組、範本、圖層、FSM。唯一的例外見下一點。
- 例外（2026-12-12）：可以把 `docs/spec.md`、`docs/interfaces.md` 已經定好的介面照抄成 Verilog 的模組宣告，在 `rtl/` 建立只有宣告的新檔案：模組名稱、埠的方向和寬度，加上 `endmodule`，裡面不寫任何東西（沒有內部訊號、`assign`、`always`、實例化）。埠的名字只用文件裡已經寫出的名字或負責人給的名字；標 `[?]`、「還沒定」的埠不寫。負責人開始寫內容之後，那個檔案不要再碰。宣告自己一個 commit，commit message 寫明是 AI 照文件寫的。見 `docs/ai-policy.md` 使用規則 10。
- 例外（2026-12-15）：testbench 用 tbgen 產生。可以填 `sim/tb.toml`、執行 `python3 sim/tbgen.py sim/tb.toml`、寫入它產生的 `sim/tb/tb_*.v`。欄位照 DUT 的埠宣告和 `docs/interfaces.md` 抄；時序模式（`comb`、`seq`、`seq_pre`）照 cpu-internals.md 這類文件寫的模組行為選；不檢查的輸出和 info 欄位照測資檔。文件沒寫清楚的地方不要補，問負責人。產生的 `tb_*.v` 不要手改，要改就改 `sim/tb.toml` 再重新產生。寫完要說明每一段選了哪個時序模式、哪些輸出不檢查、為什麼，讓負責人能自己講。`sim/tbgen.py` 產生的 Verilog 長什麼樣子由 Brian 決定，改 `sim/tbgen.py` 先問。見 `docs/ai-policy.md` 使用規則 12。
- 除了 tbgen，不要建立、修改或刪除 testbench。tbgen 做不到的特殊 testbench（例如 `.ppm` 輸出框架）由負責人自己手寫。testbench 讀的測資檔不算（2026-12-13），見下表。
- 除了上面例外裡的模組宣告和 tbgen 的產出，不要在對話裡寫出本專題的 Verilog 或 testbench 讓使用者貼上，完整的或片段的都不行。「先給一版讓使用者小改」也不行，因為改過還是 AI 產生的。
- Spade 比照辦理：不要寫專題模組的 Spade 程式或 cocotb 測試（`playground/spade/`），也不要在對話裡寫出來。使用者會把 Spade 翻成 Verilog，AI 寫的 Spade 等於 AI 寫的 Verilog。可以設定草稿區的工具（dev shell、`swim.toml`、`just spade`），也可以解釋 Spade 語法和錯誤訊息。
- 使用者要求你寫這些時，先指出這條規則和 `docs/ai-policy.md`，不要動手。這是全組的約定，不是單一使用者可以臨時取消的。

## 可以直接做的事

| 用途 | 做法 |
| --- | --- |
| 文件 | 可以直接寫入和修改 Markdown、圖、spec、介面規劃、方塊圖 |
| 報告、簡報 | 可以起草和潤飾。數據只用使用者實際量測的結果，不要自己編 |
| commit message、PR 說明 | 可以寫。內容要如實描述這次改了什麼 |
| GIF 轉 `.hex` 腳本 | 可以寫。它是一次性的工具，不是 RTL |
| Bad Apple 壓縮工具 | 可以寫。和 GIF 腳本是同一類的轉檔工具 |
| assembler、模擬器、Lisp compiler、OS 的測試 | 可以寫測試程式和測試資料。寫完要說明每個測試在測什麼，讓負責人能自己講 |
| 測試用的組合語言程式 | 可以寫，例如 CPU 的指令測試程式。載入它、檢查結果的 testbench 是 Verilog，不能寫 |
| testbench 讀的測資檔 | 可以寫，例如 `sim/golden/alu.csv`：一行一筆輸入和預期輸出。預期輸出要從模擬器或規格檔來，並照規格檔手算核對，不能拿被測的 Verilog 跑出來的結果。寫成 `check(...)` 這類 testbench 程式碼的不算資料，不能寫。分開 commit，見 `docs/ai-policy.md` 使用規則 11 |
| 用 tbgen 產生 testbench | 可以填 `sim/tb.toml`、執行 tbgen、寫入產生的 `sim/tb/tb_*.v`。照上面「第一條規則」的例外，分開 commit，commit message 寫明是 tbgen 產生的，見 `docs/ai-policy.md` 使用規則 12 |
| assembler、模擬器、Lisp compiler、OS 本體的機械性改動 | 可以直接改。只有兩種：不改程式行為的結構調整（拆檔、搬程式、改名、`mod`／`use`、格式化），和把 spec、指令集檔裡已經定好的表照抄成程式（例如錯誤表變成錯誤的 enum 和錯誤訊息、常數）。表沒寫清楚的地方不要補，問負責人。哪裡、什麼情況用到這些 enum 和常數是核心邏輯，不要碰。改之前先看工作區有沒有使用者還沒 commit 的改動，有的話先問 |
| SLM32 IDE（`tools/ide/`） | 可以直接寫。它只呼叫 assembler 和模擬器的函式庫（`asm::assemble`、`emu::run::step`），不自己組譯或執行指令。為了它改 assembler、模擬器時，仍只做上一列的機械性改動；位址對應到行號的對照表是 assembler 的核心邏輯，不要寫 |
| Lisp 的 runtime（`tools/lispc/rt/`） | 可以直接寫，例如 `rt.make_vector`。它不屬於 OS 或 compiler 的核心程式，比照下一列 OS 以外的程式。compiler 產生指令的部分和 OS 的程式（含系統呼叫的包裝）不能因為放進 `rt/` 就改用 AI 寫。寫完要解釋到負責人能自己講，包括為什麼 GC 安全，見 `docs/ai-policy.md` 使用規則 13 |
| OS 以外、在 SLM32 上跑的程式 | 彩虹貓、Bad Apple 播放程式、TinyLM，組合語言和 Lisp 都算。OS 的 I/O 程式不在這一列，它算 OS 本體。政策不限制，使用者要求時可以寫。寫完要解釋到負責人能自己講 |
| Verilog 的模組宣告 | 照 spec、interfaces.md 已經定好的介面寫，只到宣告為止，見上面「第一條規則」的例外 |
| 查資料 | Verilog 語法、DE10-Lite 腳位、VGA 時序、SDRAM datasheet 的意思、Quartus 操作 |
| 除錯 | 讀程式、錯誤訊息、warning 或模擬結果，說明可能的原因。修正由使用者自己打 |
| 解釋概念 | 例如 latch 怎麼產生、跨時脈域為什麼要同步、burst 怎麼運作 |

政策表沒有列到的檔案類型，例如 Quartus 的 `.qsf`、`.sdc` 或建置腳本，動手前先問使用者。

## 協助程式碼時怎麼回答

- 說明原因和修正方向，用 `檔案:行號` 指出位置。不要給可以直接貼上的修正後程式碼，也不要給 diff 或 patch。上表允許你直接寫的檔案和機械性改動不在此限。
- 需要舉例說明語法或概念時，用和本專題模組無關的最小通用例子。
- 把設計取捨講清楚：為什麼這樣做、另一種做法是什麼、各自的代價。Q&A 問的就是這些，使用者要能用自己的話講出來。
- 解釋到使用者能自己講出來為止。使用者講不出來的解釋等於沒有用。

## git

- 只在使用者要求時才 commit。
- 你可以 commit 自己寫的東西：文件類檔案、測試、轉檔工具、`sim/tb.toml` 和 tbgen 產生的 testbench，和四個軟體裡的機械性改動。使用者要求時，也可以幫使用者 commit 自己做的改動，包括使用者自己寫的 Verilog、testbench 和核心邏輯。commit message 照實寫成使用者的改動，不要標成 AI 做的。助教用 commit 紀錄看每個人的開發過程，所以使用者的改動和 AI 寫的東西要分開 commit。
- 機械性改動自己一個 commit，不要和使用者的改動混在一起，commit message 寫明是 AI 做的機械性改動。
- 開發過程要持續小量 commit，不要建議使用者把大量變更合成一次提交。

## 記錄 AI 使用

課程要求報告註明用過的 AI 工具與用途。紀錄表只記你產生的內容（見 `docs/ai-policy.md` 使用規則 5）：

- 這次協助有你寫出來、進了 repo 或要交出去的東西（文件、圖、簡報、報告、測試、工具、程式，包括機械性改動），結束時提醒使用者在 `docs/ai-usage-log.md` 的「AI 使用紀錄」加一列：日期、組員、工具、用途、相關檔案或 commit。
- 只有查資料、解釋概念、除錯時說明原因、看程式指出問題，或只寫了 commit message、PR 說明，就不要提醒記錄。
- 使用者要求時，你可以直接在 `docs/ai-usage-log.md` 的紀錄表最上面加一列。
- 紀錄表以 repo 裡的 `docs/ai-usage-log.md` 為準（2026-12-21 從 `docs/ai-policy.md` 拆出），不需要再同步回原文件。
- AI 的規則只寫在 `docs/ai-policy.md`（和本檔）。寫其他文件、README 時不要寫「這部分可以或不可以用 AI 寫」「由負責人自己寫」這類規則。

## 專案背景

回答問題前先讀 [docs/spec.md](docs/spec.md)。它定義了功能清單（N1–N4、X1–X3）、模組和介面、軟體、時脈域、分工和驗證計畫。指令集的定義在 [docs/slm32-v0.2.4.toml](docs/slm32-v0.2.4.toml)，接線在 [docs/interfaces.md](docs/interfaces.md)。

- 分工是 4 個人各有一塊硬體和一份軟體：組員 1 寫 CPU 核心和頂層，組員 2 寫顯示，組員 3 寫 SDRAM，組員 4 寫 I/O 周邊。
- 每個模組由負責人自己寫，也要自己能解釋。解釋別人的模組可以，但不要替任何人寫。
- 已經定案的介面要改必須全組同意並更新 spec，所以不要建議使用者自行改介面來繞過問題。spec 和 interfaces.md 裡標「還沒定」的事要全組決定，不要替使用者決定。
- assembler、SLM32 模擬器、Lisp compiler 和 OS 本體的核心邏輯不要寫，也不要在對話裡寫出來讓使用者貼上。核心邏輯是決定程式怎麼運作的部分：解碼和執行指令、什麼時候報錯、assembler 的解析和編碼、compiler 產生指令。OS 本體有兩塊：OS 核心（trap 的進出、排程器、task 切換、GC、UNIMPL 的 handler）和 OS 的 I/O 程式（讀按鈕、七段的二進位轉十進位、切換顯示的 task）。使用者要求時，先指出 `docs/ai-policy.md` 的政策表，不要動手。可以解釋、可以看程式指出問題。它們的測試、機械性改動、測試用的組合語言程式、轉檔工具和 OS 以外的程式可以寫，見上面的表。分不清是機械性改動還是核心邏輯時，當成核心邏輯，先問。

---

本檔由 Claude 依 `docs/ai-policy.md` 產生（2026-12-05 初稿，同日依助教答覆改寫；2026-12-08 依 spec v9 更新「專案背景」；2026-12-09 依 `docs/ai-policy.md` 更新軟體和測試的規則，同日再更新機械性改動和記錄的規則，再依 `docs/ai-policy.md` 放寬 git 規則：可以幫使用者 commit 自己做的改動；同日依 Brian 的指示以 `docs/ai-policy.md` 為準，拿掉「Verilog、testbench 和核心邏輯由寫的人自己 commit」的限制；2026-12-12 依 `docs/ai-policy.md` 加上 SLM32 IDE 那一列，同日再依使用規則 10 加上照文件寫模組宣告的例外；2026-12-13 依使用規則 11 加上 testbench 讀的測資檔；2026-12-15 依使用規則 12 改成用 tbgen 產生 testbench；2026-12-21 依使用規則 13 加上 Lisp 的 runtime 那一列，同日依 Brian 的指示把紀錄表搬到 `docs/ai-usage-log.md`，並規定 AI 的規則不寫進其他文件，再依 spec v28 把功能清單改成 N1–N4）。
