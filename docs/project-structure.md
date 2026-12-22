# 專案結構與工具流程

模擬用 Icarus Verilog，合成用 Quartus Prime Lite。Quartus 不支援 macOS，所以模擬要在 macOS 和 Linux 上都能跑，合成和燒錄只在 Linux（或 Windows）上做。兩邊讀同一份 `rtl/`，不需要各自維護一份程式。規格見 [spec.md](spec.md)。

## 目錄

```text
nyancat-on-DE10lite/
├── rtl/                 手寫、可合成的 Verilog，Icarus 和 Quartus 都讀
│   ├── top/             組員 1：頂層 nyancat_top、clk_gen、reset 產生
│   ├── cpu/             組員 1：CPU 核心、主記憶體
│   ├── display/         組員 2：vga_timing、frame buffer 和交換、調色盤
│   ├── sdram/           組員 3：CPU 讀取 SDRAM 的路徑（X2）
│   └── io/              組員 4：I/O 周邊、匯流排解碼器
├── ip/                  Quartus 產生的 IP（PLL、Platform Designer 的 SDRAM 控制器），只給 Quartus
├── sim/
│   ├── tb/              testbench，檔名 tb_<模組>.v
│   ├── lib/             全組共用的 testbench 工具（.ppm 輸出這類）
│   ├── models/          只給模擬用的替身：取代 ip/ 裡的模組，模組名稱和 IP 一樣
│   ├── ip-models.f      （需要時才建）要拿來模擬的 Quartus 產生模型清單
│   ├── golden/          標準答案：答案圖（.ppm）和 testbench 讀的測資檔（.csv），進版控
│   └── out/             模擬輸出（.vvp、.vcd、.ppm），不進版控
├── tools/               組員 1：電腦上跑的 Rust 工具，一個 Cargo workspace（Cargo.toml 在這一層）
│   ├── isa/             SLM32 指令集的共用定義（opcode、指令編解碼、tag），下面三個工具都用
│   ├── asm/             assembler
│   ├── emu/             SLM32 模擬器（不叫 sim，因為 sim/ 是 testbench）
│   ├── lispc/           Lisp compiler
│   ├── ide/             SLM32 IDE：網頁上的編輯器和除錯器，呼叫 asm、emu 的函式庫
│   └── target/          cargo 的編譯輸出，不進版控
├── sw/                  在 SLM32 上跑的程式
│   ├── os/core/         組員 1：OS 核心（trap 的進出、排程器、task 切換、GC、UNIMPL handler），組合語言
│   ├── os/io/           組員 4：OS 的 I/O 程式（按鈕、七段、切換顯示的 task），組合語言
│   ├── nyan/            組員 2：彩虹貓，組合語言
│   ├── tinylm/          組員 2：TinyLM，Lisp
│   ├── badapple/        組員 3：Bad Apple 播放程式，Lisp
│   └── tests/           測試用的程式
│       └── cpu/         CPU 指令測試程式：每條指令、每種 trap 各一支，各自組譯成一份 .hex
├── scripts/             轉檔工具：GIF 轉組合語言、Bad Apple 壓縮
├── build/               assembler、compiler、轉檔工具產生的檔案，不進版控
│   ├── asm/             中間產物：GIF 工具和 Lisp compiler 輸出的組合語言
│   └── hex/             main.hex（OS 加所有程式）；tests/cpu/<名稱>.hex（每支指令測試程式一份）
├── playground/spade/    Spade 草稿區：先用 Spade 驗證想法再手動翻成 Verilog，不屬於繳交的程式碼
├── quartus/             nyancat.qpf、nyancat.qsf、nyancat.sdc；建置輸出不進版控
├── docs/
├── justfile             常用指令
└── flake.nix            開發環境（Icarus、GTKWave、Surfer、Verilator、Python、just，以及給 assembler、模擬器用的 Rust）；`.#spade` 另外加 Spade 工具
```

`rtl/` 照 spec 的分工分資料夾：每個人只改自己那一塊，PR 一看路徑就知道是誰的範圍。組員 1 有兩個資料夾，`top/` 放把大家接起來的部分，`cpu/` 放 CPU 自己。spec 的提案是把 `clk_gen`、主記憶體、reset 產生交給組員 3，還沒經過全組同意，所以上面的目錄先不動；定案後檔案跟著搬，資料夾要不要改名到時候再定。

## 軟體的目錄（2026-12-09，Brian 的提案）

`tools/`、`sw/`、`build/` 的排法照三個原則：

- **一人一個資料夾**，和 `rtl/` 一樣。OS 核心和 OS 的 I/O 程式分屬組員 1 和組員 4，所以分成 `sw/os/core/` 和 `sw/os/io/`。
- **路徑就分得出每一份程式是誰寫的**。助教看 commit 紀錄時，從路徑就看得出來。哪些路徑可以用 AI 寫，見 [ai-policy.md](ai-policy.md) 的「依路徑分」。

  Rust 工具的測試放在每個工具的 `tests/` 資料夾，不寫成 `src/` 裡的 `#[cfg(test)]`。
  - 好處：寫在 `src/` 裡的話，AI 寫的測試和負責人寫的程式會在同一個檔案、同一個 commit 裡，分不開。
  - 代價：`tests/` 裡的測試只能用 crate 公開的函式庫介面，呼叫不到私有的函式。工具如果只有 `main.rs`，測試就只能執行整個程式、檢查輸出。想測內部的步驟（例如 assembler 的第一趟掃描），工具要寫成 `src/lib.rs` 加一個很薄的 `main.rs`，要測的部分設成 `pub`。
