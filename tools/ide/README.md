# SLM32 IDE

網頁上的 SLM32 編輯器和除錯器：用組合語言、Lisp 或積木寫程式，編譯、組譯、逐步執行、下中斷點，邊跑邊看暫存器、stack 和 frame、記憶體、畫面、LED 和七段。

- **組合語言**（`.asm`）：給寫組合語言的組員用。
- **Lisp**（`.lisp`）：用專題的 Lisp compiler（`tools/lispc/`）編成組合語言，再組譯。
- **積木**（`.blocks`）：給不熟 Lisp 的人。把積木拖進來排好，IDE 把它轉成 Lisp 原始碼（旁邊看得到），再照 Lisp 的路走。

編譯、組譯和執行都是專題自己的 Lisp compiler、assembler（`tools/asm/`）和模擬器（`tools/emu/`），編成 WebAssembly 在瀏覽器裡跑。IDE 自己不決定 Lisp 怎麼編譯、指令怎麼組譯、怎麼執行，所以 IDE 裡的結果和指令列的 `lispc`、`asm`、`emu` 一樣。積木只產生 Lisp 的文字，和人手打的 Lisp 一樣交給 compiler。

本資料夾是 AI 寫的工具。

## 怎麼打開

**只用、不改 IDE：** 打開 <https://slm32.justaslime.dev/ide/>。這是 `main` 上最新的 assembler、模擬器和 IDE（見下面的「部署」）。

**離線用：** 拿一份 `slm32-ide.html`（下面的「建置」會產生，在 `tools/ide/dist/`），用瀏覽器直接打開。所有東西都在這一個檔案裡，不用裝 Rust，也不用開伺服器。

**改 IDE 時：** 建置後在 repo 根目錄開一個本機伺服器，再打開 <http://localhost:8000>：

```bash
python3 -m http.server -d tools/ide/web 8000
```

瀏覽器不從 `file://` 讀 `.wasm`，所以 `web/index.html` 要經過伺服器打開；`dist/slm32-ide.html` 沒有這個限制（範例檔也包在裡面）。

## 建置

```bash
nix shell nixpkgs#lld -c tools/ide/build.sh --single
```

- 不加參數只產生 `web/ide.wasm`。加 `--single` 另外產生 `dist/slm32-ide.html`；加 `--site` 另外產生 `site/ide/`，是部署上網站的檔案。
- 需要 cargo、rustc（含 `wasm32-unknown-unknown`，nix 的 rustc 已經有）和連結 wasm 用的 `lld`。開發環境（`flake.nix`）目前沒有 `lld`，所以上面用 `nix shell nixpkgs#lld` 臨時借用。
- 這些產物都不進版控（`.gitignore`）。

## 部署

網站 <https://slm32.justaslime.dev/ide/> 是一個 Cloudflare Worker（設定在 [wrangler.toml](wrangler.toml)）。它沒有程式，只放 `build.sh --site` 產生的靜態檔，而且只接 `slm32.justaslime.dev/ide*` 這個路徑，網域其他地方不受影響。

部署由 GitHub Actions 做（[.github/workflows/ide.yml](../../.github/workflows/ide.yml)）：`main` 上有改到 `tools/` 或指令集檔（`docs/slm32-*.toml`）的 push 時，先跑 `tools/` 的全部測試，通過才建置並部署。也可以在 Actions 頁面手動執行。

它需要 repo 的兩個 secret：

- `CLOUDFLARE_API_TOKEN`：Cloudflare 的 API token。可以從「Edit Cloudflare Workers」範本建立，帳號和 zone 限定在自己的帳號和 `justaslime.dev`。至少要有這三個權限：
  - Account → Workers Scripts: Edit（上傳 Worker）
  - Zone → Workers Routes: Edit（設定 `/ide*` 路由）
  - Zone → Zone: Read（wrangler 用 `zone_name` 找 zone）
- `CLOUDFLARE_ACCOUNT_ID`：Cloudflare 帳號 ID。

網站是公開的，拿到網址的人都能用。程式只在瀏覽器裡跑，不會把組合語言送到伺服器。

## 用法

畫面分三欄：左邊是檔案、範例和選項；中間是編輯器，下面有 Problems、Output、Compiled assembly、History；右邊是 Device（畫面、七段、LED、開關）和除錯的分頁（Listing、Registers & stack、Memory）。右邊那欄的左緣可以拖拉改寬度，夠寬（760 px 以上）時 Listing 和另一個分頁並排。

