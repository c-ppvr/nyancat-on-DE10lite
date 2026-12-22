# AI 使用政策

> 本檔是 AI 使用政策的正式版本，內容以 repo 為準。最早匯出自[原文件](https://claude.ai/artifact/DV2JxJEBGfeahHRjarKbXk)的「AI 使用政策」分頁（2026-12-05），之後的修改都在 repo 進行。專題規格見 [spec.md](spec.md)。

助教補充說明：整個期末專題都可以用 AI agent，程式碼、文件、簡報都可以。但 Q&A 會假設每個人對自己的子模組非常了解，從架構設計到 RTL 實作的取捨都可能被問，講不出合理的理由分數會非常低。所以本組訂得比課程嚴格：Verilog 仍由組員自己寫（只有照文件抄出模組宣告可以用 AI，2026-12-12 加）；testbench 原本也自己寫，2026-12-15 起改用 tbgen 產生，AI 可以填它的規格檔（見使用規則 12）；assembler、模擬器、Lisp compiler 和 OS 本體也由負責人自己寫；AI 用在文件、簡報、行政工作、這些軟體的測試、轉檔工具，和 OS 以外的程式；這四個軟體裡不改行為的機械性改動也可以交給 AI，核心邏輯不行。用過 AI 都要在報告註明工具與用途。

## 哪些可以、哪些不行

判斷標準只有一條：**Verilog 和 testbench 由負責的組員自己寫，而且要講得出每個設計取捨的理由。** 2026-12-09 起，同一條標準也用在四個軟體上：assembler、SLM32 模擬器、Lisp compiler 和 OS 本體，由負責人自己寫；用來檢查它們的測試可以用 AI 寫。OS 以外、在 SLM32 上跑的程式不限制。同一天稍晚放寬：這四個軟體裡的機械性改動可以用 AI 做，負責人自己寫的只剩核心邏輯，兩者的界線見下表和使用規則 9。2026-12-12 再放寬一小塊：spec 和 interfaces.md 已經定好的介面，可以用 AI 照抄成 Verilog 的模組宣告；模組裡面的內容和 testbench 照舊自己寫，見使用規則 10。2026-12-13 再加一小塊：Verilog testbench 讀的測資檔（一行一筆輸入和預期輸出）可以用 AI 產生；testbench 本身照舊自己寫，見使用規則 11。2026-12-15 改了 testbench 的規定：testbench 改用 tbgen 產生，AI 可以填 tbgen 的規格檔、產生 testbench；只有 tbgen 做不到的特殊 testbench 照舊由負責人自己寫，見使用規則 12。下表沒有列到的用途，動手前先問。下表的「禁止」是本組自訂的規則，不是課程規定。

| 等級 | 用途 | 說明 |
| --- | --- | --- |
| 允許 | 查資料 | Verilog 語法、DE10-Lite 腳位、VGA 時序、SDRAM datasheet 的意思、Quartus 操作 |
| 允許 | 除錯 | 貼錯誤訊息、warning、模擬結果，問 AI 可能的原因；修正自己打，而且要能解釋 |
| 允許 | 解釋概念 | latch 怎麼產生、跨時脈域為什麼要同步、burst 怎麼運作 |
| 允許 | 規劃文件 | spec、介面規劃、方塊圖 |
| 允許 | commit message、PR 說明 | 可以用 AI 寫。commit 仍要在開發中持續提交，助教會看紀錄 |
| 允許 | 報告、簡報 | 可以用 AI 起草和潤飾。數據用實際量測的結果，內容自己要能講解 |
| 允許 | GIF 轉 .hex 腳本 | 一次性的工具，不是 RTL |
| 允許 | coding agent 寫入文件類檔案 | Codex、Claude Code 這類工具可以直接寫入 Markdown、圖、報告這類非程式碼檔案 |
| 允許 | assembler、模擬器、Lisp compiler、OS 的測試 | 測試程式和測試資料可以用 AI 寫，coding agent 可以直接寫入。負責人要讀過，講得出每個測試在測什麼（2026-12-09 加） |
| 允許 | 測試用的組合語言程式 | CPU 的指令測試程式：每條指令、每種 trap 各測一次的那些。載入程式、檢查結果的 testbench 是 Verilog，仍然禁止（2026-12-09 加） |
| 允許 | Verilog testbench 讀的測資檔 | 一行一筆輸入和預期輸出的資料檔，例如 ALU 的 `sim/golden/alu.csv`。預期輸出要從 SLM32 模擬器或規格檔來，不能從被測的 Verilog 跑出來；負責人要讀過，講得出每筆在測什麼、漏了什麼。讀檔、給輸入、比對結果的 testbench 是 Verilog，仍然禁止。coding agent 可以直接寫入 `sim/golden/`（2026-12-13 加；testbench 本身 2026-12-15 起改用 tbgen 產生，見下一列） |
| 允許 | 用 tbgen 產生 testbench | AI 可以填 tbgen 的規格檔 `sim/tb.toml`、執行 `sim/tbgen.py`、寫入產生的 `sim/tb/tb_*.v`。欄位照 DUT 的埠宣告和 [interfaces.md](interfaces.md) 抄；時序模式（`comb`、`seq`、`seq_pre`）照文件寫的模組行為選；不檢查的輸出和只印出的欄位照測資檔。文件沒寫清楚的地方 AI 不補，問負責人。產生的檔案不手改，要改就改 `sim/tb.toml` 再重新產生。負責人要讀過自己模組那一段，講得出時序模式和不檢查的輸出。tbgen 做不到的特殊 testbench 照舊由負責人自己寫（2026-12-15 加，見使用規則 12） |
| 允許 | OS 以外、在 SLM32 上跑的程式 | 彩虹貓、Bad Apple 播放程式、TinyLM，組合語言和 Lisp 都算。不限制；用了 AI，負責人要讀過，講得出程式怎麼運作（2026-12-09 加） |
| 允許 | Lisp 的 runtime（`tools/lispc/rt/`） | Lisp 程式用 `extern` 呼叫的組合語言函式，例如 `rt.make_vector`。它不屬於 OS 或 Lisp compiler 的核心程式，比照上一列「OS 以外的程式」，coding agent 可以直接寫入 `tools/lispc/rt/`。負責人要讀過，講得出它怎麼運作、為什麼 GC 安全（2026-12-21 加，見使用規則 13） |
| 允許 | Bad Apple 壓縮工具 | 把影片轉成放進 SDRAM 的資料，和 GIF 轉 .hex 腳本是同一類。負責人要讀過、測過，講得出壓縮的方法（2026-12-09 加） |
| 允許 | assembler、模擬器、Lisp compiler、OS 本體的機械性改動 | 只有兩種：不改程式行為的結構調整（拆檔、搬程式、改名、`mod`／`use`、格式化），和把 spec、指令集檔裡已經定好的表照抄成程式（例如錯誤表變成錯誤的 enum 和錯誤訊息、常數）。表沒寫清楚的地方 AI 不補，由負責人決定。coding agent 可以直接寫入（2026-12-09 加） |
| 允許 | SLM32 IDE（`tools/ide/`） | 網頁上的編輯器和除錯器，給寫組合語言的組員用。它把 assembler 和模擬器當成函式庫呼叫（`asm::assemble`、`emu::run::step`），自己不決定指令怎麼組譯、怎麼執行。coding agent 可以直接寫入 `tools/ide/`。為了讓 IDE 呼叫而改 assembler、模擬器時，仍照上一列只做機械性改動；位址對應到檔名和行號的對照表是 assembler 的核心邏輯，由負責人自己寫（2026-12-12 加） |
| 允許 | 照文件寫 Verilog 的模組宣告 | 把 [spec.md](spec.md)、[interfaces.md](interfaces.md) 裡已經寫好的介面照抄成 Verilog 的模組宣告，例如照 T1、T2、T4 寫出 `clk_gen` 的 `module` 和 `endmodule`。只寫模組名稱、埠的方向和寬度，模組裡面不寫任何東西：沒有內部訊號、`assign`、`always`、實例化。埠的名字只用文件裡已經寫出的名字（例如偽代碼裡的 `clk`、`locked`、`CLOCK_50`）或負責人給的名字；文件只有中文描述的訊號，名字由負責人取。標 `[?]` 或「還沒定」的埠不寫。coding agent 可以在 `rtl/` 建立只有宣告的新檔案；負責人開始寫內容之後，那個檔案由負責人自己改。宣告自己一個 commit，commit message 寫明是 AI 照文件寫的（2026-12-12 加） |
| 禁止 | 產生或改寫 Verilog | 所有 `.v`、`.sv`，包括平台模組、範本、圖層、FSM。唯一的例外是上面「照文件寫 Verilog 的模組宣告」，只到宣告為止 |
| 禁止 | 手寫 testbench | testbench 屬於繳交的原始碼。tbgen 做不到、要手寫的 testbench 由負責人自己寫，包括 `.ppm` 輸出框架。testbench 讀的測資檔和用 tbgen 產生的 testbench 不算，見上面（2026-12-15 改） |
| 禁止 | 產生或改寫 assembler、SLM32 模擬器、Lisp compiler 的核心邏輯 | 決定程式怎麼運作的部分：解碼和執行指令、什麼時候報錯、assembler 的解析和編碼、compiler 產生指令。由負責人自己寫，AI 只解釋。測試和機械性改動不在此限，見上面「允許」（2026-12-09 加） |
| 禁止 | 產生或改寫 OS 本體的核心邏輯 | 兩塊都算。OS 核心：trap 的進出、排程器、task 切換、GC、UNIMPL 的 handler。OS 的 I/O 程式：讀按鈕、七段的二進位轉十進位、切換顯示的 task。由負責人自己寫，AI 只解釋。測試用的程式和機械性改動不在此限（2026-12-09 加） |
| 禁止 | coding agent 寫入程式碼檔案 | Codex、Claude Code 這類工具不能寫入或修改 `.v`、`.sv` 和 testbench。例外：在 `rtl/` 建立只有模組宣告的新檔案，和寫入 `sim/tb.toml`、tbgen 產生的 `sim/tb/tb_*.v`（2026-12-15 加），見上面 |
| 禁止 | 複製 AI 產生的 Verilog 或 testbench 再小改 | 改過還是 AI 產生的。tbgen 產生的 testbench 也不手改，改 `sim/tb.toml` 再重新產生（2026-12-15 加） |
| 禁止 | 產生或改寫專題模組的 Spade 程式和測試 | `playground/spade/` 比照 Verilog 和 testbench。AI 寫的 Spade 再手動翻成 Verilog，等於 AI 產生的 Verilog |

## 使用規則

1. **除錯時**：把錯誤訊息、warning 或模擬結果貼給 AI，問「可能是什麼原因」。看懂原因後自己改，不要直接貼 AI 給的程式碼。
2. **coding agent**：可以讀程式、解釋錯誤，也可以寫入文件類檔案、測試、轉檔工具、SLM32 IDE（`tools/ide/`，2026-12-12 加）、Lisp 的 runtime（`tools/lispc/rt/`，2026-12-21 加，見規則 13）、testbench 讀的測資檔（2026-12-13 加）、tbgen 的規格檔 `sim/tb.toml` 和它產生的 testbench（2026-12-15 加），和四個軟體裡的機械性改動；不能讓它寫入或修改其他的 .v、.sv 和 testbench（例外只有照文件建立只有模組宣告的新檔案，見規則 10，和用 tbgen 產生 testbench，見規則 12），也不能寫 assembler、模擬器、Lisp compiler 和 OS 本體的核心邏輯。
3. **平台的範本與 testbench 框架**：由平台負責人自己寫。組員照範本寫自己的模組，範本本身也是人寫的。2026-12-15 起 testbench 的框架是 tbgen，它不是全部由人寫的，見規則 12。
4. **看不懂就不要用**：Q&A 會問到你交出去的每一行，AI 的解釋你講不出來，就等於沒學會。
5. **記錄 AI 產生的內容**：AI 寫出來、進了 repo 或要交出去的東西才在 [ai-usage-log.md](ai-usage-log.md) 的紀錄表加一列，例如文件、圖、簡報、報告、測試、工具、程式，包括機械性改動。查資料、解釋概念、除錯時說明原因、看程式指出問題不用逐次記，commit message 和 PR 說明也不用。報告的「AI 使用說明」從紀錄表整理，再用一句話概括沒有逐次記的用途，例如「用 Claude Code 查資料、解釋概念、協助除錯（只說明原因，修正由組員自己做），並起草 commit message」。（2026-12-09 改）
6. **Spade 草稿區**：可以先在 `playground/spade/` 用 Spade 驗證自己的想法，再自己手寫成 Verilog。不要把編譯器產生的 `build/spade.sv` 複製進 `rtl/`；Spade 測試通過也不代表 Verilog 正確，Verilog 版本仍要有自己的 testbench。coding agent 可以設定草稿區的工具（dev shell、`swim.toml`、指令），不能寫專題模組的 Spade 和測試。
7. **助教的答覆**：整個專題都可以用 AI agent，程式碼、文件、簡報都可以（2026-12-05 記錄）。原本「先問助教」的幾列已改為允許；剩下的「禁止」是本組自訂。
8. **軟體的規則（2026-12-09）**：政策表原本沒有列 assembler、模擬器、Lisp compiler、OS 和各個程式。Brian 在 2026-12-09 加上：assembler、模擬器、Lisp compiler 和 OS 本體自己寫；它們的測試、測試用的組合語言程式、Bad Apple 壓縮工具可以用 AI 寫；OS 以外的程式不限制。OS 本體包含 OS 核心和 OS 的 I/O 程式。它取代 spec v11 的提案「電腦上跑的工具可以用 AI 寫」。理由和代價見 [spec.md](spec.md) 的「哪些軟體可以用 AI 寫」。
9. **機械性改動和核心邏輯（2026-12-09）**：Brian 在同一天稍晚放寬規則 8：四個軟體裡的機械性改動可以用 AI 做，只有核心邏輯自己寫。這條只用在四個軟體，Verilog、testbench 和 Spade 照舊完全不用 AI（testbench 在 2026-12-15 改了，見規則 12）。判斷方法：改動前後程式的行為一樣，或內容是照抄 spec、指令集檔裡已經定好的表，就是機械性改動；要做任何決定的就是核心邏輯。以錯誤表為例，把表抄成 enum 和錯誤訊息是機械性改動；哪一條指令在什麼情況回傳哪一個錯誤是核心邏輯。機械性改動和負責人自己的改動分開 commit，commit message 寫明是 AI 做的機械性改動，助教看 commit 紀錄時分得出來。
10. **照文件寫模組宣告（2026-12-12）**：Brian 在 2026-12-12 放寬「Verilog 由負責人自己寫」的一小塊：[spec.md](spec.md)、[interfaces.md](interfaces.md) 已經定好的介面，可以用 AI 照抄成 Verilog 的模組宣告。道理和規則 9 的照抄表一樣：埠的方向和寬度在文件裡已經決定好了，抄成 Verilog 不需要做設計決定。界線：只到 `module` 的宣告和 `endmodule`；模組怎麼運作（內部訊號、FSM、時序）和 testbench 照舊由負責人自己寫，Spade 也不變。文件沒寫清楚的地方（標 `[?]` 或「還沒定」的埠、只有中文描述的訊號名字）AI 不補，由負責人決定。負責人開始寫內容之後，那個檔案由負責人自己改，包括介面之後改了要跟著改的埠。代價是 `rtl/` 裡有幾行不是負責人打的，所以宣告分開 commit、在紀錄表記一列；Q&A 問到埠為什麼這樣定，負責人一樣要能講。
11. **testbench 讀的測資檔（2026-12-13）**：Brian 在 2026-12-13 加上：Verilog testbench 讀進去的測資檔可以用 AI 產生，例如 ALU 的 `sim/golden/alu.csv`（一行一筆 opcode、輸入和預期的輸出、trap、cause）。道理和「測試用的組合語言程式」一樣：它是 testbench 讀進去的資料，不是交出去的設計；預期答案本來就是照規格檔算的，沒有設計決定。界線：testbench 怎麼讀檔、怎麼給輸入、怎麼判斷對錯是 Verilog，由負責人自己寫；寫成 `check(...)` 這類 testbench 程式碼的測資也算 testbench，不能用 AI 寫。預期答案要從 SLM32 模擬器或規格檔來，不能拿被測的 Verilog 跑出來的結果當答案，否則 Verilog 錯了答案也跟著錯。代價：答案錯了，testbench 會讓錯的電路通過，所以負責人要讀過測資，AI 產生時也要照規格檔手算核對；測資檔分開 commit、在紀錄表記一列。（2026-12-15 起 testbench 本身改用 tbgen 產生，見規則 12。）
12. **用 tbgen 產生 testbench（2026-12-15）**：Brian 在 2026-12-15 加上：testbench 改成用 `sim/tbgen.py` 產生，不再手寫，除非有 tbgen 做不到的特殊需求。`tbgen.py` 讀規格檔 `sim/tb.toml`，每個 testbench 一段，寫被測的模組、時序模式（`comb` 純組合、`seq` 檢查正緣存進去的結果、`seq_pre` 檢查正緣之前的輸出）和 CSV 的欄位，產生 `sim/tb/tb_<模組>.v`；產生的 testbench 讀規則 11 的測資檔，一列一列給輸入、比對輸出。`tbgen.py` 的初版是 Brian 寫的，之後交給 Claude 重構，產生的 testbench 照 Brian 之前手寫的 `sim/tb/tb_*.v` 的格式。所以從這條開始，testbench 是 AI 參與產生的程式碼，這推翻了本政策原本「testbench 由組員自己寫」的規定。分工：
    - AI 可以填 `sim/tb.toml`、執行 tbgen、把產生的 `sim/tb/tb_*.v` 寫進 repo。欄位照 DUT 的埠宣告和 [interfaces.md](interfaces.md) 抄；時序模式照 cpu-internals.md 這類文件寫的模組行為選；哪些輸出不檢查、哪些是只印出的 info 欄位，照測資檔。文件沒寫清楚的地方 AI 不補，問負責人。
    - 負責人要讀過自己模組那一段，講得出為什麼用這個時序模式、為什麼這些輸出不檢查。
    - 產生的 `tb_*.v` 不手改，要改就改 `sim/tb.toml` 再重新產生。
    - 改 tbgen 產生的 Verilog 的樣子（什麼時候給輸入、什麼時候檢查、x 怎麼比對、錯誤怎麼印），等於改所有 testbench，由 Brian 決定，而且要能解釋產生出來的每一行。改 `tbgen.py` 的其他部分，先問 Brian。
    - tbgen 做不到的特殊需求，例如 `.ppm` 輸出框架，testbench 照舊由負責人自己手寫，AI 不寫。

    代價：Q&A 問到 testbench 時，負責人講的是 tbgen 產生的程式，所以 Brian 要講得出 tbgen 產生的每一行，每個負責人要講得出自己那段 `sim/tb.toml`。AI 填的 `sim/tb.toml` 和產生的 testbench 和負責人自己的改動分開 commit，commit message 寫明是 tbgen 產生的，並在紀錄表記一列。
13. **Lisp 的 runtime（2026-12-21）**：Brian 在 2026-12-21 定：`tools/lispc/rt/` 底下的組合語言函式（Lisp 的 runtime，例如 `rt.make_vector`）不屬於 OS 或 Lisp compiler 的核心程式，比照「OS 以外、在 SLM32 上跑的程式」，可以用 AI 寫。道理：compiler 不產生它，也不知道它存在；Lisp 程式和其他 `extern` 一樣，自己宣告、自己把它一起組譯（見 [lispc/codegen.md](lispc/codegen.md)「cons 和 vector」）。它照 Lisp 的呼叫規則寫，和其他程式寫的組合語言函式沒有差別。界線：compiler 產生指令的部分照舊是 compiler 的核心邏輯；OS 的程式（trap 的進出、排程器、task 切換、GC、UNIMPL 的 handler、系統呼叫的包裝、OS 的 I/O 程式）照舊是 OS 本體，不能因為放進 `rt/` 就改用 AI 寫。代價：rt 的函式要守 GC 的規則（例如 `allocv` 配出來的 payload 要在下一次可能觸發 GC 之前填好），寫錯時錯在所有用它的程式裡，所以負責人要讀過，講得出它怎麼運作、為什麼安全；AI 寫的 rt 分開 commit，並在紀錄表記一列。

## 為什麼這樣分（2026-12-09，2026-12-21 從 spec.md 搬來）

12/8 的版本是「電腦上跑的工具可以用 AI 寫，SLM32 上跑的程式自己寫」。現在反過來：三個工具和 OS 本體自己寫，其他程式不限制。改成現在這樣之後：

- 好處：assembler、模擬器、compiler 和 OS 本體裡都有 Q&A 可能會問的設計取捨，例如 Lisp 怎麼變成堆疊機指令、模擬器怎麼處理 trap、task 切換保存什麼。自己寫的才講得出來，commit 紀錄也是自己的。測試是用來檢查的，不是交出去的設計；讓 AI 寫測試，測得到的情況比較多。
- 代價：12/8 沒選「全部自己寫」，理由是組員 1 的工作量做不完，這個問題還在。組員 1 要手寫 CPU、assembler（12/15 要能產生 `.hex`）、模擬器、Lisp compiler（12/22 前要能用）和 OS 核心。組員 4 的 OS I/O 程式也要手寫。
- 要注意的邊界：CPU 的指令測試程式可以用 AI 寫，但它只是 testbench 讀進去的資料。testbench 怎麼載入、怎麼判斷對錯是 Verilog，由負責人自己寫；測試程式測了什麼、漏了什麼，負責人也要自己看過，因為 N1 的驗收靠它。

「Lisp 怎麼變成堆疊機指令」Q&A 可能會問，compiler 的負責人要能自己講。OS 以外的程式不限制，但 Q&A 一樣會問：彩虹貓怎麼畫、Bad Apple 怎麼解壓，負責人不管有沒有用 AI 都要能自己講。

v18 再放寬機械性改動。好處是拆檔、照抄錯誤表這種不需要判斷的工作不佔負責人的時間，負責人的時間留給核心邏輯。代價是程式碼裡有一部分不是負責人打的，所以這些改動分開 commit、在紀錄表記一列，Q&A 時講得出「這部分是 AI 搬的，邏輯是我寫的」。沒選的做法是連膠水程式（命令列參數、讀檔寫檔、輸出格式）也交給 AI；那樣省更多時間，但它和核心邏輯的界線比較模糊。

## 依路徑分（2026-12-09，2026-12-21 從 project-structure.md 搬來）

| 路徑 | 能不能用 AI 寫 |
| --- | --- |
| `rtl/`、`sim/`、`tools/*/src/`（`tools/ide/` 除外）、`sw/os/` | 不行，由負責人自己寫。例外：`rtl/` 裡照文件寫、只有模組宣告的新檔案可以用 AI 建立（2026-12-12，見使用規則 10） |
| `os/`（2026-12-21 定的 OS 資料夾，見 [os.md](os.md) 第 3h 題） | 不行，OS 本體由負責人自己寫 |
| `tools/*/tests/`、`sw/tests/`、`scripts/` | 可以，負責人要讀過、講得出在測什麼或怎麼轉 |
| `tools/lispc/rt/`（2026-12-21 加） | 可以，見使用規則 13。但放在這裡的 OS 程式不行：`handlers.asm`（trap 的進出）、`syscall.asm`（系統呼叫的包裝） |
| `tools/ide/`（整個資料夾，2026-12-12 加） | 可以。IDE 是給組員用的工具，不是四個軟體之一；它只呼叫 asm、emu 的函式庫 |
| `sw/nyan/`、`sw/tinylm/`、`sw/badapple/` | 不限制，負責人要講得出程式怎麼運作 |

## AI 使用紀錄

紀錄表在 [ai-usage-log.md](ai-usage-log.md)（2026-12-21 從本檔拆出）。