- **三個工具放在同一個 workspace**：[assembler.md](assembler.md)、[emulator.md](emulator.md)、[lispc/](lispc/README.md) 都說要共用 SLM32 指令集的定義，所以那段程式自己是一個 crate（`isa`）：opcode、指令的編碼和解碼、tag 這些型別。目前是手寫的，從規格檔讀編碼還沒做。workspace 放在 `tools/` 底下而不是 repo 最上層，最上層才不會多出 `Cargo.toml`、`Cargo.lock`、`target/`，和 Quartus、Icarus 的檔案混在一起。在 `tools/` 裡可以直接下 `cargo` 指令；在最上層用 `just`。rust-analyzer 會往下一層找 `Cargo.toml`，打開 repo 根目錄也找得到。

`tools/` 底下的資料夾名稱是暫定的，由負責人建 crate 時決定。

### 產生的檔案不進版控

assembler 產生的 `.hex`，和 GIF 工具、Lisp compiler 產生的組合語言，都不進版控，放在 `build/`，要用時由 `just` 現場產生。

- 好處：產生的檔案永遠和原始碼一致。OS 和所有程式組成同一份 `main.hex`，如果進版控，幾乎每個 PR 都會在這份檔案上衝突。
- 代價：每台要模擬或合成的電腦都要能編譯 assembler。Linux 上的 Quartus 機器要有 nix（或 Rust）；在 Windows 上跑 Quartus 的人要自己裝 Rust。`just sim`、`just build` 要先跑一次 assembler（見「待確認」）。

沒選的做法：`.hex` 進版控。拿到 repo 就能模擬和合成，不需要 Rust；但改了程式忘記重新組譯時，`.hex` 會和原始碼對不上。

### CPU 指令測試程式

CPU 的指令測試程式放在 `sw/tests/cpu/`，一支程式一個檔案，各自組譯成 `build/hex/tests/cpu/<名稱>.hex`，不和 OS、其他程式合在一起。模擬器和 CPU 的 testbench 都讀這份 `.hex`。

放在 `sw/` 而不是 `sim/` 旁邊：所有在 SLM32 上跑的原始碼都在 `sw/`，用同一條 `just` 指令組譯；`sim/` 裡只有負責人手寫的 Verilog。代價是 testbench 和它讀的程式在不同的資料夾。

testbench 用 `$readmemh` 讀 `build/hex/...` 的路徑，相對於 repo 根目錄（見「指令」最後一段）。

## 兩邊通用的規則

