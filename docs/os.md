# OS v1 設計

Dec 16, 2026 · [Brian Duan](https://github.com/iceice666)

> **狀態（2026-12-16；2026-12-21 更新）**：組員 1 正在逐題決定 OS v1 的做法，還沒有程式。12/21 第 7 題改成用 `tools/lispc/rt/handlers.asm` 的進入點表，第 1、2c、3、4、8 題受影響的地方標了「還沒定」，見「還沒定的事」；同日第 9 題改成 trap 裡的程式可以用 Lisp 寫。本檔只記決定和理由，沒有 OS 的程式碼。OS v1 要做到什麼寫在 [spec.md](spec.md) 的「軟體 → OS」，本檔只寫怎麼做。標「和組員 4 一起定」「全組定」的題目還沒定。

## 範圍

OS v1 是功能清單 X1 的第一步（spec v28 從核心的 N5 移過來），只有一個 task，就是彩虹貓：

- 開機：準備好彩虹貓要用的 stack，打開中斷，讓彩虹貓開始執行。
- vblank 中斷：讀按鈕、做邊緣偵測、更新七段，用 `iret` 回到彩虹貓。
- 出錯（包括 UNIMPL）：在七段顯示 `CAUSE`，不再回到彩虹貓。

不做排程器、切換 task、GC、stack 的哨兵、模擬 UNIMPL 指令，這些在 X1 或之後。

## 決定

| # | 問題 | 決定 | 日期 |
| --- | --- | --- | --- |
| 1 | vblank handler 用哪一段 stack | OS 自己一段 stack | 2026-12-16，組員 1 定 |
| 2 | OS 的 stack 和變數放在哪裡 | 都在前 64 KB 裡；彩虹貓沿用 reset 時從 `0x10000` 開始的 stack | 2026-12-16，組員 1 定 |
| 2a | OS 的 stack 要不要緊貼 I/O 暫存器（`0xFF00`） | 不貼，上面留一段空隙 | 2026-12-16，組員 1 定 |
| 2b | OS 的 stack 多大 | 1 KB | 2026-12-16，組員 1 定 |
| 2c | OS 的 stack 放在哪一段 | `0xF800`–`0xFBFF`，空隙 `0xFC00`–`0xFEFF`（768 bytes）；程式碼和資料只能放在 `0x0400`–`0xF7FF`（12/21 改成 `0xF3FF`，`0xF400`–`0xF7FF` 給 OS 的 heap，見 3b） | 2026-12-16，組員 1 定；2026-12-21 改 |
| 3 | 開機後怎麼讓彩虹貓開始跑 | 共用 vblank handler 的出口：開機時把彩虹貓的起始狀態寫好，跳到出口那一段（12/21 改：OS 的 `main` 掛好 handler 後執行 `trap user`，用 OS 內部的「開始第一個 task」編號；第 128 格的 handler 把彩虹貓的起始狀態寫進 `rt.dispatch` 的存放區，再回傳 resume，由 `rt.dispatch` 的出口換上去（9c）。開機和切換 task 共用這條出口） | 2026-12-16，組員 1 定；2026-12-21 改兩次 |
| 3f | 開機時用哪一段 stack | reset 的 `0x10000`，`bootstrap.asm` 不換 | 2026-12-21，組員 1 定 |
| 3g | 「開始第一個 task」的編號 | −1，OS 內部用；只在開機時有效，之後當成不認得的編號；不帶參數 | 2026-12-21，組員 1 定 |
| 3h | OS 的檔案放在哪裡 | `os/`：`bootstrap.asm`、OS 的程式、8f 的小函式 | 2026-12-21，組員 1 定 |
| 3a | 開機時還要設哪些暫存器 | OS 把 `HP`、`HL`、`ENV` 設成 0；`GB` 由彩虹貓自己設（12/21 改：`HP`、`HL` 不再設成 0，見 3b、3c） | 2026-12-16，組員 1 定；2026-12-21 改 |
| 3b | OS 自己的 heap | `0xF400`–`0xF7FF`（1 KB），OS 一開始就設 `HP`、`HL`；Lisp handler 的 closure 配在這裡 | 2026-12-21，組員 1 定 |
| 3c | 交給 task 時 `HP`、`HL` | task 另外一段 heap，交給 task 前換成那一段；位址和大小還沒定 | 2026-12-21，組員 1 定 |
| 3d | OS 怎麼在 `init` 之前設好 `HP`、`HL` | 在 handlers.asm 和 OS 的程式（`os.asm`）之間放 `bootstrap.asm` | 2026-12-21，組員 1 定 |
| 4 | 出錯並顯示 `CAUSE` 之後怎麼停 | `halt` | 2026-12-16，組員 1 定 |
| 4a | 出錯的路在哪裡 | `rt.trap.halt`：用組合語言寫進七段再 `halt`。OS v1 不替第 1–9 格掛出錯的 handler，沒掛的 trap 和 handler 回傳 abort 都到這裡 | 2026-12-21，組員 1 定 |
| 4b | 七段顯示什麼 | 6 位全用，十六進位：cause 2 位 + `EPC` 的低 16 位元 4 位 | 2026-12-21，組員 1 定 |
| 4c | handler 自己出錯（巢狀錯誤） | 接受：CPU 直接停機，七段停在舊的值；不加額外的 LED | 2026-12-21，組員 1 定 |
| 7 | 進入點表怎麼填 | 用 `tools/lispc/rt/handlers.asm`：第 1–128 格都 `jmp rt.dispatch`，OS 的 handler 掛進 `rt.handlers`。原本的做法（第 1–9 格 `jmp` 到同一條出錯的路，其他空格留 `halt`）改掉 | 2026-12-16 組員 1 定；2026-12-21 組員 1 改 |
| 8 | `trap user` 在 OS v1 做什麼 | 先當成系統呼叫的入口；呼叫規則見第 8 題各小題 | 2026-12-16，組員 1 定 |
| 8a | 系統呼叫的編號和參數放在哪裡 | 放在呼叫者自己的 stack 上：先推參數，最後推編號 | 2026-12-16，組員 1 定 |
| 8b | v1 有哪些系統呼叫 | 只有一個 `yield`，編號 0，v1 什麼都不做就回去（12/21 改：回傳 `#nil`，見 8h；另外有 OS 內部用的 −1，見 3g） | 2026-12-16，組員 1 定；2026-12-21 改 |
| 8c | 不認得的編號怎麼辦 | 當成錯誤：走出錯的路，七段顯示 `CAUSE`（128）後 `halt` | 2026-12-16，組員 1 定 |
| 8d | 編號用 FIXNUM 還是 raw value | FIXNUM（用 `pushi`） | 2026-12-16，組員 1 定 |
| 8e | Lisp 的 handler 怎麼拿到存下的 `SP` | `rt.dispatch` 把它存在前 64 KB 的一個固定變數（9c：handlers.asm 存放區裡的一格，label 例如 `rt.saved_sp`）；handler 用組合語言的小函式讀、改；resume 的出口從這個變數讀回 `SP` | 2026-12-21，組員 1 定 |
| 8f | Lisp 的 handler 怎麼讀寫 tagged 的值 | 組合語言的小函式，用 `extern` 呼叫，介面是通用的：讀、改存下的 `SP`，讀、寫某個位址上的 tagged 字 | 2026-12-21，組員 1 定 |
| 8g | 呼叫的一方怎麼發出系統呼叫 | 通用的組合語言包裝（`syscall` 這類），照參數個數分幾個 | 2026-12-21，組員 1 定 |
| 8h | 包裝和小函式的名字、檔案、回傳值 | 包裝 `syscall0`–`syscall3` 放 `tools/lispc/rt/syscall.asm`；8f 的小函式 `saved-sp`、`set-saved-sp!`、`peek`、`poke!` 放 `os/`；每個系統呼叫都剛好留一個回傳值，沒有就留 `#nil` | 2026-12-21，組員 1 定 |
| 9 | trap 裡的程式用什麼寫 | 可以用 Lisp，但只能用一部分寫法；trap 的進出、換 stack、切換 task 這幾小段用組合語言 | 2026-12-21，組員 1 定 |
| 9a | Lisp 的 handler 用哪一段 stack | OS 的 stack：`rt.dispatch` 先存下被中斷的 task 的 `SP`、換到 OS 的 stack，再 `callc` handler | 2026-12-21，組員 1 定 |
| 9b | handler 裡的 `GB` | 每個 handler 自己處理：用到 OS 的全域變數時，自己換成 OS 的 `GB`，回去前換回來；`rt.dispatch` 不動 `GB`（同日 9c 改：`rt.dispatch` 進來時存下 `GB`、出口換回去，handler 只要換成 OS 的，不用換回來） | 2026-12-21，組員 1 定；同日改 |
| 9c | `rt.dispatch` 存哪些暫存器、存在哪裡 | 一進來就把 `SP`、`FP`、`ENV`、`EPC`、`HP`、`HL`、`GB` 存進 handlers.asm 裡的存放區（存 `SP` 的那格是 label，例如 `rt.saved_sp`）；出口從存放區全部讀回來再 `iret`。切換 task 就是 Lisp 的 handler 改寫存放區再回傳 resume，不另外寫切換 task 的組合語言函式 | 2026-12-21，組員 1 定 |
| 9e | 存放區的格式和 OS 用的小函式 | 編號照 `rdreg`、`wrreg` 的暫存器編號（9 格，TVEC、CAUSE 兩格空著），每格一個 label（`rt.saved_sp`–`rt.saved_gb`）；`saved-ref`、`saved-set!` 取代 `saved-sp`、`set-saved-sp!`；另外 `enable-interrupts`、`use-os-globals`、`task-entry`；都放 `os/sys.asm` | 2026-12-21，組員 1 定 |
| 9f | 每個 task 的狀態存在哪裡 | v1 只有一個 task，不需要；到 X1 再定 | 2026-12-21，組員 1 定 |
| 10 | 一般程式怎麼掛 handler | 不用 handlers.asm 的 `set-trap-handler`（它直接寫 `rt.handlers`），改用 OS 提供的；OS 提供的怎麼做還沒定 | 2026-12-21，組員 1 定 |

### 1. OS 自己一段 stack

> **12/21**：第 7 題改用 handlers.asm 之後，`rt.dispatch` 在被中斷的程式的 stack 上呼叫 handler。同日第 9a 題定了：`rt.dispatch` 先換到 OS 的 stack 再呼叫 handler，這一題的做法照舊成立，只是換 stack 的程式在 `rt.dispatch` 裡。

中斷進來時 `SP` 還是彩虹貓的。OS 進來後先把彩虹貓的 `SP` 存起來，再用 `wrreg sp` 換到 OS 自己的 stack；要回彩虹貓時換回原本的 `SP`，再 `iret`。出錯的路也換到 OS 的 stack，只是不換回來。

為什麼：

- 組員 4 的 I/O 程式拿到的是一段乾淨、大小固定的 stack，不受彩虹貓用了多少影響，兩個人的程式可以分開測。
- 彩虹貓的 stack 不用替 handler 多留空間。
- 出錯時，`SP` 可能已經是壞的。換到 OS 的 stack 之後，顯示 `CAUSE` 的程式不會再寫到錯的地方。
- X1 切換 task 本來就要存下舊 task 的 `SP`、換成別的 `SP`，這一段之後可以接著用。

代價：

- 每次中斷多大約 6 條指令，進出各一次 `wrreg sp`。`wrreg sp` 會把 TOS cache 裡的值寫回舊的 stack，每次最多多寫一次記憶體。
- **換 stack 之前，還是會在舊的 stack 上寫一點東西**。SLM32 只能用 `wrreg sp` 設 `SP`，而 `wrreg sp` 要先把新的值放在 stack 上，所以進來後的第一個值（例如 `rdreg sp` 讀到的 `SP`）一定推在彩虹貓的 stack 上。加上 `wrreg sp` 寫回 cache，最多會在舊的 `SP` 附近寫幾個字。`SP` 壞掉時，這幾次寫入還是會寫到錯的地方。換過去以後就安全了。
- OS 的 stack 要佔一塊固定的主記憶體。

沒選的做法：

- **直接用彩虹貓的 stack**：handler 把東西推在彩虹貓的值上面，`iret` 前全部拿掉。最簡單、指令最少；但彩虹貓的 stack 要替 handler 留空間，I/O 程式能用多少 stack 要看彩虹貓，`SP` 壞掉時 handler 也跟著寫錯地方。
- **混用**：vblank 用彩虹貓的 stack，只有出錯的路換到 OS 的 stack。平常最快，出錯也安全，但兩條路寫法不一樣，X1 時還是要改成換 stack。

### 2. OS 的 stack 和變數都在前 64 KB 裡

- **OS 的 stack** 放在程式碼區（`0x0400`–`0xFEFF`）裡的一段，大約 1 KB 就夠。每次中斷用一條 `pushraw` 就能把它的位址放上 stack，再 `wrreg sp` 換過去。位址用 `.equ` 取名字就好，不用放進 `.hex`：stack 不需要初始值。
- **彩虹貓的 stack** 沿用 reset 時的 `SP`，從 `0x10000` 開始往上長。開機時不用換 `SP`。
- **OS 自己的變數**（存下的 `SP`、上一次按鈕的值）放在前 64 KB，用 `load_abs`、`store_abs` 存取。這兩條指令只帶 16 位元的位址，所以這一點沒有別的選擇。做法是在 OS 的 `.asm` 裡用 label 加 `.word` 放這些變數。`GB` 是彩虹貓的，OS 不用動它。

為什麼：每次中斷拿 OS stack 的位址只要一條 `pushraw`，開機也少換一次 `SP`。程式碼區有將近 63 KB，現在用不完，挖掉 1 KB 不影響。

代價：程式碼區少一塊，OS 的程式和其他程式要避開它。到 X1 有 4 個 task 時，各 task 的 stack 放在 `0x10000` 以上，OS 的 stack 不和它們放在一起。

沒選的做法：reset 時的 `0x10000` 那段給 OS，彩虹貓另外分一段。所有 stack 都在 `0x10000` 以上，比較整齊；但 `0x10000` 超過 16 位元，`pushraw` 放不下，要先存成 `.word` 再用 `load_abs` 讀，開機時也要幫彩虹貓換一次 `SP`。

確切的位置、大小和位址見第 2a–2c 題。

### 2a. OS 的 stack 上面留一段空隙

OS 的 stack 不緊貼 `0xFF00`，它的頂端和 `0xFF00` 之間留一段空隙，空隙裡不放程式也不放資料。

為什麼：OS v1 的 handler 每次做的事都一樣，用到的 stack 深度固定，可以在模擬器上量，大小也能抓寬，實際上幾乎不會用太多。萬一用太多，寫到的是空隙裡沒人用的記憶體，程式照常跑。

代價：用太多時看不出來。空隙要寫在文件裡，之後程式碼或資料長到那裡時會被悄悄蓋掉。

沒選的做法：**緊貼 `0xFF00`**。用太多時會先寫到 `LEDR`、再寫到七段，板子上一眼看得出來；但一出事就同時亂動 LED、七段，用得更多還會寫到「目前 task」和「請交換」，燈亂亮也容易被誤認成彩虹貓或「已停機」那顆燈的問題。

### 2b. OS 的 stack 1 KB

粗估 OS v1 每次中斷用 100–200 bytes：進 trap 時返回位址存在 `EPC`，不推上 stack；handler 呼叫 I/O 程式，可能再往下 2–3 層，每層一個 16 bytes 的 frame header 加上參數、local 和暫存的值，大約 30–50 bytes。這是估計，I/O 程式是組員 4 寫的，第 5 題定了、程式寫出來後要在模擬器上量。

為什麼：1 KB 大約是估計值的 5 倍，I/O 程式比預想的深也夠。位址和大小用 `.equ` 定，X1 要加大時改常數就好，不用現在替 X1 預留。

代價：程式碼區少 1 KB。程式碼區還要放 OS、彩虹貓的程式和圖塊資料，圖塊資料多大還不知道。

沒選的做法：**4 KB**，先替 X1 的排程器和 GC 留位置，到 X1 位址不用動；但 v1 用不到的 3 KB 先從程式碼區扣掉，而且 GC 要多深要等 GC 的做法定了才知道。

### 2c. OS 的 stack 在 `0xF800`–`0xFBFF`

> **12/21**：handlers.asm 的程式碼從 `0x204` 開始，不是這裡寫的 `0x0400`（第 7 題），還沒定。

- OS 的 stack 是 `0xF800`–`0xFBFF`。`SP` 指下一個空格、往高位址長，所以換到 OS 的 stack 時 `SP` 設成 `0xF800`，用 `.equ` 取名字，中斷時用 `pushraw` 推它（`pushraw` 把 16 位元 zero-extend，`0xF800` 不會變成負數）。
- 空隙是 `0xFC00`–`0xFEFF`，768 bytes，不放程式也不放資料。
- 程式碼和資料（OS、彩虹貓、圖塊資料）只能放在 `0x0400`–`0xF7FF`。assembler 不檢查這件事，組譯完要看最後的位址有沒有超過。（12/21 改：上限變成 `0xF3FF`，`0xF400`–`0xF7FF` 給 OS 的 heap，見 3b。）

為什麼：兩端都對齊 1 KB，位址好記。stack 多用了將近 3/4 個 stack 也還在空隙裡。

代價：程式碼區比空隙 256 bytes 的放法少 512 bytes，約 1%。圖塊資料放不下時再縮小空隙，改 `.equ` 就好。

沒選的做法：**`0xFA00`–`0xFDFF`，空隙 256 bytes**。程式碼區多 512 bytes，但可以多用的空間只有 64 個字。

### 3. 開機經過一次 trap，和切換 task 共用 `rt.dispatch` 的出口

2026-12-21 組員 1 改（12/16 的做法在這一節後半）。開機的路是：

1. reset → handlers.asm 第 0 格 `jmp lisp.start` → `bootstrap.asm` 設好 OS 的 `HP`、`HL`（3b、3d）。
2. OS 的 lispc 起始程式：`wrreg gb`、`call 名字.init`，再 `call` OS 的 `main`。這一路都用 reset 時的 stack，從 `0x10000` 開始（3f）。
3. OS 的 `main` 掛好 vblank（第 16 格）和系統呼叫（第 128 格）的 handler，再執行 `trap user`，用一個 OS 內部用的「開始第一個 task」編號。
4. 第 128 格的 handler 認出這個編號，把彩虹貓的起始狀態寫進 `rt.dispatch` 的存放區（9c）：`SP` = `0x10000`、`FP` = 0、`ENV` = 0、`HP` 和 `HL` = task 自己的一段（3c）、`EPC` = 彩虹貓的起點；再打開 IE，回傳 0（resume）。`rt.dispatch` 的出口從存放區把這些讀回暫存器，再 `iret`。`GB` 照 3a 由彩虹貓自己設，存放區那格寫什麼都可以。
5. vblank 平常也走同一條出口：handler 沒改存放區，讀回來的就是被中斷時的值。到 X1，要切換 task 時 vblank 的 handler 把存放區存進目前 task 的狀態，再把下一個 task 的狀態寫進存放區，回傳 resume。

> **12/21 第二次改（9c）**：原本第 4 步是「呼叫一個不會回來的組合語言函式，寫好狀態再 `iret`」。9c 改成出口從存放區讀回全部暫存器之後，就不需要這個函式了。下面「為什麼要用組合語言函式」那段是原本的理由，留著說明為什麼出口要自己寫回 `FP`、`ENV`。

為什麼要經過一次 trap：開機時不在 trap 裡（`in_trap` = 0）。如果在一般模式下打開 IE 再 `iret`，兩條指令中間只要有 vblank 待處理，中斷就會進來，`EPC` 被蓋成那條 `iret` 自己；handler 回去後再執行那條 `iret`，`PC` = `EPC` 跳回自己，卡死。先寫 IE 或先寫 `EPC` 都一樣，最後一次寫 `EPC` 到 `iret` 之間一定有空檔。12/16 的做法也有這個空檔。在 trap 裡（`in_trap` = 1）打開 IE，中斷會等到 `iret` 清掉 `in_trap`、跳到彩虹貓的第一條之後才進來，`EPC` 是對的。這就是下面提到的 FreeRTOS 的做法。

為什麼原本要用組合語言函式（9c 之後改成出口自己寫回）：handler 從 `rt.dispatch` 正常回傳時，`ret` 會把 `FP`、`ENV` 換回 OS 開機時的值，彩虹貓拿到的 `FP` 不是 0（spec：OS 啟動新 task 時把 `FP` 設成 0）。Lisp 的 handler 也不能自己 `wrreg fp`，會弄壞自己的 frame。

為什麼開機留在 `0x10000`（3f）：`bootstrap.asm` 不用多換一次 stack。交接時 `SP` 重新設成 `0x10000`，OS 開機留下的 frame 直接丟掉；OS 的 `main` 不會再回來。代價是開機時 OS 用的 stack 和彩虹貓之後用的是同一段，開機時在那裡留下的值，彩虹貓不能當成初始值。沒選的做法是讓 `bootstrap.asm` 先換到 OS 的 stack（`0xF800`）：開機和 handler 用同一段 stack 比較一致，但 `bootstrap.asm` 多幾條指令，而且第 128 格的 handler 進來時 `rt.dispatch` 會從 `0xF800` 重新開始，蓋掉開機時的 frame（反正也用不到了）。

下面 12/16 的理由 2（啟動新程式和回到被中斷的程式走同一條路）照樣成立，「同一條路」是 `rt.dispatch` 的出口（9c）：開機就是「切換到 task 0」，X1 的排程器不用分新的還是舊的 task。

代價：

- 系統呼叫的 handler 要認得一個 OS 內部用的編號，程式呼叫到它時怎麼辦，還沒定（3g）。
- Lisp 的 handler 要拿到彩虹貓起點的位址，Lisp 沒有讀 label 的寫法，要一個用 `extern` 呼叫的組合語言小函式回傳它（9e）。打開 IE 也要一個小函式（`wrreg status`，9e）。
- 開機多走一次 trap，只有一次，不影響。

沒選的做法：OS 的 `main` 直接寫好暫存器再 `iret`，不經過 trap。少一次 trap、不用內部編號；但就是上面那個打開 IE 和 `iret` 之間的空檔。

#### 12/16 的做法（12/21 改掉）

第 1 題定了 handler 的出口：把存下來的彩虹貓 `SP` 讀回來，`wrreg sp` 換回去，再 `iret`。開機時 OS 把彩虹貓的起始狀態寫進同樣的地方，再跳到出口那一段：

- 存下來的 `SP` 那個變數寫成 `0x10000`，也就是彩虹貓 stack 的起點（第 2 題）。
- `EPC` 寫成彩虹貓的起點，例如 `nyan.main`。OS 和彩虹貓的 `.asm` 一起交給 assembler，共用一份 label 表，所以 OS 可以直接用這個 label（見 [assembler.md](assembler.md) 的「多個檔案怎麼合成一份」）。
- 開機時不在 trap 裡。照規格檔 v0.2.4 第 5 點，不在 trap 裡執行 `iret` 不檢查，等於跳到 `EPC`，所以出口那段開機時也能用。
- `iret` 不會打開中斷，IE 要另外用 `wrreg status` 打開。

為什麼：主流的 OS 都這樣啟動第一支程式。xv6（RISC-V）把起點寫進 trapframe 的 `epc`，再走一般「從 trap 回到使用者程式」的路，用 `sret` 跳過去；Linux 在 x86 上也是把起點填進保存的暫存器，再用 `iret` 回去；FreeRTOS 在 ARM Cortex-M 上故意觸發一次 `svc`，用例外返回進入第一個 task。它們這樣做有兩個理由：

1. 這些 CPU 從 kernel 模式進到使用者模式，只能靠 trap 返回。SLM32 沒有權限模式，這個理由對我們不成立。
2. 啟動新程式和回到被中斷的程式走同一條路。新程式只是「還沒跑過的程式」，OS 把它的狀態寫成和「被中斷時存下來的狀態」一樣的格式，交給同一段恢復狀態的程式。這段程式只要寫一次、測一次，X1 的排程器也不用分新的還是舊的 task。我們選 C 是為了這一點。

代價：開機程式要知道 handler 出口的位置和它用到的變數，兩段程式綁在一起；讀程式的人要知道「開機是跳進中斷的後半段」。

沒選的做法：

- **直接 `jmp nyan.main`**：一條指令，最簡單，兩段程式沒有關聯；但 X1 啟動 task 要另外寫。
- **自己寫 `EPC` 再 `iret`，不共用出口**：和 X1 一樣用 `iret` 進入，但恢復 `SP` 的那段在開機和 handler 各寫一份。

### 3a. 開機時設的暫存器

規格檔只定了 reset 後的 `PC`、`SP`、`FP`、IE、`in_trap`。`HP`、`HL`、`ENV`、`GB` 要由程式自己設：`sysreg.v` 雖然 reset 成 0，但規格檔沒有保證，模擬器和之後改的硬體不一定一樣。

| 暫存器 | 誰設 | 值 | 為什麼 |
| --- | --- | --- | --- |
| `HP`、`HL` | OS | 都是 0（12/21 改：OS 先用自己的一段，交給 task 前換成 task 的一段，見 3b、3c） | 彩虹貓不用 heap。萬一配置記憶體，`HP + 大小 > HL`，馬上觸發 HEAP_FULL，走出錯的路顯示 `CAUSE`。12/22 的 CPU 上配置指令本來就是 UNIMPL，差別只在模擬器上 |
| `ENV` | OS | 0，就是 NIL | 用到 `ldenv`、`stenv` 會觸發 TYPE_ERROR |
| `GB` | 彩虹貓自己 | 彩虹貓的全域區 | OS 不用知道彩虹貓的資料放在哪裡，由組員 2 自己決定。主流的做法也是這樣：RISC-V 的 `gp` 是程式自己的啟動碼設的，不是 OS。到 X1，OS 切換 task 時本來就要存、讀每個 task 的 `GB`，第一次切換時存下來的就是程式自己設的值 |

代價：`GB` 在彩虹貓設好之前沒有意義。彩虹貓設 `GB` 之前就進了 vblank 中斷也沒關係，因為 OS 不用 `GB`（第 2 題）。

沒選的做法：OS 開機時用約定好的 label（例如 `nyan.globals`）設 `GB`。程式的第一條指令執行時所有狀態都已經準備好，和第 3 題的想法一致；但每支程式都要提供這個固定名字的 label，不用全域變數的程式也一樣，名字還要全組講好。

### 3b. OS 自己的 heap：`0xF400`–`0xF7FF`

2026-12-21 組員 1 定：OS 的 heap 是 `0xF400`–`0xF7FF`，1 KB，緊貼在 OS 的 stack（`0xF800`，第 2c 題）下面。OS 一開始就把 `HP` 設成 `0xF400`、`HL` 設成 `0xF800`，之後才做任何配置。

為什麼：

- Lisp 的 handler 是 closure，掛之前要 `makeclosure`（頂層函式當值、`lambda` 都是），要配置記憶體（第 9 題）。第 3a 題原本把 `HP`、`HL` 設成 0，第一次配置就 HEAP_FULL，這時還沒有 handler，CPU 停在 `rt.trap.halt`。
- 放在前 64 KB，和第 2 題「OS 的東西都在前 64 KB」一致，兩個位址都在 16 位元內，用 `pushraw` 就推得上去。
- OS 開機要配置的只有幾個 handler 的 closure，一個 8 bytes，1 KB 很夠。trap 裡的 Lisp 不能配置記憶體（第 9 題），所以 OS 的 heap 只在開機時用，不需要 GC。

代價：

- 程式碼區的上限從 `0xF7FF` 降到 `0xF3FF`，少 1 KB。
- 「一開始」要早於 OS 的 Lisp 程式第一次配置。lispc 的起始程式是 `pushraw 名字.globals`、`wrreg gb`、`call 名字.init`，全域變數的初始值（例如 `(define h (lambda ...))`）在 `init` 裡就會配置，所以 `HP`、`HL` 要在 `init` 之前設好。起始程式不設 `HP`、`HL`，所以由 `bootstrap.asm` 先設（3d）。
- OS 的 heap 滿了不會有人收：開機後 OS 不該再配置，用到 1 KB 以上就是 bug，會在開機時 HEAP_FULL。

沒選的做法：

- **`0x14000`–`0x17FFF`（16 KB），和 lispc 的測試、IDE 一樣**：模擬器上不用另外記；但位址超過 16 位元，要先存成 `.word` 再讀，task 的 stack 從 `0x10000` 長到 16 KB 就會撞上。
- **主記憶體最後 1 KB**：不佔程式碼區，離 task 的 stack 最遠；但位址超過 16 位元，主記憶體實際多大也要等 fitter report。

### 3c. task 另外一段 heap

2026-12-21 組員 1 定：OS 開機設好自己的 heap、掛好 handler 之後，交給 task 前把 `HP`、`HL` 換成 task 自己的一段。位址和大小還沒定（3e）。

為什麼：

- OS 的 closure 和 task 的物件分開，task 配置記憶體不會用掉 OS 的 1 KB，到 X1 加 GC 時也不用分辨哪些是 OS 的。
- 和 X1「每個 task 有自己的 heap」（[spec.md](spec.md)：切換 task 要換 `HP`、`HL`）一樣，v1 就照這個樣子做。

代價：現在就要再定一段位址。彩虹貓不用 heap，v1 這一段其實用不到；不用 heap 的 task 可以給一段空的（`HP` = `HL`），配置時一樣 HEAP_FULL。

沒選的做法：

- **交給 task 前設回 0（第 3a 題原本的做法）**：task 照舊沒有 heap，一配置就 HEAP_FULL；但 task 要用 `cons`、`lambda` 時還是要改。
- **task 共用 OS 的 heap**：不用多定位址；但 OS 的 closure 和 task 的物件混在一起，1 KB 也不夠 task 用。

### 3d. `bootstrap.asm` 在 OS 的程式之前設好 `HP`、`HL`

2026-12-21 組員 1 定：組譯順序是 `handlers.asm`、`bootstrap.asm`、OS 的程式（`os.asm`），再接其他程式。reset 跳到 `lisp.start`，也就是 handlers.asm 的結尾，正好落在 `bootstrap.asm` 的第一條。`bootstrap.asm` 設好 OS 的 `HP`、`HL`（3b），不用 `jmp`，直接往下接到 OS 的起始程式（`pushraw 名字.globals`、`wrreg gb`、`call 名字.init`）。

> **12/22**：組員 1 決定把 `rt.trap.halt` 查的七段碼表拆到 `tools/lispc/rt/hex7seg.asm`。它排在最後面，所以順序是 `handlers.asm`、`bootstrap.asm`、`os.asm`、其他程式、`hex7seg.asm`。它不能緊接在 handlers.asm 後面，因為 `lisp.start` 那裡要是 `bootstrap.asm` 的第一條。

為什麼：lispc 的起始程式不設 `HP`、`HL`，但 OS 的全域變數初始值在 `init` 裡就可能配置記憶體，所以一定要有東西在它之前執行。放一個組合語言檔不用改 lispc 的起始程式，也不用改 handlers.asm（沒有 OS 的 Lisp 程式不需要設 `HP`、`HL`）。

代價：

- 組譯順序多一個要記的檔案，順序錯了不會報錯：`bootstrap.asm` 排到 OS 的程式後面，`lisp.start` 就落在 OS 的起始程式上，`HP`、`HL` 沒設，第一次配置才 HEAP_FULL。
- `bootstrap.asm` 結尾不能有別的東西，要剛好接到下一個檔案。
- IDE 的 Lisp build 現在固定是 handlers.asm、Lisp 的輸出、其他組合語言檔，`bootstrap.asm` 排不到 Lisp 的輸出前面。在 IDE 裡跑 OS 時要改 IDE 的順序。

沒選的做法：

- **改 lispc 的起始程式，在 `init` 之前設 `HP`、`HL`**：不用多一個檔案；但 heap 的位址要讓 compiler 知道，沒有 OS 的程式也會被設。
- **寫進 handlers.asm**：只有一個檔案；但沒有 OS 的 Lisp 程式（測試、IDE）也會用到 OS 的 heap 位址。

### 3g. 「開始第一個 task」用編號 −1，只在開機時有效

2026-12-21 組員 1 定：第 3 題開機時用的 `trap user` 編號是 −1。負數保留給 OS 內部用，程式用的編號從 0 開始（8b 的表）。它不帶參數，也不會回來。OS 用一個全域變數記「第一個 task 已經開始了」；開始之後再收到 −1，就當成不認得的編號，照 8c 走出錯的路（七段顯示 `80` 加上位址）。

- 系統呼叫的 handler 要讀這個 OS 的全域變數，照 9b 要先把 `GB` 換成 OS 的。開機時 `GB` 本來就是 OS 的，但之後彩虹貓呼叫系統呼叫時是彩虹貓的。
- 到 X1，其他 task 的狀態在開機時先寫好，之後由 vblank 切過去，「開始」只發生一次，所以不用參數。

為什麼：程式呼叫 −1 時不會把 task 0 從頭再開一次，錯了馬上看得出來。

代價：系統呼叫的 handler 多一個全域變數和一次 `GB` 的切換。

沒選的做法：

- **不擋**：最簡單；但程式呼叫 −1 就會把 task 0 從頭再開一次，很難查。
- **檢查 `EPC`**：OS 開機時用一段專用的 `trap user`，handler 看 `EPC` 是不是那個位置。不用全域變數；但 handler 要寫死一個 label 的位址。

### 3h. OS 的檔案放在 `os/`

2026-12-21 組員 1 定：`bootstrap.asm`、OS 的程式（第 3d 題的 `os.asm`）、8f 的小函式放在 repo 的 `os/`。handlers.asm 留在 `tools/lispc/rt/`，因為沒有 OS 的 Lisp 程式（lispc 的測試、IDE）也要用；8g 的包裝放 `tools/lispc/rt/syscall.asm`（8h）。

### 4. 出錯之後 `halt`

> **12/21**：第 7 題改用 handlers.asm 之後，出錯的路改成 `rt.trap.halt`，見第 4a–4c 題。停機的做法（`halt`）不變。

彩虹貓觸發 vblank 以外的 trap（包括 UNIMPL）時，OS 換到自己的 stack（第 1 題），在七段顯示 `CAUSE`，然後執行 `halt`。CPU 停下來，「已停機」那顆 LED 亮（[interfaces.md](interfaces.md) 的 I4），七段停在 `CAUSE`。

進出錯的路時 CPU 已經在 trap 裡（`in_trap` = 1），vblank 中斷本來就進不來，所以不管停機還是空轉，按鈕都不會再有反應。兩種做法的差別只在下面這幾點。

為什麼：

- 模擬器碰到 `halt` 會印出最後的狀態，然後正常結束。OS 出錯的測試可以和 CPU 的指令測試一樣，用 `expect:` 比 `CAUSE`、七段和 stack，`check.py` 的 `end: halt` 寫法可以直接用。

代價：

- 「已停機」的燈分不出兩種情況：OS 顯示完 `CAUSE` 才停，和出錯的路自己又出錯（巢狀錯誤，CPU 自己停）。要看七段：前者是正確的 `CAUSE`，後者還是出錯前的舊值。
- 到 X1，一個 task 出錯就會停掉整台機器。要改成只結束那個 task，出錯的路要重寫。

沒選的做法：一直空轉。「已停機」的燈只代表巢狀錯誤，從 LED 就分得出來，X1 也比較好改成只結束那個 task；但模擬器不會自己停，只會跑到 `--max-steps` 的上限、以非 0 的狀態碼結束，出錯的測試要另外處理。

### 4a. 出錯的路是 `rt.trap.halt`

2026-12-21 組員 1 定：`rt.trap.halt` 用組合語言把 `CAUSE` 和 `EPC` 寫進七段（4b），再 `halt`。OS v1 不替第 1–9 格掛出錯的 handler：沒掛 handler 的 trap、handler 回傳 abort，都會走到這裡。

為什麼：

- 一個地方就蓋到兩種情況：開機時（`bootstrap.asm`、OS 的 `init`，handler 還沒掛上）出錯，和開機後沒掛 handler 的 trap。掛一個出錯的 Lisp handler 去顯示，蓋不到開機時的情況。
- handler 回傳 abort 之後還是會走到 `rt.trap.halt`。如果 handler 和 `rt.trap.halt` 都寫七段，後寫的會蓋掉先寫的。只在一個地方寫就不會。
- OS v1 要掛的 handler 只剩 vblank（第 16 格）和系統呼叫（第 128 格），7b 跟著變小。

代價：

- `rt.trap.halt` 在 handlers.asm 裡，沒有 OS 的 Lisp 程式（lispc 的測試、IDE）停機時也會寫七段。七段是 I/O 暫存器，寫了沒有壞處；IDE 的七段面板看得到。
- 寫七段的程式在 trap 裡：只能用組合語言或第 9 題那部分 Lisp，不能用 `fxdiv`、`fxmod`（`[opt]`）。

沒選的做法：OS 替第 1–9 格掛一個出錯的 Lisp handler，在 handler 裡顯示。可以用 Lisp 寫，也能交給組員 4 的七段程式；但蓋不到開機時出錯，`rt.trap.halt` 還是要另外處理。

### 4b. 七段 6 位全用：cause 加 `EPC`，十六進位

2026-12-21 組員 1 定：停機時 6 位七段都給 OS。cause 用 2 位十六進位，`EPC` 的低 16 位元用 4 位十六進位。Claude 的提案是左邊 2 位（`HEX5`、`HEX4`）放 cause、右邊 4 位（`HEX3`–`HEX0`）放 `EPC`，要負責人確認。例如 DIV_ZERO 在 `0x1234` 顯示 `03 1234`，`trap user` 顯示 `80`。

- 硬體 fault 的 `EPC` 是出錯的那條指令；`trap user` 和中斷的 `EPC` 是下一條（規格檔「Trap 總則」）。
- 程式碼只放在 `0x0400`–`0xF3FF`（第 2c 題），所以 `EPC` 的低 16 位元就是完整的位址。
- 每一位要查一張 16 格的段碼表（`HEX` 暫存器是每一段的亮滅，0 是亮，[interfaces.md](interfaces.md)），`b`、`d` 用小寫才分得出 `8`、`0`。
- 小數點（bit 7）不亮，段碼表每一格的 bit 7 都是 1（2026-12-22 組員 1 定）。

為什麼：

- 十六進位只要移位、遮罩和查表，不用除法。`fxdiv`、`fxmod` 是 `[opt]` 指令，在 trap 裡用就停機。
- 上板時直接看到出錯的位址，對照組譯出來的位址就知道是哪一條指令，不用接模擬器。

代價：

- 要會看十六進位：`trap user` 顯示 `80`，不是 `128`。
- 停機時 6 位七段全歸 OS。平常七段怎麼分（第 6 題）不受影響，因為停機後彩虹貓不會再寫七段。

沒選的做法：

- **十六進位只顯示 cause（2 位）**：程式最短；但上板時看不到出錯的位址。
- **十進位 3 位**：直接看得懂；但沒有除法，要用減法迴圈，程式比較長；spec 把「七段的二進位轉十進位」列為組員 4 的 I/O 程式，還要想停機的路要不要呼叫它（第 5 題）。

### 4c. handler 自己出錯：接受，不加 LED

2026-12-21 組員 1 定：Lisp handler 在 trap 裡出錯是巢狀錯誤，CPU 硬體直接停機（`CAUSE` 是第二次出錯的值，`EPC` 是第一次的），軟體沒有機會寫七段。接受這個情況：「已停機」的燈（[interfaces.md](interfaces.md) 的 Q13）亮，七段停在舊的值，就知道是死在 handler 裡；七段是正確的 cause 和 `EPC`，就是走了 `rt.trap.halt`。

為什麼：

- 這種錯靠預防：handler 只能用第 9 題那部分 Lisp，在模擬器上用 `emu --min` 測。模擬器碰到巢狀錯誤會印出 `CAUSE`、`EPC`，狀態碼 1，除錯不靠七段。
- 第 4 題原本就寫了這個代價（「已停機」的燈分不出兩種情況，要看七段）。

代價：上板時如果剛好在 handler 裡出錯，七段的舊值可能看起來像正常的顯示，要記得先看七段是不是 cause 加位址的樣子。

沒選的做法：

- **用一顆 LED 標「正在 handler 裡」**：`rt.dispatch` 進來時點亮、`iret` 前熄掉，停機時亮著就是死在 handler 裡。每次 trap 多兩次寫入；`LEDR` 只能寫，OS 要自己留一份副本，用哪一顆也要等第 6 題。上板真的需要時再加。
- **`rt.dispatch` 一進來就把 cause 寫進七段**：vblank 每秒 60 次，會一直蓋掉平常的顯示。

### 7. 進入點表用 `handlers.asm`

2026-12-21 組員 1 改：OS v1 不自己寫進入點表，改用 `tools/lispc/rt/handlers.asm`。這個檔案也是沒有 OS 的 Lisp 程式（lispc 的測試、IDE）用的進入點表，一律放在組譯輸入的第一個，從位址 0 開始。內容見它開頭的說明，這裡只寫和 OS 有關的部分：

| 格 | cause | 位址 | 放什麼 |
| --- | --- | --- | --- |
| 0 | reset | `0x000` | `jmp lisp.start`：`lisp.start` 是 handlers.asm 的結尾，也就是組譯時接在它後面的第一個檔案的開頭 |
| 1–128 | 全部，包括保留的格子 | `0x004`–`0x200` | 都 `jmp rt.dispatch` |

`rt.dispatch` 讀 `CAUSE`，到 `rt.handlers`（129 格，一開始全是 NIL）查那個 cause 有沒有掛 handler：

- 沒有掛：停在 `rt.trap.halt`，stack 頂端是 cause、下面是 epc（都是 FIXNUM）。
- 有掛：用 `callc` 呼叫 `(handler cause epc)`，handler 是 closure。回傳 0 是 resume（`iret` 回到 `EPC`）；回傳 1 是 skip，只對硬體 fault（cause < 16）把 `EPC` 加 4，對 `trap user` 和中斷跟 0 一樣；其他值（包括不是 FIXNUM 的）是 abort，和沒有掛一樣停在 `rt.trap.halt`。
- handler 用 `rt.set_trap_handler`（Lisp 的 `set-trap-handler`）掛上去，回傳原本掛著的那一個。
- handler 執行時 `in_trap` = 1，裡面再出錯就是巢狀錯誤，CPU 直接停機。

所以 OS v1 的三條路（出錯、vblank、系統呼叫）是：出錯走 `rt.trap.halt`，第 1–9 格不掛 handler（第 4a 題）；第 16 格掛 vblank handler，第 128 格掛系統呼叫的入口。這兩個在什麼時候掛，還沒定（7b）。

為什麼：Lisp 程式不管有沒有 OS 都用同一份進入點表和同一套掛 handler 的方法，lispc、測試和 IDE 只有一種版面。

12/16 原本的做法（沒選了）：OS 自己寫進入點表，第 0 格 `jmp` 到開機程式，第 1–9 格 `jmp` 到同一條出錯的路（出錯的路讀 `CAUSE` 來顯示），第 16 格到 vblank handler，第 128 格到系統呼叫的入口，其他格子留 assembler 填的 `halt`；程式碼照 spec 的記憶體配置從 `0x400` 開始。第 1–9 格一定要填的理由仍然成立：空著的話出錯時 CPU 直接停在那一格，七段沒有顯示 `CAUSE`，N5 的驗收條件過不了。改用 handlers.asm 之後，這件事由 `rt.trap.halt` 負責（第 4a 題）。

受影響、還沒定的地方：

- **程式碼的起點**：handlers.asm 的 `rt.dispatch` 緊接在第 128 格後面，從 `0x204` 開始，不是 [spec.md](spec.md) 和 [interfaces.md](interfaces.md) 記憶體配置寫的 `0x400`。要嘛 handlers.asm 改成從 `0x400` 開始放程式碼，要嘛改 spec；改 spec 要全組同意。
- **第 1 題（OS 自己一段 stack）**：`rt.dispatch` 在被中斷的程式的 stack 上 `callc` handler，不會換 stack。12/21 第 9a 題定了要換到 OS 的 stack，`rt.dispatch` 要跟著改。
- **第 3 題（開機）**：reset 跳到 `lisp.start`，也就是接在 handlers.asm 後面的那個檔案。OS 的開機程式要排在那裡，或改成別的接法。12/21 第 3 題、第 3d 題定了：那裡放 `bootstrap.asm`，開機經過一次 `trap user` 交給彩虹貓。
- **第 4 題（出錯之後）**：`rt.trap.halt` 現在只有 `halt`，七段沒有顯示 `CAUSE`（檔案裡留了註解說之後加在那裡）。12/21 第 4a–4c 題定了：`rt.trap.halt` 顯示 cause 和 `EPC`。
- **第 8 題（系統呼叫）**：`trap user` 會到第 128 格掛的 handler，handler 只拿到 `(cause epc)`，編號和參數還在呼叫者的 stack 上，在 `rt.dispatch` 推的值下面（8a）。12/21 第 8e–8g 題定了怎麼讀。

### 8. `trap user` 是系統呼叫的入口

> **12/21**：第 7 題改用 handlers.asm 之後，系統呼叫的入口是第 128 格掛的 handler。8a 的規則照舊（編號在存下的 `SP` − 4，參數往下），Lisp 的 handler 怎麼讀寫見第 8e–8g 題。

第 128 格 `jmp` 到一段系統呼叫的程式，不當成錯誤。`trap user` 會設 `CAUSE` = 128、`EPC` = 下一條指令，所以處理完用 `iret` 就回到 `trap` 後面那一條。和其他進入點一樣，進來後先換到 OS 的 stack（第 1 題）。

為什麼：入口和進出的寫法先定好，X1 要加系統呼叫（例如讓 task 主動交出 CPU）時直接往裡面加，不用改進入點和 handler 的骨架。主流的 CPU 也是這樣：Linux 在 RISC-V 上用 `ecall`、在 x86 上用 `syscall` 進 kernel。

代價：OS v1 只有彩虹貓，彩虹貓等交換是自己讀記號（[interfaces.md](interfaces.md) 的 P6），v1 沒有程式真的需要系統呼叫。呼叫規則現在就要定、要測，12/22 前多一塊工作。

沒選的做法：

- **當成錯誤**：第 128 格也跳到出錯的路，七段顯示 128 後 `halt`。不用多寫，誤用 `trap` 馬上看得出來；但 X1 要用時再設計、改這一格。
- **直接 `iret`，當作什麼都沒發生**：誤用 `trap` 會被默默吞掉，很難查。

### 8a. 編號和參數放在呼叫者的 stack 上

`trap` 只收 cause 的名字，指令裡帶不了編號，所以編號和參數都放在呼叫者自己的 stack 上：

- **呼叫的一方**：先推參數，最後推編號，再 `trap user`。回來時參數和編號都已經拿掉，回傳值（如果有）放在原本的位置。寫成 stack 的樣子是 `... a1 a2 n -- ... r`，和呼叫函式差不多。
- **OS 這邊**：進來時存下呼叫者的 `SP`、換到 OS 的 stack（第 1 題）；換 stack 的 `wrreg sp` 會把 TOS cache 寫回記憶體。所以編號在「存下的 `SP` − 4」，參數往下是 `− 8`、`− 12`……。呼叫者的 stack 在 `0x10000` 以上，`load_abs` 碰不到，要先算出位址再用 `load_32` 讀。要回傳時，把結果寫進參數原本的位置，再把存下的 `SP` 往回調，出口恢復 `SP` 時就生效了。

為什麼：每個 task 用自己的 stack，到 X1 多工時 task 之間不會互相干擾。主流的做法也一樣：Linux 在 RISC-V 上用暫存器傳編號（`a7`）和參數（`a0`–`a5`），對堆疊機來說，operand stack 就是暫存器。

代價：OS 要算位址、用 `load_32` 和 `store_32` 讀寫呼叫者的 stack，每次呼叫多十幾條指令。

沒選的做法：OS 在前 64 KB 留固定的變數（編號、參數、回傳值），呼叫的一方用 `store_abs` 寫、`load_abs` 讀。兩邊都最簡單，但到 X1 會出錯：task A 寫完參數、還沒 `trap` 就被 vblank 切到 task B，B 也寫同一組變數，A 回來 `trap` 時拿到的是 B 的參數。要避免就得讓呼叫的一方自己關中斷，每支程式都能動 IE。

### 8e. 存下的 `SP` 放在固定的變數

2026-12-21 組員 1 定：`rt.dispatch` 換到 OS 的 stack 之前（9a），把被中斷的 task 的 `SP` 存進前 64 KB 的一個固定變數（第 2 題，用 `store_abs`）。9c 定了這個變數是 handlers.asm 裡的 label（例如 `rt.saved_sp`），是存放區的一格。Lisp 的 handler 透過 8f 的小函式讀它、改它。resume 的出口從這個變數讀回 `SP` 再 `iret`，所以 handler 改了它就會生效，例如系統呼叫拿掉參數、放上回傳值之後把它往回調。

- 換 stack 的 `wrreg sp` 會把 TOS cache 寫回記憶體，所以 handler 讀得到呼叫者 stack 上最上面的值：編號在「存下的 `SP` − 4」，參數往下是 − 8、− 12……（8a）。
- 位址在 `0x10000` 以下，換成 FIXNUM 不會溢位，Lisp 拿到的是一般的整數。

為什麼：handler 的介面維持 `(cause epc)`，不用存下的 `SP` 的 handler 什麼都不用做；`rt.dispatch` 本來就要存 `SP`（9a），只是把位置定下來。

代價：所有 handler 共用一格，靠 `in_trap` = 1 時不會再有 trap 進來，才不會被蓋掉。

沒選的做法：`rt.dispatch` 把存下的 `SP` 當第三個參數傳給 handler，變成 `(handler cause epc sp)`。每個 handler 直接拿得到；但所有 handler 的介面和 `rt_handlers.rs` 的測試都要改，handler 要改 `SP` 時還是要一個寫回去的方法。

### 8f. 讀寫 tagged 的值：通用的組合語言小函式

2026-12-21 組員 1 定：Lisp 的 `mem-ref`、`mem-set!` 處理的是 raw 數字（`load_32` 後 `rawfix`、寫之前 `fixraw`，[codegen.md](lispc/codegen.md)「直接讀寫記憶體」），讀到 FIXNUM 7 會變成 56，`#nil`、closure 的 pointer 會變成沒有意義的數字，高位元有值時還會 OVERFLOW（在 trap 裡就停機）。所以另外用組合語言寫幾個小函式，用 `extern` 呼叫，介面是通用的：

| 做什麼 | 說明 |
| --- | --- |
| 讀存下的 `SP` | 回傳 FIXNUM 的位址（9c 之後改成讀存放區的任一格，見 9e） |
| 改存下的 `SP` | 參數是 FIXNUM 的位址（9c 之後改成改存放區的任一格，見 9e） |
| 讀某個位址上的 tagged 字 | `load_32`，不做 `rawfix`，值原封不動交給 Lisp |
| 寫某個位址上的 tagged 字 | `store_32`，不做 `fixraw` |

名字和檔案見第 8h 題。

為什麼通用：系統呼叫讀參數、寫回傳值用得到，之後 UNIMPL 的 handler 讀被中斷的 stack 上的運算元、寫回結果也用得到，不用各寫一套。

代價：

- 每讀寫一次多一次 `call` 和 `ret`。
- 讀寫哪個位址由 handler 自己算，算錯不會有人擋：位址沒對齊會觸發 ALIGNMENT，在 trap 裡就停機。
- 讀出來的值如果是 pointer，在 trap 裡不會碰到 GC，沒問題；但不能存到 handler 以外的地方再拿出來用，到 X1 有 GC 時那個物件可能已經搬走。

沒選的做法：

- **只給系統呼叫用的介面**（「讀第 i 個參數」「拿掉 k 格、放上回傳值」）：handler 寫起來比較短；但 UNIMPL 要另外一套。
- **lispc 加內建運算**：比較快，不用 `call`；但要改 compiler，可以等真的嫌慢再做。

### 8g. 呼叫的一方用通用的包裝

2026-12-21 組員 1 定：Lisp 沒有 `trap` 的寫法，所以系統呼叫用組合語言的包裝，用 `extern` 宣告。包裝是通用的：編號當第一個參數，例如 `(syscall n a b)`。包裝用 `ldarg` 把參數照 8a 的順序推上去、最後推編號、`trap user`，回來後 `ret` 剩下的回傳值。`extern` 的參數個數是固定的，所以照參數個數分幾個（0 個、1 個、2 個……），名字和要做到幾個參數見第 8h 題。

為什麼：加新的系統呼叫不用多寫組合語言，只要在 OS 的 handler 裡認得新的編號。

代價：

- 呼叫的一方要自己記編號，寫錯編號要到執行時才走出錯的路（8c）。可以在 Lisp 裡另外包一層有名字的函式，例如 `(define (yield) (syscall0 0))`。
- `ret` 一定要有一個回傳值，所以每個系統呼叫都要剛好留一個值。8b 的 `yield` 寫的是「沒有回傳值」，要改成留一個值（例如 `#nil`），還沒定（8h）。

沒選的做法：每個系統呼叫各寫一個包裝（`(yield)` 這種）。呼叫的一方不用記編號；但每加一個系統呼叫就要多寫一段組合語言。

### 8h. 包裝、小函式的名字和檔案；每個系統呼叫都留一個回傳值

2026-12-21 組員 1 定：

| 什麼 | Lisp 的名字 | 檔案 | label |
| --- | --- | --- | --- |
| 8g 的包裝，0–3 個參數 | `syscall0`、`syscall1`、`syscall2`、`syscall3` | `tools/lispc/rt/syscall.asm` | `rt.syscall0`–`rt.syscall3` |
| 8f：讀、改存放區的一格（9e 改，原本是只讀寫 `SP` 的 `saved-sp`、`set-saved-sp!`） | `saved-ref`、`saved-set!` | `os/sys.asm`（9e） | 前綴跟著 OS 的程式名，例如 `os.saved_sp`；不和 lispc 產生的 `os.fnN` 這類撞名 |
| 8f：讀、寫 tagged 字 | `peek`、`poke!` | `os/sys.asm`（9e） | 同上 |

- 包裝的編號是第一個參數：`(syscall2 n a b)`。
- 每個系統呼叫都剛好留一個回傳值：OS 拿掉「編號加參數」那幾格，再放上一個值，沒有東西要回傳時放 `#nil`。存下的 `SP` 最後是原本的值 − 4 ×（1 + 參數個數）+ 4。`yield` 跟著改成回傳 `#nil`（8b）。
- 系統呼叫的 handler 拿到編號後要先用 `fixnum?` 確認是 FIXNUM 再比較（8d）；不然程式傳了別的值進來，比較時 TYPE_ERROR，在 trap 裡就停機。要傳 closure 的系統呼叫（例如第 10 題的掛 handler）同樣先用 `procedure?` 檢查。

為什麼：

- 包裝每個程式都會用，包括積木程式。放在 `rt/` 並寫 `;!` 那一行，IDE 不用改就會在程式呼叫時自動加進組譯，積木的 Runtime 分類也會列出來（[rt/README.md](../tools/lispc/rt/README.md)）。
- 8f 的小函式只有 OS 的 handler 用，放在 `os/`，一般程式看不到。
- 做到 3 個參數：現在用得到的是 `yield` 0 個、3g 0 個、第 10 題的掛 handler 至少 2 個；多留一個，不夠再加。
- 每個系統呼叫都留一個值：只有一條規則，包裝和 OS 都不用分「有沒有回傳值」。包裝最後要 `ret`，本來就要一個值。

代價：

- `rt/` 裡多一個 OS 的檔案。
- 沒有東西要回傳的系統呼叫也要寫一格 `#nil`。

沒選的做法：

- **全部放 `os/`**：OS 的東西都在一起；但 IDE 要改，才知道去那裡找、自動加進組譯。
- **包裝分兩種，沒有回傳值的那種在 `trap user` 之後自己 `pushnil`**：OS 少寫一格；但包裝多一倍，呼叫的一方要記得用哪一種。

### 8b. v1 只有 `yield`

| 編號 | 名字 | stack | v1 做什麼 | X1 做什麼 |
| --- | --- | --- | --- | --- |
| 0 | `yield` | `... 0 -- ... #nil`（12/21 改，原本沒有回傳值，見 8h） | 拿掉編號、放上 `#nil`，回去 | 切換到下一個 task |
| −1 | 開始第一個 task | `... -1 --`，不會回來 | OS 內部用，程式不能用；只在開機時有效（3g） | 同左 |

彩虹貓在「等畫面交換」的空轉迴圈裡呼叫 `yield`。到 X1，OS 讓它真的切換 task，彩虹貓的程式不用改。[interfaces.md](interfaces.md) 的 P6 寫的「X1 多工時 OS 可以加一個讓出 CPU 的呼叫」就是它。

為什麼：系統呼叫這條路在 v1 就有真的使用者，上板時會跑到、會被測到。X1 唯一一定需要的呼叫就是 `yield`。

代價：彩虹貓要配合呼叫它，要讓組員 2 知道（寫彩虹貓前先講）。空轉迴圈每圈多走一次 trap；v1 只有一個 task，空轉本來就在浪費時間，慢一點沒有影響。

沒選的做法：一個都不放，入口和讀編號的程式寫好，所有編號都當成不認得。工作最少、不用和組員 2 約定，但 v1 沒有程式走這條路，寫好的程式要到 X1 才第一次被用到。

### 8c. 不認得的編號當成錯誤

編號不在 8b 的表裡時，走出錯的路（第 4 題）：七段顯示 `CAUSE`，然後 `halt`。只有 `trap user` 會產生 128，所以七段上看到 128 就是系統呼叫用錯了。（12/21：出錯的路改成系統呼叫的 handler 回傳 abort、走到 `rt.trap.halt`，七段照第 4b 題是十六進位，看到的是 `80` 加上 `trap` 下一條的位址。）

為什麼：和其他錯誤一樣處理，不用多寫程式，錯了馬上看得出來。回傳錯誤值行不通：參數放在 stack 上（8a），OS 不知道一個不認得的編號帶了幾個參數，只能拿掉編號，參數會留在呼叫者的 stack 上。

代價：到 X1，一支程式呼叫錯會停掉整台機器，和第 4 題的代價一樣，到時一起改。

沒選的做法：像 Linux 回傳 `-ENOSYS` 再繼續跑。Linux 用暫存器傳參數，不用清；我們要清就得規定每次都多推一個「參數個數」，只為了處理呼叫錯的情況。

### 8d. 編號用 FIXNUM

系統呼叫的編號是 FIXNUM，用 `pushi` 推。參數是什麼型別由每個呼叫自己定，寫在 8b 的表裡。

v1 不受影響：只有 `yield`，編號 0，`pushi 0` 和 `pushraw 0` 都是 `0x00000000`。OS 只要比較是不是 0，不是 0 就當成錯誤（8c）。

到 X1 要拿編號查表時：**先用 `tagp` 確認是 FIXNUM，再用 `fixraw` 轉成 raw。** 不是 FIXNUM 就當成不認得的編號（8c）。不能直接 `fixraw`：拿到不是 FIXNUM 的值時它會觸發 TYPE_ERROR，OS 這時在 trap 裡，等於巢狀錯誤，CPU 直接停機，七段不會顯示 `CAUSE`。

為什麼：12/22 之後的新程式都用 Lisp 寫，Lisp 的數字本來就是 FIXNUM，compiler 不用為了系統呼叫特別產生 `pushraw`。FIXNUM 也不受「operand stack 上的 raw value 不能跨過可能觸發 GC 的指令」這條規則限制。

代價：X1 的 OS 每次呼叫多一次 tag 檢查和一條 `fixraw`。

沒選的做法：

- **raw value（`pushraw`）**：OS 直接拿來用，不用轉換也不用檢查；但 Lisp 呼叫時 compiler 要特別產生 `pushraw`，stack 上的 raw value 也受上面那條 GC 規則限制。
- **延到 X1 再定**：v1 不受影響，但之後要再討論一次。

### 9. trap 裡的程式可以用 Lisp 寫

2026-12-21 組員 1 定（[spec.md](spec.md)「程式用什麼語言寫」同日改，提案）：OS 的 handler（出錯、vblank、系統呼叫）、UNIMPL 的模擬、GC、排程器可以用 Lisp 寫，用 `set-trap-handler` 掛進 `rt.handlers`。只有下面這幾小段用組合語言：trap 的進出（`rt.dispatch`，包括存下和讀回暫存器，9c）、換到 OS 的 stack（9a），以及 Lisp 讀寫暫存器和存放區用的小函式（8f、9e）。切換 task 由 Lisp 改寫存放區（9c），原本寫的「由 Lisp 呼叫、不會回來的組合語言函式」9c 改掉了。

在 trap 裡任何 trap 都會讓 CPU 停機，所以 handler 和它呼叫到的函式只能用一部分 Lisp：

- 不配置記憶體：不能用 `cons`、會抓變數的 `lambda`、被抓又被 `set!` 的變數（會放進盒子）、用到外面變數的 named let。
- 不用 `[opt]` 指令：用 `min-profile` 編（tail call 變成 `call` 加 `ret`），不能用 `*`、`/`、`mod`，要自己寫成移位和加法。
- 不能出現型別錯誤或 overflow。

為什麼：想在模擬器上寫、測 OS，也能用 IDE 的積木，少掉手寫組合語言的麻煩。違反上面的限制時模擬器會 double fault（狀態碼 1），用 `emu --min` 跑和 min 版 CPU 一樣。

代價：

- compiler 不檢查這些限制，只抓得到測試有跑到的路徑。要讓 lispc 檢查要改 compiler，要不要做之後再定。
- 比手寫的組合語言慢，每次 trap 多一次查表和 `callc`。
- handler 是 closure：掛之前要先做出來。頂層函式當值或 `lambda` 都會 `makeclosure`，要配置記憶體，配在 OS 開機時設好的 heap（3b）。
- 第 2b 題的 OS stack 1 KB 是照組合語言估的，Lisp 的 handler 每層 frame 比較大，要在模擬器上重新量。

沒選的做法：照 12/9 的提案一律用組合語言。限制最少、最快，但 OS 只能手寫組合語言，也不能用積木。

### 9a. Lisp 的 handler 在 OS 的 stack 上執行

`rt.dispatch` 進來後，還沒推任何東西之前，先存下被中斷的 task 的 `SP`，換到 OS 的 stack（第 2c 題的 `0xF800`），再推 epc、cause、`callc` handler。handler 回來後換回存下的 `SP` 再 `iret`，和第 1 題的出口是同一個做法。開機和切換 task 也走這條出口：Lisp 改寫存放區再回傳 resume（9c）。

為什麼：

- 和第 1 題一樣：task 的 stack 不用替 handler 留空間，`SP` 壞掉時 handler 也不會跟著寫錯地方。
- 切換 task 不用管 Lisp 的 frame：它們都在 OS 的 stack 上，被中斷的 task 的 stack 停在 trap 進來那一刻。
- `in_trap` = 1 時中斷不會再進來，所以全部 handler 共用一段 OS 的 stack 就夠，不會疊兩層。

代價：

- `rt.dispatch` 每次多幾條指令（`rdreg sp`、存起來、`wrreg sp`，回去時反過來），而且要改 handlers.asm。
- 切換 task 除了 `SP`，還要 `FP`、`ENV`、`GB`、`HP`、`HL`、`EPC`。9c 定了全部由 `rt.dispatch` 一進來就存。
- 沒有 OS 的 Lisp 程式（lispc 的測試、IDE）也會換到 `0xF800` 那段 stack，程式要避開它。

沒選的做法：handler 疊在被中斷的 task 的 stack 上（現在的 `rt.dispatch`）。指令最少，但每個 task 的 stack 都要替 handler 留空間，切換 task 時 Lisp 的 frame 混在 task 的 stack 上。

### 9b. handler 自己處理 `GB`

> **同日 9c 改**：`rt.dispatch` 進來時把 `GB` 存進存放區，出口換回去。handler 要用 OS 的全域變數時照樣自己換成 OS 的，但不用換回來；下面「忘了換回來」的代價沒有了，「忘了換成 OS 的」還在。`rt.dispatch` 照樣不知道 OS 的全域區在哪裡。

trap 進來時 `GB` 還是被中斷的 task 的。`rt.dispatch` 不動 `GB`；handler 要讀寫 OS 的全域變數時，自己先把 `GB` 換成 OS 的全域區，回去（或切換 task）之前換回來。Lisp 沒有寫 `GB` 的寫法，要透過一個用 `extern` 呼叫的組合語言小函式（`wrreg gb`）。

為什麼：

- 不用全域變數的 handler 什麼都不用做，不多花指令。
- `rt.dispatch` 不用知道 OS 的全域區在哪裡。沒有 OS 的 Lisp 程式裡，handler 和程式本來就共用一份全域區，`rt.dispatch` 換 `GB` 反而會錯。

代價：

- 忘了換不會 trap：`ldglobal`、`stglobal` 會默默讀寫到被中斷的 task 的全域區，很難查。
- 每個用到全域變數的 handler 都要寫同一段。舊的 `GB` 是 raw value，存在 local 裡要記得 raw value 的規則；trap 裡不配置記憶體，不會碰到 GC。

沒選的做法：`rt.dispatch` 一進來就換成 OS 的 `GB`，回去前換回來。不會忘，但每次 trap 都多花指令，`rt.dispatch` 要有一個「OS 的全域區在哪裡」的變數，沒有 OS 的程式也要設它。

### 9c. `rt.dispatch` 存下全部暫存器，出口全部讀回來

2026-12-21 組員 1 定（Claude 列的 A、B、C 三個做法裡選 C）：

- **存放區**：handlers.asm 裡的一塊，存 `SP`、`FP`、`ENV`、`EPC`、`HP`、`HL`、`GB` 七格。存 `SP` 的那格是 label（例如 `rt.saved_sp`），位址交給 assembler 排。handlers.asm 排在最前面，一定在前 64 KB 裡，`load_abs`、`store_abs` 碰得到。存的是 raw 值（`ENV` 照原樣），8f 的小函式給 Lisp 時轉成 FIXNUM。
- **進來**：`rt.dispatch` 還沒推任何東西之前，用 `rdreg` 加 `store_abs` 把七格存起來，再換到 OS 的 stack（9a）。
- **出口**：handler 回傳 resume 或 skip 時，`ret` 之後從存放區把 `FP`、`ENV`、`EPC`、`HP`、`HL`、`GB` 讀回暫存器，最後 `SP`，再 `iret`。skip 改成把存放區裡的 `EPC` 加 4，不再直接改 `EPC` 暫存器。
- **切換 task**：Lisp 的 handler 用 8f 的小函式改寫存放區，再回傳 resume。不另外寫切換 task 的組合語言函式（第 3 題、9a 原本的做法）。開機也一樣（第 3 題）。

為什麼：

- `callc` 會把 `FP`、`ENV` 換成 handler 的，舊值只留在 OS stack 上第一個 frame header 裡。一進來就存下來，切換 task 不用去 frame header 裡找。
- 出口自己寫回全部暫存器，handler 正常回傳時 `ret` 換回的 `FP`、`ENV` 會被蓋掉，所以第 3 題「一定要用不會回來的組合語言函式」的理由不成立了。切換 task 全部可以用 Lisp 寫，組合語言只剩 `rt.dispatch` 和幾個小函式。
- `GB` 也在存放區裡，handler 不用記得換回來（9b）。
- 到 X1 的 GC 會搬動物件，被中斷的 task 的 `ENV` 只有存放區一份，GC 改那一格就好。

代價：

- 每次 trap 的進出加起來多約 25 條指令。vblank 每秒 60 次，`yield` 每一格畫面一次，影響很小。
- handlers.asm 要改：存放區、進來時存、出口讀回、skip 改加存放區的 `EPC`。`rt_handlers.rs` 的測試要跟著改。
- 改寫存放區的值寫錯（例如 `SP` 指到亂的地方）不會在 trap 裡出錯，要等 `iret` 之後才壞，比較難查。
- 到 X1，GC 要把存放區的 `ENV` 和每個 task 存下的 `ENV` 都當成 root。

沒選的做法：

- **(A) 只存 `SP`**：每次 trap 不多花指令；切換 task 的組合語言函式去 OS stack 上固定的 frame header 讀舊的 `FP`、`ENV`，綁死了 `callc` 的 frame 格式和 `rt.dispatch` 推了幾格，改了會默默讀錯。
- **(B) 存下全部，但出口只換回 `SP`**：每次 trap 多約 10 條指令；切換 task 還是要不會回來的組合語言函式，handler 正常回傳時 `FP`、`ENV` 靠 `ret` 從 frame header 換回，GC 也要去改那裡。

### 9e. 存放區的格式和 OS 用的小函式

2026-12-21 組員 1 定（照 Claude 的建議）。

**存放區**：第 i 格存暫存器編號 i 的值，編號照規格檔的 `fields.sysreg`，和 `rdreg`、`wrreg` 用的一樣：

| 編號 | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 存什麼 | `SP` | `FP` | `HP` | `HL` | `ENV` | 空著（TVEC） | `EPC` | 空著（CAUSE） | `GB` |

- 第 i 格在 `rt.saved_sp + 4i`。每格各有一個 label（`rt.saved_sp`、`rt.saved_fp`、`rt.saved_hp`、`rt.saved_hl`、`rt.saved_env`、`rt.saved_epc`、`rt.saved_gb`，空著的兩格也排在中間），因為 assembler 沒有「label 加位移」的寫法，`rt.dispatch` 的 `store_abs`、`load_abs` 要每格一個 label。
- 為什麼：只有一套編號，和 `rdreg 4` 是 `ENV` 一致，不用另外記一張表。代價是多 8 bytes。沒選的做法是七格緊排、自己編 0–6：省 8 bytes，但多一套編號。
- CPU 的 `HL`、`GB` 可以用 `wrreg` 寫（[cpu-internals.md](cpu/cpu-internals.md)），出口寫回七格沒有問題。規格檔允許 min 版把它們做成唯讀，那樣的 CPU 跑不了這個 OS。

**小函式**，都放 `os/sys.asm`，用 `extern` 呼叫：

| Lisp 的名字 | 做什麼 |
| --- | --- |
| `(saved-ref i)`、`(saved-set! i v)` | 讀寫存放區第 i 格。raw 值和 FIXNUM 互換（`rawfix`、`fixraw`）；第 4 格 `ENV` 是 tagged 值，原封不動。不檢查 i 的範圍。取代 8h 的 `saved-sp`、`set-saved-sp!` |
| `(peek addr)`、`(poke! addr v)` | 8f：讀寫某個位址上的 tagged 字 |
| `(enable-interrupts)` | `wrreg status` 寫 1，打開 IE（`in_trap` 唯讀，不受影響），回傳 `#nil`。第 3 題開機用；關中斷等用到再加 |
| `(use-os-globals)` | `GB` 換成 `os.globals`（9b），回傳 `#nil`。OS 的主程式要叫 `os.lisp`，lispc 才會產生 `os.globals` |
| `(task-entry)` | 回傳 `nyan.start` 的位址（FIXNUM），第 3 題開機寫進存放區的 `EPC`。到 X1 改成 `(task-entry i)` 查表 |

- 為什麼寫死、不收參數：Lisp 拿不到 label 的位址，`(set-gb! addr)` 這種收參數的版本反而沒辦法用；寫死也不會設錯。
- 為什麼不檢查 `saved-ref` 的 i：只有 OS 的幾個 handler 呼叫。要檢查只能觸發 fault，在 trap 裡就是巢狀錯誤停機（4c），一樣不好查。OS 的 Lisp 裡可以用 `(define REG-SP 0)` 這類常數，handler 開頭本來就要 `use-os-globals`。
- `nyan.start`：彩虹貓用 Lisp 寫時，lispc 產生的 `nyan.start` 會自己設 `GB`（3a）、呼叫 `nyan.init`（會配置記憶體，所以存放區的 `HP`、`HL` 要先寫好）再呼叫 main。彩虹貓用組合語言寫時，要請組員 2 提供 `nyan.start`。
- 為什麼集中在 `os/sys.asm`：都只有 OS 用，而且 `use-os-globals`、`task-entry` 寫死了 OS 和彩虹貓的 label，不能放 `rt/`。

代價：`os/sys.asm` 和 `os.lisp`、彩虹貓的檔名綁在一起，改名要跟著改。

### 9f. 每個 task 的狀態等 X1 再定

2026-12-21 組員 1 定：v1 只有一個 task，切換只發生在開機那一次，寫進存放區的都是固定的值，不需要每個 task 一份狀態。到 X1 再定。Claude 提的方向：每個 task 一個 OS heap 上的 Lisp vector，`SP`、`FP` 這些位址存成 FIXNUM、`ENV` 照原樣，GC 讀得懂。

### 10. 一般程式用 OS 提供的方法掛 handler

2026-12-21 組員 1 定：OS 以外的程式不呼叫 handlers.asm 的 `rt.set_trap_handler`。它直接寫全機只有一份的 `rt.handlers`，會蓋掉 OS 的 handler（第 9 題）。程式要掛 handler 時，用 OS 提供的方法。

為什麼：`rt.handlers` 是 OS 的，OS 才知道哪些 cause 自己要用、到 X1 時 handler 屬於哪個 task。

代價：OS 要多提供一個介面，下面幾件事還沒定（10a）：

- OS 提供的是什麼：一個系統呼叫（`trap user` 加編號，第 8 題），程式用第 8g 題的包裝呼叫。
- 程式掛的 handler 在哪裡執行：在 trap 裡（受第 9 題「只能用一部分 Lisp」限制，寫錯會停掉整台機器），還是交回程式在一般模式執行。
- 哪些 cause 給程式掛；到 X1，每個 task 的 handler 存在哪裡。
- Lisp 的名字：handlers.asm 的 `;!` 那一行把 Lisp 的名字定成 `set-trap-handler`。OS 提供的要另外取名字，或讓程式看不到 handlers.asm 的那一個。IDE 現在把 `set-trap-handler` 列在積木的 Runtime 分類，每個積木程式都看得到。

沒選的做法：程式直接呼叫 handlers.asm 的 `set-trap-handler`。不用多寫；但會蓋掉 OS 的 handler，X1 時 4 個 task 也會互相蓋掉。

## 還沒定的事

- [ ] 5. OS 核心怎麼呼叫組員 4 的 I/O 程式、I/O 程式能用哪些暫存器（和組員 4 一起定，見 [interfaces.md](interfaces.md) 的「還沒定的事」第 9 項）。I/O 程式用 OS 的 stack（第 1 題）
- [ ] 6. 七段和 LED 哪些給 OS、哪些給彩虹貓（全組定，見 [interfaces.md](interfaces.md) 的「還沒定的事」第 10 項）
- [ ] 告訴組員 2：彩虹貓等交換時要呼叫 `yield`（第 8b 題）；起點的 label 要叫 `nyan.start`（第 9e 題）
- [ ] 7a. 程式碼從 `0x204` 還是 `0x400` 開始：handlers.asm 現在從 `0x204` 開始，spec 寫 `0x400`。改 spec 要全組同意（第 7 題）
- [ ] 7b. OS 的 handler（vblank、系統呼叫；出錯不掛，見第 4a 題）什麼時候掛進 `rt.handlers`（第 7 題）。handler 的 closure 配在 OS 的 heap（3b）
- [ ] 3e. task 的 heap 放在哪裡、多大（第 3c 題）
- [ ] 9d. Lisp 的 handler 寫好後，在模擬器上重新量 OS stack 要多大（第 2b、9 題）
- [ ] 10a. OS 給程式掛 handler 的介面：系統呼叫的編號和參數、handler 在 trap 裡還是交回程式執行、哪些 cause 給程式掛、Lisp 的名字和 IDE 積木列哪一個（第 10 題）

---

本檔由 Claude 依 2026-12-16 與 Brian Duan 的討論整理。第 1–4、2a–2c、7、8、8a–8d 題的選擇是 Brian 做的（2a–2c 的做法、建議和 100–200 bytes 的估計是 Claude 提的，Brian 選了留空隙、1 KB 和 `0xF800`–`0xFBFF`）（3a 的 `HP`、`HL`、`ENV` 是 Claude 提的，Brian 沒有反對）；第 3 題的主流 OS 做法是 Claude 依一般知識整理的說明，沒有另外查證原始碼；第 2 題原本最後一段的提醒（stack 貼著 `0xFF00` 放會寫進 I/O 暫存器，現在寫在第 2a 題）、「換 stack 之前還是會在舊的 stack 上寫一點東西」這個代價是 Claude 整理時補的，要負責人確認。第 7 題 2026-12-21 依 Brian 的決定（OS 改用 `tools/lispc/rt/handlers.asm`）由 Claude 改寫，handlers.asm 的行為照檔案開頭的說明和 `tools/lispc/tests/rt_handlers.rs` 寫；第 1、2c、3、4、8 題受影響的地方和 7a–7c 是 Claude 整理的，都還沒定，要負責人確認。第 3b、3c 題（2026-12-21）是 Brian 的決定：位置從 Claude 列的三個選項裡選了 `0xF400`–`0xF7FF`，task 另外一段；理由、代價和 3e 是 Claude 整理的，要負責人確認。第 3d 題（2026-12-21）是 Brian 的決定（用 `bootstrap.asm`，是 Claude 提的兩種做法之一）；理由、代價是 Claude 整理的，要負責人確認。第 9e 題（2026-12-21）是 Brian 照 Claude 的建議定的，理由和代價是 Claude 整理的。第 9c、9f 題（2026-12-21）是 Brian 從 Claude 列的選項裡選的（存放區用 label、做法 C、狀態表等 X1）；理由、代價和 9e 是 Claude 整理的，要負責人確認。第 8h、3g、3h 題（2026-12-21）是 Brian 同意 Claude 的提案，`os/` 是 Brian 定的；理由和代價是 Claude 整理的，要負責人確認。第 8e、8f、8g 題（2026-12-21）是 Brian 從 Claude 列的選項裡選的；`mem-ref`、`mem-set!` 讀不了 tagged 值的分析、代價和 8h 是 Claude 整理的，要負責人確認。第 3 題的修改和第 3f 題（2026-12-21）是 Brian 同意 Claude 的提案（經過 `trap user`、開機和切換 task 共用組合語言函式、留在 `0x10000`）；打開 IE 的空檔、理由和 3g 是 Claude 整理的，要負責人確認。第 4a、4b、4c 題（2026-12-21）是 Brian 從 Claude 列的選項裡選的；七段左右怎麼排（4b）、理由和代價是 Claude 整理的，要負責人確認。第 10 題（2026-12-21）是 Brian 的決定，下面列的還沒定的事是 Claude 整理的。第 9、9a、9b 題（2026-12-21）是 Brian 的決定：trap 裡用 Lisp、handler 用 OS 的 stack、`GB` 由 handler 自己處理；只能用哪一部分 Lisp 的清單、9a 切換 task 的做法、9b 的代價和 9c、9d 是 Claude 整理的，要負責人確認。