| 動作 | 按鈕 | 鍵盤 |
| --- | --- | --- |
| 編譯（Lisp、積木）、組譯並載入 | Build & load | Ctrl+Enter（macOS 也可以用 ⌘+Enter） |
| 從 reset 重新載入同一個程式 | Reset | |
| 執行／暫停 | Run | F5 |
| 執行一條指令 | Step | F11 |
| 跳過一個 `call`／`callc`（跑到它回來） | Over | F10 |
| 跑到目前的函式回去 | Out | Shift+F11 |
| 下或取消中斷點 | 點 Listing 裡的位址 | |
| 下載目前的檔案 | Save | Ctrl+S |

### 檔案

- 每個檔案存在瀏覽器的 localStorage 裡（關掉再開還在；換瀏覽器就沒有）。副檔名決定語言：`.blocks` 是積木，`.lisp`、`.scm` 是 Lisp，其他是組合語言。雙擊檔名可以改名。
- 檔名前面的 ● 表示要建置，點一下變成 ○ 就不建置。新開的檔案（＋、⇪ 開啟、點範例）會自動成為唯一的 ●。目前的檔案沒有建置時，編輯器上方會標「○ not built」。
- 幾個 ● 的檔案照順序合成一個程式，和 `asm -o out.hex a.asm b.asm` 一樣。其中最多一個 Lisp 或積木檔。有 Lisp 或積木檔時，最前面一律是 `tools/lispc/rt/handlers.asm`（reset 跳躍、trap 表和 `rt.dispatch`，從位址 0 開始；負責人 12/21 決定），接著是 Lisp 的輸出，不管它排在哪裡；後面的 `.asm` 可以放它的 `extern` 要的 label，見 [interop.md](../../docs/lispc/interop.md)。handlers.asm 的 `rt.trap.halt` 用到的 `tools/lispc/rt/hex7seg.asm`（七段碼表）也一律加，放在最後面，Compiled assembly 分頁標「used by handlers.asm」。如果自己加了定義 `rt.dispatch` 的檔案（自己的一份 handlers.asm），就用它放最前面，不再加 runtime 的那份。只有組合語言檔時不加，程式自己寫 trap 表。
- Lisp 和積木檔的檔名（第一個 `.` 前面）就是程式名，每個 label 都以它開頭（`sum.start`、`sum.fn0`），所以只能用英文字母、數字和 `_`，不能用數字開頭，和 `lispc` 指令的規定一樣。
- **Load .hex…**：直接載入一份 `.hex`（例如 `tools/emu/demo/` 的 demo），沒有 label。

### Lisp

- 語法見 [docs/lispc/language.md](../../docs/lispc/language.md)。程式從 `main` 開始；停機時 Output 印出 `main returned ...`，也就是 stack 頂端 `main` 的回傳值。
- **Compiled assembly** 分頁是 `lispc` 這次的輸出。組譯錯誤發生在這份輸出裡時（例如 `extern` 的 label 沒人定義），點 Problems 的那一行會跳到這裡。
- **IDE 代替 OS 設的暫存器**：IDE 沒有 OS，所以載入 Lisp 程式時照 [os.md](../../docs/os.md) 3a 開機的樣子把 HP、HL、ENV 設成 0，和 lispc 的端到端測試（`tools/lispc/tests/e2e.rs`）一樣。GB 由程式自己設。
- **Lisp heap**（選項，預設打勾）：HP、HL = 0 時第一個 `cons`、`lambda`（會抓變數的 closure，包括用到外面變數的 named let）、`rt.make_vector` 裡的 `allocv` 就停在 HEAP_FULL。打勾時改成主記憶體最後 16 KiB（`0x14000`–`0x18000`），和 lispc 的端到端測試一樣；Memory 分頁的 Heap 按鈕跳到那裡。取消打勾可以看沒有 OS 的板子會怎樣。
- trap 經過 trap 表跳到 handlers.asm 的 `rt.dispatch`。沒有用 `set-trap-handler` 掛 handler 時停在 `rt.trap.halt` 那一段的 `halt`：七段顯示 cause 和 EPC，SP 在 OS stack（`0xF800`）上，stack 頂端是 cause、下面是 epc（見 handlers.asm 開頭的說明）。Output 和狀態列會寫出是哪一種 trap，HEAP_FULL 時提醒打開 Lisp heap。

