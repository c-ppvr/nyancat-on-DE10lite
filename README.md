# SLM32 堆疊機與多工 OS（nyancat-on-DE10lite）

課程期末專題：在 Terasic DE10-Lite（MAX 10 10M50）上用 Verilog 實作一顆 32 位元的堆疊機 CPU，指令集是自己設計的 SLM32。CPU 上跑一個小 OS，用 vblank 中斷輪流執行最多 4 個程式：彩虹貓、Bad Apple、TinyLM。每個程式有自己的畫面，經 VGA 輸出，用開關切換要看哪一個。

原題目是「彩虹貓 VGA 動畫系統」，12/8 提案後改版，repo 名稱沒有改。

完整規格在 [docs/spec.md](docs/spec.md)，本檔只是入口。兩者不一致時，以 spec 為準。

## 目前進度

- 12/8 提案完成，之後整份改版。新的功能清單還沒經過助教核准。1/5（二）期末報告與 demo。
- 已有：改版後的規格、介面接線、SLM32 v0.2.4 指令集、assembler 的設計文件、模擬環境、Quartus 專案檔與腳位；SLM32 模擬器的第一版（`tools/emu/`，大致完成，2026-12-11 全組同意正式採用，當作 CPU 的行為對照）。
- 還沒有：Verilog、testbench、assembler 和程式。`rtl/`、`sim/` 目前是空的資料夾，由負責的組員自己寫。
- 提案中，待全組同意：CPU 的時脈、匯流排的節奏、記憶體配置和 I/O 暫存器的位址；主記憶體和時脈交給組員 3；12/15 檢查點、12/22 完成核心；核心加入 OS v1；SLM32 模擬器還沒實作的部分；Bonus 的做法。
- 還沒定：SDRAM 的時脈、開機時怎麼把資料放進 SDRAM、12/22 之後的日程。清單在 [spec 的待確認事項](docs/spec.md#待確認事項)。

## 功能

核心功能（N1–N5）只用 FPGA 內部記憶體，不用 SDRAM。延伸功能（X1–X3）依順序做。

| 編號 | 層級 | 功能 |
| --- | --- | --- |
| N1 | 核心 | SLM32 CPU（min profile）：多週期 FSM、TOS cache、trap |
| N2 | 核心 | 顯示：VGA 640×480 @ 60 Hz；160×120、4-bit 調色盤索引的 frame buffer，放大 4×4；ping-pong 交換 |
| N3 | 核心 | SW、KEY、HEX、LED 都對應到記憶體位址，由程式控制 |
| N4 | 核心 | 彩虹貓程式：在 OS v1 上跑，畫出會動的彩虹貓 |
| N5 | 核心 | OS v1：只有一個 task，開機後啟動彩虹貓；vblank 中斷時讀按鈕、更新七段；出錯時在七段顯示 `CAUSE` |
| X1 | 延伸 1 | 搶占式多工：在 OS v1 上加排程器，最多 4 個 task，各有自己的畫面，用 2 個開關選要看哪個 |
| X2 | 延伸 2 | Bad Apple：影格存在 SDRAM，由程式讀出來播放 |
| X3 | 延伸 3 | TinyLM：用 Lisp 寫的很小的語言模型 |

驗收條件見 [spec 的功能清單](docs/spec.md#功能清單)。

## 板子操作

開關、按鈕、七段和 LED 都由程式控制，硬體沒有寫死的功能；唯一的例外是提案把 `KEY0` 留給硬體 reset。各個程式怎麼用它們還沒定，定了以後補在這裡。

## 開發環境

模擬用 Icarus Verilog，合成和燒錄用 Quartus Prime Lite。Quartus 不支援 macOS，所以：

- 模擬：macOS 和 Linux 都可以。
- 合成、燒錄：只在 Linux（或 Windows）上做，Quartus 要在 `PATH` 裡。

模擬工具由 `flake.nix` 鎖定版本，全組用同一版。進入環境：

```bash
nix develop
```

裝了 direnv 的話，改用：

```bash
direnv allow
```

Intel Mac 不在 flake 支援範圍內，請用 Homebrew 裝 Icarus Verilog。

## 常用指令

指令都寫在 [justfile](justfile)，在 repo 根目錄執行。

| 指令 | 做什麼 |
| --- | --- |
| `just` | 列出所有指令 |
| `just sim tb_vga_timing` | 編譯並執行一個 testbench，輸出在 `sim/out/tb_vga_timing/` |
| `just sim-all` | 跑 `sim/tb/` 裡所有 testbench |
| `just lint` | 用 Icarus 檢查 `rtl/` 的語法；`just lint 1` 再加跑 Verilator |
| `just wave tb_vga_timing` | 用 GTKWave 開波形；最後加 `surfer` 改用 Surfer |
| `just build` | Quartus 完整編譯（Linux） |
| `just program` | 用 USB-Blaster 燒錄（Linux） |
| `just clean`、`just clean-quartus` | 刪模擬輸出、刪 Quartus 建置輸出 |

## 目錄

```text
rtl/top/        頂層、時脈、reset（組員 1）
rtl/cpu/        CPU 核心、主記憶體（組員 1）
rtl/display/    顯示：VGA 時序、frame buffer、調色盤（組員 2）
rtl/sdram/      CPU 讀取 SDRAM 的路徑（組員 3）
rtl/io/         I/O 周邊、匯流排解碼器（組員 4）
ip/             Quartus 產生的 IP（PLL、SDRAM 控制器）
sim/            testbench、共用工具、模擬替身、標準答案圖
tools/          assembler、SLM32 模擬器、Lisp compiler（Rust workspace，組員 1）；ide/ 是網頁上的編輯器和除錯器
sw/os/core/     OS 核心（組員 1）
sw/os/io/       OS 的 I/O 程式（組員 4）
sw/nyan/        彩虹貓（組員 2）
sw/tinylm/      TinyLM（組員 2）
sw/badapple/    Bad Apple 播放程式（組員 3）
sw/tests/cpu/   CPU 指令測試程式
scripts/        轉檔工具：GIF 轉組合語言、Bad Apple 壓縮
build/          產生的 .hex 和組合語言，不進版控
quartus/        Quartus 專案檔、腳位、時序約束
docs/           規格與文件
```

軟體的目錄是 2026-12-09 的提案。每個資料夾放什麼、哪些路徑可以用 AI 寫、檔案命名、兩套工具通用的寫法規則，見 [docs/project-structure.md](docs/project-structure.md)。

## 分工

每個人都有自己寫的 Verilog，也有自己的程式。

| 人 | Verilog | 軟體 |
| --- | --- | --- |
| 組員 1（[Brian Duan](https://github.com/iceice666)） | CPU 核心、頂層整合 | Lisp compiler、assembler、SLM32 模擬器、OS 核心（排程器、GC） |
| 組員 2 | 顯示：VGA 時序、frame buffer 和交換、調色盤 | 彩虹貓、TinyLM |
| 組員 3 | 主記憶體、時脈、reset（提案）；SDRAM：Intel IP 整合、CPU 讀取 SDRAM 的路徑 | Bad Apple 壓縮工具和播放程式 |
| 組員 4 | I/O 周邊：程式讀寫的暫存器、同步、vblank 待處理位元；匯流排解碼器（提案） | OS 的 I/O 程式 |

每人在自己的 branch 開發、自己 commit，用 pull request 合併，由另一位組員看過。介面一旦定案，要改必須全組同意並更新 spec。

## 文件

| 文件 | 內容 |
| --- | --- |
| [docs/spec.md](docs/spec.md) | 功能清單、模組規格、軟體、時脈與記憶體、分工、驗證計畫、bonus、時程、風險 |
| [docs/interfaces.md](docs/interfaces.md) | 介面關係圖、每一條線的名稱、寬度和方向 |
| [docs/slm32-v0.2.4.toml](docs/slm32-v0.2.4.toml) | SLM32 指令集的正式定義 |
| [docs/cpu/cpu-fsm.md](docs/cpu/cpu-fsm.md) | CPU 控制 FSM 的設計：state、轉移條件、匯流排怎麼用、拍數的公式 |
| [docs/cpu/cpu-internals.md](docs/cpu/cpu-internals.md) | CPU 內部的模組和資料路徑：兩格 TOS cache、系統暫存器、選擇器、`decode` 和 control unit、每條指令讀寫哪些位址和幾拍 |
| [docs/cpu/cpu-interfaces.md](docs/cpu/cpu-interfaces.md) | CPU 內部的接線圖和接線表：CPU 裡面模組之間每一條線的寬度、從哪到哪 |
| [docs/cpu/cpu-codes.md](docs/cpu/cpu-codes.md) | CPU 內部選擇碼的號碼表：stack 動作、位址、寫入資料、結果、下一個 `PC`、暫存器動作、檢查等每個號碼代表什麼 |
| [docs/assembler.md](docs/assembler.md) | assembler 的設計（提案）：組合語言的寫法、指示詞、怎麼產生 `.hex` |
| [docs/emulator.md](docs/emulator.md) | SLM32 模擬器的設計和實作進度（已實作的部分已接受，其他是提案）：模擬到多細、和 CPU 怎麼比對、畫面和按鈕怎麼進出 |
| [docs/project-structure.md](docs/project-structure.md) | 目錄、工具流程、指令 |
| [docs/ai-policy.md](docs/ai-policy.md) | AI 使用政策 |
| [docs/ai-usage-log.md](docs/ai-usage-log.md) | AI 使用紀錄 |
| [docs/proposal.pdf](docs/proposal.pdf) | 12/8 提案簡報，內容是改版前的設計 |

## AI 使用

本組的規則比課程嚴格：**Verilog 和 testbench 由負責的組員自己寫。** assembler、模擬器、compiler 和 OS 本體的核心邏輯也由負責人自己寫；AI 用在文件、簡報、行政工作、這些軟體的測試和機械性改動（拆檔、把 spec 的表抄成程式）、轉檔工具，和 OS 以外的程式，見 [docs/ai-policy.md](docs/ai-policy.md) 的政策表。AI 產生的內容要在 [docs/ai-usage-log.md](docs/ai-usage-log.md) 的紀錄表加一列，查資料、除錯說明這類不用逐次記。給 coding agent 的規則在 [AGENTS.md](AGENTS.md)。