| 規則 | 原因 |
| --- | --- |
| 一個檔案一個模組，檔名和模組名稱一樣（`vga_timing` 放在 `vga_timing.v`） | 找檔案、寫 `.qsf` 檔案清單、看 PR 都靠檔名 |
| 只用 Verilog-2001 | Quartus Lite 預設用 Verilog-2001 解析；`just` 呼叫 Icarus 時加 `-g2001`，Icarus 接受的語法 Quartus 也接受 |
| `rtl/` 不直接例化 Intel 原語（`altpll`、`altsyncram` 這類） | Icarus 沒有 Intel 的模擬庫。IP 一律放在 `ip/`，模擬時由 `sim/models/` 的同名替身取代；記憶體用 HDL 寫法讓 Quartus 推斷成 M9K |
| `rtl/` 不放只能模擬的語法（`#` 延遲、`$display`） | Quartus 合成時會忽略，模擬和上板的行為就不一樣 |
| `sim/` 的東西不加進 `.qsf` | 替身和 testbench 不能合成 |

### IP 和模擬替身

Quartus 的 IP（PLL、SDRAM 控制器）放 `ip/<名稱>/`，由 Quartus 產生，`.qsf` 用 `QIP_FILE` 引入產生出來的 `.qip`（IP Catalog 的 PLL 在 `ip/<名稱>/` 底下，Platform Designer 的 SDRAM 在 `ip/<名稱>/synthesis/` 底下）。產生的檔案全部進版控，因為 macOS 沒有 Quartus，不能重新產生。

模擬時有兩種做法，同一個模組只能選一種：

- 手寫替身：`sim/models/` 放一個同名、只描述行為的替身。例如 `clk_gen` 裡例化 PLL 模組 `pll_main`：合成時這個名字對到 `ip/pll_main/`，模擬時對到 `sim/models/pll_main.v`（直接產生 25 MHz 時脈的行為模型）。替身也是 Verilog，由負責的組員自己寫。PLL 用這種。
- 用 Quartus 產生的模擬模型：Platform Designer 會在 `ip/<名稱>/simulation/` 產生 SDRAM 控制器和 SDRAM 晶片的模擬模型。把要用的檔案路徑（相對於 repo 根目錄，一行一個，`#` 開頭是註解）寫進 `sim/ip-models.f`，`just sim` 會一起編。spec 的「SDRAM IP 整合」testbench 用這種。

### 檔案清單

| 工具 | 怎麼知道要編哪些檔 |
| --- | --- |
| Icarus | `just sim` 自動抓 `rtl/`、`sim/lib/`、`sim/models/` 底下所有 `.v` 和 `sim/ip-models.f` 列的檔案，再加上指定的 testbench；用 `-s` 指定 testbench 為最上層，沒用到的模組不會展開。新增檔案不用改任何清單 |
| Quartus | `quartus/nyancat.qsf` 的「Source files」區塊，一個檔案一行 `VERILOG_FILE`，路徑相對於 `quartus/`。新增 `.v` 時在同一個 commit 加這一行 |

## Spade 草稿區

`playground/spade/` 是選用的草稿區：組員可以先用 Spade 寫自己的模組、跑測試確認會動，再自己翻譯成 Verilog 放進 `rtl/`。它不在 `rtl/`、`sim/` 底下，所以 `just sim`、`just lint` 和 Quartus 都不會讀到。編譯器產生的 `build/spade.sv` 不進版控，也不要複製到 `rtl/`。細節見 [playground/spade/README.md](../playground/spade/README.md)。

## 指令

先進模擬環境：`nix develop`，或裝了 direnv 就 `direnv allow`。