### 積木

- 左邊選類別，把積木拖到中間。從 **Program** 的「when the program starts」開始，它就是 `main`。只有放在紫色 Program 積木裡的積木會變成程式；散在外面的變淡，不會被編進去。
- 有凹槽的積木放「值」（圓角的積木）；數字的凹槽沒放積木時可以直接打數字。可以接在一列的積木是「步驟」；函式和 main 的值是最後一個積木的值（可以用 **result**）。
- 拖一個步驟會連下面的一起拖走（和 Scratch 一樣）。拖回左邊的積木區就是刪除。右鍵：Duplicate、Delete、Clean up all。鍵盤：Ctrl+Z 復原、Ctrl+Shift+Z 重做、Delete 刪除選到的積木、Ctrl+D 複製。
- 右邊（視窗較窄時在下面）的 **Lisp** 是積木產生的原始碼。點一行會找到產生它的積木；選一個積木會標出它的那幾行。**→ .lisp file** 把它存成一個新的 `.lisp` 檔，之後改文字，積木不跟著變。
- 編譯前就看得出的問題（空的凹槽、Lisp 不能用的名字、超過 29 位元的數字、沒有 main）會在 Problems 標成 ⚠，積木加上虛線框。compiler 回報的錯誤照行號對回積木。
- 類別：Program（main、函式、全域變數、組合語言函式）、Control（if、repeat、count、while、forever）、Variables、Math、Logic、Lists（cons、list；要 heap）、Functions（呼叫函式）、Runtime（見下一點）、OS（見下兩點）、Board、Screen。
- **Runtime**：`tools/lispc/rt/` 裡的組合語言函式，例如 `make-vector`（`rt.make_vector`）。IDE build 的時候（`build.rs`）把這個資料夾的每個 `.asm` 收進 wasm，讀每個函式前面那一行 `;! (extern ...)`（`src/rt.rs`，約定見 [tools/lispc/rt/README.md](../lispc/rt/README.md)），所以在那裡加新的函式，重新 build IDE 就會出現，不用改 IDE。每個函式在這一類是一個已經填好名字和參數個數的「call」積木，存檔時也是普通的 call 積木。用到時，產生的 Lisp 最前面自動加那一行 `extern`（只加一次）。程式自己有同名的函式、組合語言函式或全域變數時，呼叫的是自己的，不加 runtime。
- **OS**：repo 最上層 `os/` 裡的組合語言檔（OS 的檔案放這裡，見 [docs/os.md](../../docs/os.md) 第 3h、9e 題），和 Runtime 一樣收進 wasm、讀 `;!` 那一行，只是 label 要用 `os.` 開頭（例如 `os.saved_ref`），積木列在 OS 這一類。只有寫了 `;!` 的函式才會變成積木。`os/` 還不存在時這一類是空的；建立之後重新 build IDE 就找得到。
- **Runtime 的檔案**：Lisp 程式（文字的 `.lisp` 或積木）呼叫了 runtime 的函式時，`build` 請求看 lispc 的輸出用到哪些 `rt.` label（`os/` 的檔案是 `os.` label），自動把那個 `.asm` 加在其他檔案後面，Compiled assembly 分頁看得到；如果已經自己加了定義那個 label 的檔案，就不再加。handlers.asm 不在這裡講的「用到才加」裡，它一律加在最前面（見上面「檔案」），呼叫 `set-trap-handler` 也不會再加一次。handlers.asm 自己用到的 runtime 檔（`hex7seg.asm`）用同樣的方法找，加在最後面；用的是自己的一份 handlers.asm 而且裡面有那個 label 時，就不加。文字的 `.lisp` 要自己寫 `extern`（見 [codegen.md](../../docs/lispc/codegen.md)「cons 和 vector」）；命令列的 `lispc`、`asm` 不會自動加檔案。大部分 runtime 函式要配置記憶體，要打開 Lisp heap。
- **Board**：LED（`0xFF08`）、開關（`0xFF00`）、七段（`0xFF10`–`0xFF24`，點積木上的七段圖選要亮的段；暫存器的位元是 0 亮）。位址照 [interfaces.md](../../docs/interfaces.md)。沒有「把數字顯示成十進位」的積木：七段的二進位轉十進位是 OS 的 I/O 程式。
- **Screen**：frame buffer 一個字是橫向 8 個像素，而且只能寫不能讀，所以只能 8 個像素一起畫：「fill rect」的 column 和 width 以 8 個像素為一格（一行 20 格），row 和 height 以像素算（120 行）。畫在背面那張，畫完一整張再用「show frame」請求在下一次 vblank 交換（`0xFF48`）並等它換好。這幾個積木呼叫 IDE 加在程式最前面的 Lisp 小函式（`_fill-rect`、`_clamp`、`_show-frame`），在 Lisp 預覽裡看得到；`_` 開頭的名字留給它們。

### 其他

- **Speed**：執行時每畫一次畫面跑幾條指令。「real time」是每次 84,000 條，也就是模擬器的一次 vblank。
- **--min**：和 `emu --min` 一樣，`[opt]` 的指令和 `out` 觸發 UNIMPL，和最小版的 CPU 一樣。切換時會重新載入。Lisp 的 `*`、`/`、`mod` 和 tail call 用到 `[opt]` 指令。
- **Problems**：編譯和組譯錯誤，點一下跳到那一行（積木是跳到那個積木）；行號欄也會標紅。
- **Output**：`out` 印出的值（同時顯示 tagged value 的意思）、Lisp 程式的回傳值，和停機、錯誤的訊息。
- **History**：最近 64 步執行過的指令，vblank 中斷的進入也列在裡面。

右邊的面板：

- **Device**：預設顯示板子會顯示的那張 frame buffer（display task 的前面那張）；也可以選任何一個 task 的前面或後面那張，看還沒交換的畫面畫到哪裡。下面是 HEX0–HEX5、LEDR、SW。點開關可以改 `SW` 的值，程式讀 `0xFF00` 就會讀到。HEX 的位元是 0 亮（[interfaces.md](../../docs/interfaces.md)），所以 reset 後全部亮。
- **Listing**：反組譯的程式和 label，PC 那一行標綠色。
- **Registers & stack**：PC 和 10 個系統暫存器（上一步改過的變黃色，沒寫過的顯示 unset）；STATUS 的 IE、in_trap，CAUSE 的名字，離下一次 vblank 還有幾條指令。Call stack 是從 FP 沿著 saved FP 往回找的每一層 frame，點一下在 Listing 找到它。Stack 是 operand stack，頂端在上面，從 SP 所在那段 stack 的底部（`0x10000`，或 SP 在 OS stack 上時的 `0xF800`）顯示到 SP，最多 256 格；SP 在其他地方時不知道底部在哪裡，顯示 256 格並標「more below」。frame header 的四格和參數會標出來，header 裡的 raw 值不當成 tagged value 解讀。Inspector 顯示點到的 cons／object／closure 指到的內容。
- **Memory**：主記憶體，16 行 × 4 個字。沒寫過的字顯示 `········`。

## 目前做不到的事

- **中斷點不能下在原始碼的行上，執行時也不標出原始碼的行**（組合語言、Lisp、積木都是）。 這要 assembler 輸出「位址 → 檔名和行號」的對照表（[assembler.md](../../docs/assembler.md) 的「輸出」，格式還沒定），還沒做。在那之前看反組譯的清單；label 會顯示在清單裡。
- **記憶體只讀得到主記憶體。** 模擬器的 I/O、frame buffer、SDRAM 的 `peek` 還沒做（`todo!()`）；frame buffer 用 Screen 看，I/O 用 Board 看。
- **KEY 不能按。** 模擬器讀 `KEY` 一律回傳兩個鍵都沒按。
- **沒有 SDRAM 資料檔。** 讀 SDRAM 會和 `emu` 沒給資料檔時一樣停下來。
- **compiler panic 時整個 wasm 重開。** lispc 還有 `todo!()` 的地方；wasm 裡的 panic 不能接住，網頁會顯示 panic 訊息並重新建立一份 wasm。
- **積木不能從 Lisp 轉回來。** 只有積木 → Lisp 一個方向；`lambda`、`let-word`、named let 這些沒有對應的積木，要用時轉成 `.lisp` 檔再改。

## 怎麼運作