| 指令 | 做什麼 | 平台 |
| --- | --- | --- |
| `just` | 列出所有指令 | 全部 |
| `just sim tb_vga_timing` | 編譯並執行 `sim/tb/tb_vga_timing.v`，輸出在 `sim/out/tb_vga_timing/` | macOS、Linux |
| `just sim-all` | 跑 `sim/tb/` 裡每個 `tb_*.v` | macOS、Linux |
| `just lint` | 用 Icarus 檢查 `rtl/` 全部的語法；`just lint 1` 再加跑 Verilator | macOS、Linux |
| `just wave tb_vga_timing` | 用 GTKWave 開波形；`just wave tb_vga_timing surfer` 改用 Surfer | macOS、Linux |
| `just clean` | 刪模擬輸出 | 全部 |
| `just spade test` | 在 `playground/spade/` 跑 `swim test`（`just spade build` 只編譯）；要先進 `nix develop .#spade` | macOS、Linux |
| `just build` | Quartus 完整編譯 | Linux（需要 Quartus 在 PATH） |
| `just program` | 用 USB-Blaster 燒錄 `output_files/nyancat.sof` | Linux（需要 Quartus 在 PATH） |
| `just clean-quartus` | 刪 Quartus 建置輸出 | 全部 |

testbench 裡的檔案路徑（`$dumpfile`、`$fopen` 寫 `.ppm`、`$readmemh`）都相對於 repo 根目錄，因為 `just sim` 在根目錄執行 `vvp`。輸出請寫到 `sim/out/<testbench>/`。

## 待確認

- [x] 記憶體初始化檔格式：全組用 `.hex`，用 `$readmemh` 讀。assembler 也輸出這個格式。Icarus 讀不了 `.mif`，Quartus 合成支援 `$readmemh`（[Intel 文件](https://www.intel.com/content/www/us/en/docs/programmable/683283/18-1/initial-constructs-and-memory-system-tasks.html)），所以同一份檔案兩邊都能用。這裡的 `.hex` 是 `$readmemh` 的格式（一行一個十六進位值，可以用 `//` 註解），不是 Intel HEX；不要在 Quartus 的 IP 設定裡把它當成 memory initialization file 指定。
- [ ] `$readmemh` 的相對路徑：Icarus 從 repo 根目錄算；Quartus 從哪裡算（`quartus/` 還是原始檔所在的資料夾）官方文件沒寫清楚，第一次合成有初始內容的記憶體時實測。`main_ram` 要讀的是 `build/hex/main.hex`。
- [ ] Platform Designer 產生的 SDRAM 模擬模型 Icarus 能不能編：產生的模型有時是 SystemVerilog，或需要 Intel 的 `altera_mf` 模擬庫。第一次產生 SDRAM IP 時先跑 `just sim` 確認；編不過就改用手寫替身，或只在 Linux 上用 Quartus 附的 Questa 跑用到 SDRAM 的 testbench。
- [x] `rtl/` 的子資料夾照新分工重分成 `top/`、`cpu/`、`display/`、`sdram/`、`io/`（2026-12-08）。
- [x] assembler、SLM32 模擬器、Lisp compiler、OS 和各個程式的原始碼放哪個資料夾：`tools/`、`sw/`；產生的 `.hex` 和組合語言不進版控，放 `build/`；CPU 指令測試程式放 `sw/tests/cpu/`（2026-12-09，Brian 的提案，見「軟體的目錄」）。其中模擬器的位置（`tools/` 的 Cargo workspace 裡的 `emu/`、`isa/`，測試放 `tests/`）2026-12-11 全組接受，其他還是提案。
- [ ] `justfile` 加組譯的指令，`just sim`、`just build` 先跑 assembler。等 assembler 的指令列參數定了再加，因為 recipe 要照它寫。`just clean` 也要一起刪 `build/`。
- [ ] 開發環境：在 Linux 的 Quartus 機器上要能編 assembler（裝 nix，或至少裝 Rust）；有人在 Windows 上跑 Quartus 的話要另外處理。
- [ ] 組合語言檔用 `.asm`（[assembler.md](assembler.md) 的例子這樣寫）；Lisp 原始檔的副檔名還沒定。
- [ ] 頂層模組名稱暫定 `nyancat_top`（`.qsf` 的 `TOP_LEVEL_ENTITY`），改名要同時改 `.qsf`。
- [ ] 腳位取自第三方 GitHub 上的 Terasic System Builder `.qsf` 副本，第一次上板前對照 DE10-Lite User Manual 的腳位表。