```
web/blocks.js ──Lisp 文字──┐
                           ▼
web/ide.js ──JSON──▶ src/lib.rs (handle) ──▶ lisp.rs ──▶ lispc::compile   編譯
   (畫面)    ◀─JSON──      │                └─▶ asm::assemble              組譯
                          │                └─▶ session.rs ──▶ emu::run::step   執行一步
                          └─ ide_frame ──▶ frame buffer 的像素
```

- `src/lib.rs`：網頁每次送一個 JSON 請求（`build`、`assemble`、`load`、`run`、`state`、`mem`、`inspect`、`breakpoints`、`switch`），回一個 JSON。`build` 先用 `lispc::compile` 編譯 Lisp 檔，再把輸出和 `.asm` 檔一起交給 `asm::assemble`；`load` 可以帶 `regs`，在第一步之前設系統暫存器（Lisp 程式的 HP、HL、ENV）。這一層也整理各個面板要顯示的資料。WebAssembly 的介面不用 wasm-bindgen：網頁把請求寫進 wasm 的記憶體，呼叫 `ide_call`，再讀回答案。frame buffer 的像素一張 76,800 bytes，另外用 `ide_frame` 直接讀。
- `src/session.rs`：一次除錯的狀態。執行只呼叫 `emu::run::step`，也就是 `emu` 指令主迴圈的同一圈；這裡只決定什麼時候停：中斷點、「跑到 PC 是某個位址而且 FP 是某個值」（Over 和 Out 都是這種）、停機。
  - 中斷點在每一步之前檢查，但跳過第一步，所以停在中斷點上按 Run 會繼續往下跑。
  - Over：下一條是 `call`／`callc` 時，跑到 PC = 這條的位址 + 4 而且 FP 和現在一樣，也就是同一層的下一條指令；遞迴呼叫回到同一個位址時 FP 不同，不會停錯。不是 call 就只跑一步。
  - Out：跑到 PC = 這一層的 return PC、FP = saved FP，也就是 `ret` 回到呼叫者之後。
  - `out`：模擬器在網頁裡印不出東西，所以 session 在執行 `out` 之前讀 stack 頂端，執行成功才記下來。
- `src/rt.rs`、`build.rs`：Lisp 的 runtime 和 OS 的組合語言檔。`build.rs` 在 build 的時候把 `tools/lispc/rt/*.asm` 和 `os/*.asm` 收進 wasm（名字是 `rt/…`、`os/…`，函式的 label 要用資料夾的名字開頭），`rt.rs` 讀每個函式前面的 `;! (extern ...)`，回答 `runtime` 請求（檔案和函式清單），並決定 `build` 要自動加哪些 runtime 檔，和放在最前面的 `rt/handlers.asm`。它只讀約定好的那一行，不組譯、不看函式怎麼寫。
- `src/lisp.rs`：Lisp 檔的程式名（照 `lispc` 指令的規定），和把 `lispc::compile` 的錯誤轉成網頁顯示的樣子：行號、欄位（以字元算，中文註解不會讓欄位偏掉）和 `lispc` 指令印的同一份 ariadne 報告。
- `src/disasm.rs`：把機器碼轉回組合語言，名字來自 isa crate 的表。只給人看。
- `src/value.rs`：把一個字當成 tagged value 解讀（規格檔的 tag 編碼）。
- `web/blocks.js`：積木編輯器。前半（`BlocksCore`）是積木的種類和 Lisp 產生器，不碰 DOM，node 可以直接跑；後半（`BlockEditor`）是網頁上的積木區、畫布和拖放。積木先變成 S-expression 的樹，再排版成 Lisp 文字，同時記下每一行是哪個積木產生的，讓 compiler 的錯誤能對回積木。`.blocks` 檔是 JSON（`{"version":1,"stacks":[{"x","y","blocks":[...]}]}`）。
- `web/`：`index.html`、`style.css`、`blocks.js`、`ide.js`，沒有用任何框架或外部套件；`examples/` 是範例程式（組合語言、Lisp、積木各幾個）。

Rust 的 panic（compiler、模擬器或 IDE 的 bug）在 wasm 裡會中止執行。網頁會顯示 panic 訊息，重新建立一份 wasm，按 Reset 可以重新載入。

## 測試

```bash
cd tools && cargo test -p ide
tools/ide/build.sh && node --test tools/ide/tests/blocks.test.mjs   # 在 repo 根目錄
```

- `tests/lisp.rs`：`build` 請求。範例的 Lisp 程式編得過、跑得出答案（`sum.lisp`、`lists.lisp` 回傳 55，`board.lisp` 寫了 LED 和七段，`stripes.lisp` 交換了畫面）；`lists.lisp` 沒有 heap 時停在 HEAP_FULL；`load` 的 `regs`；錯誤的行號和欄位（前面有中文註解）、沒有 `main`；不合規定的檔名；兩個 Lisp 檔不能一起建置；`extern` 的 label 放在另一個 `.asm` 檔（而且排在前面）也能建置，沒人定義時是組譯錯誤；`lang` 欄位。
- `tests/blocks.test.mjs`（node）：積木的 Lisp 產生器。每種積木產生的文字、預設值、`≠`、list 變成 cons、巢狀 repeat 的計數變數不重複、I/O 位址、Screen 的小函式只加一次；Runtime：用到時 `extern` 放在最前面而且只加一次、要的檔案和順序、沒用到不加、程式自己同名的函式優先、`extern` 那幾行不對到積木、Runtime 類別的積木是填好名字和個數的 call 積木；`os/` 的函式列在 OS 類別、不在 Runtime，用到時一樣加 `extern` 和檔案；編譯前回報的問題（不能用的名字、空的凹槽、超過 29 位元、沒有或多個 main、散在外面的積木不編進去）；行號對回積木；存檔再讀回一樣。有 `web/ide.wasm` 時另外把範例 `.blocks` 走一次完整的路（產生 Lisp → `build` → 模擬器）：`sum.blocks` 回傳 55、`counter.blocks` 寫 LED 和七段、`rainbow.blocks` 交換畫面，和 compiler 的錯誤對回積木；每一種積木單獨放進一個小程式都編得過、不會讓 compiler panic；Screen 的積木在 `--min` 下不會碰到 `[opt]` 指令；`make-vector` 積木只送 Lisp，`build` 自己加上 `rt/make_vector.asm`，跑完留下三格都是 7 的 vector。
- `tests/runtime.rs`：runtime 清單。`make_vector.asm` 列得出來、`extern` 那一行讀得對；每個 runtime 檔（`rt/`）和它用到的 runtime 檔一起組譯得過（handlers.asm 帶 hex7seg.asm），`os/` 的檔案會用到 OS 和 task 的 label，不單獨組譯；`runtime` 請求；`;!` 那一行的各種寫法和要跳過的情況（label 沒定義、不是 `rt.`、函式裡的 label、普通的 `;` 註解、只有開頭一樣的 label）；Lisp 檔加上 runtime 檔跑得出答案；`.lisp` 呼叫 `rt.make_vector` 時 `build` 自動加檔案並跑得出答案、自己加了同一個 label 時不再加、沒有呼叫（只寫 `extern`、只有組合語言）時不加、只看運算元不看註解和較長的 label。`os/`：找到的檔案都在 `rt/` 或 `os/`；label 的開頭跟著資料夾，`rt/` 裡的 `os.`、`os/` 裡的 `rt.` 都跳過；用一個假的 `os/sys.asm` 測：函式列得出來、程式呼叫 `os.` label 時加檔案、lispc 自己的 `os.fn0`、`os.globals` 不會讓它加、自己加了同一個 label 時不再加。每個 Lisp build 都在最後面加 `rt/hex7seg.asm`，標 `for_handlers`，不算程式呼叫的檔案。Lisp 的 trap 沒有 handler 時停在 `rt.trap.halt` 那一段，stack 從 OS stack 的 `0xF800` 顯示，剛好是 cause 和 epc 兩格、沒有標 more below。
- `tests/session.rs`：照網頁的方式送 JSON 請求。測範例程式的 `out`、中斷點停下來和繼續、Over 跑完整個遞迴、Out 回到呼叫者、stack 的 frame 註記和 raw 值、停機和模擬器報錯後停住、語法錯誤和語義錯誤的位置、記憶體各區、cons 和 object 的 Inspector、`--min` 時 `out` 觸發 UNIMPL 而不印出、Board 設的 SW 程式讀得到、`.hex` 的讀法。
- `tests/views.rs`：反組譯的名字和 label、tagged value 的解讀。

指令本身做得對不對是模擬器的事，由 `tools/emu/tests/` 的 judge 檢查；Lisp 編出來的指令對不對是 compiler 的事，由 `tools/lispc/tests/` 檢查。
