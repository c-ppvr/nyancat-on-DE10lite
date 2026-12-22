# Lisp compiler 設計（提案）

Dec 8, 2026 · [Brian Duan](https://github.com/iceice666)

> **狀態**：整份都是提案，還沒有任何 compiler 的程式碼。這裡只有設計，沒有實作。文中標「還沒定」的事要由負責人或全組決定，整理在最後一節。

這份文件回答三件事：compiler 接受哪些 Lisp 寫法、每一種寫法變成哪一段 SLM32 指令、compiler 需要 assembler 和 OS 配合什麼。指令的定義以 [slm32-v0.2.4.toml](../slm32-v0.2.4.toml) 為準，本檔和它不一致時以它為準。

## 檔案

這份設計 2026-12-17 依負責人的要求從 `docs/lisp-compiler.md` 照章節整節拆成下面幾個檔案，內文沒有改，只改了連結和指向別的檔案的「見某某節」。

| 檔案 | 內容 |
| --- | --- |
| [README.md](README.md) | 範圍、工作順序、例子、怎麼測、Q&A、要決定的事 |
| [language.md](language.md) | 語法：詞法、EBNF、名字的規則 |
| [pipeline.md](pipeline.md) | compiler 的結構、中間表示法、MIR 的值放在哪裡 |
| [codegen.md](codegen.md) | 最重要的一條規則、每種寫法對應的指令、和 GC 的約定 |
| [optimization.md](optimization.md) | 最佳化：哪些 trap 可以變、egg、tail call |
| [interop.md](interop.md) | 和組合語言互通、需要 assembler 和 OS 配合的事 |

## 範圍

spec 原本對 compiler 的要求是：做最簡單的版本，一趟做完，不做最佳化；每一種 Lisp 寫法對應一段固定的堆疊機指令；輸出組合語言，再交給 assembler。

12/8 負責人改了前半句（提案）：先把原始碼建成 AST，再跑幾個 pass 做最佳化，最後才產生指令。理由是現在連 tail call 都沒處理，程式跑不快；負責人也比較熟這種寫法。「每一種寫法對應一段固定的指令」和「輸出組合語言」不變。最佳化有一條硬規定：不能改變程式會不會觸發 trap，見[optimization.md](optimization.md)「最佳化」一節。12/19 負責人放寬了這條規定：照 cause 分類，其中一部分 trap 可以消失，見 optimization.md「最重要的規定：哪些 trap 可以變」。

| 做 | 不做（第一版） |
| --- | --- |
| 整數（FIXNUM）、`#nil`、`#t`、字元 | 浮點數、bignum |
| 函式、區域變數、全域變數 | macro、`eval` |
| `if`、`while`、`and`、`or`、named let | 例外處理、continuation |
| closure（`lambda` 抓外層變數），被抓走的變數也可以 `set!`（assignment conversion） | |
| cons、vector | symbol、`quote` 的 list、字串常數 |
| 直接讀寫記憶體位址（I/O、frame buffer、SDRAM） | 讓結果有人用的 TYPE_ERROR、DIV_ZERO、BOUNDS 消失的最佳化 |
| 照「哪些 trap 可以變」的最佳化、tail call | |

不做 symbol 和字串常數的原因：它們要在程式映像裡放靜態資料，GC 要知道這些物件不在 heap 裡。資料本身用 assembler 的 `.word` 放得進去（見 [assembler.md](../assembler.md)），麻煩的是 GC 那一半。TinyLM 處理的是數字，用不到。

## 工作順序

compiler 輸出的是組合語言，所以它排在兩個工具後面：

1. **assembler**：沒有它，compiler 的輸出變不成 `.hex`。組合語言的寫法（label、註解、立即值）定在 [assembler.md](../assembler.md)，是提案。
2. **SLM32 模擬器**：沒有它，編出來的程式沒有地方跑，compiler 就沒辦法測。設計在 [emulator.md](../emulator.md)，是提案。
3. **Lisp compiler**。

先寫 compiler 的話，只能產生文字，不能驗證。

什麼時候要能用（提案，2026-12-09）：12/22 前。spec v15 的提案是 12/22 之後所有人新寫的程式都用 Lisp，Bad Apple 播放程式和 TinyLM 都靠這個 compiler；v14 以前它排在最後的 X3。彩虹貓和在 trap 裡執行的程式（OS 核心、GC、各種 handler）還是用組合語言寫。這也讓下面標「還沒定」的事變急。其中最急的是 Lisp 程式怎麼讀寫完整的 32 位元，做法見[codegen.md](codegen.md)「32 位元的字」，是提案。

## 例子

用和專題無關的階乘函式說明。原始碼：

```lisp
(define (fact n)
  (if (< n 2)
      1
      (* n (fact (- n 1)))))
```

編出來的指令（註解的寫法只是示意）：

```text
fact:
    ldarg 0          ; n
    pushi 2
    fxlt             ; (< n 2)
    brnil fact_L1
    pushi 1          ; 條件為真的結果
    jmp   fact_L2
fact_L1:
    ldarg 0          ; * 的左邊：n
    ldarg 0          ; fact 的參數 (- n 1)
    pushi 1
    fxsub
    call  fact, 1    ; 回來後 stack 頂端是 (fact (- n 1))
    fxmul
fact_L2:
    ret
```

可以對照的地方：

- 每個運算式做完都剛好多一個值。`call` 回來時，`ret` 已經把那一個參數丟掉、換成回傳值。
- `*` 的左邊 `n` 在呼叫 `fact` 之前就放在 stack 上。它是 tagged 的，所以跨過 `call` 沒有問題。
- 沒有 `let`，所以沒有 `enter`。
- 這個函式每遞迴一次多一層 frame，這是遞迴本來的代價，不是 compiler 的問題。

## 怎麼測（寫的時候）

- 每一種寫法一個小程式，經過 assembler，在 SLM32 模擬器上跑，比對最後留下的值。
- 故意寫錯的程式（沒定義的名字、參數數量不對）要在編譯時報錯。
- `set!` 被抓走的變數之後，外層和 closure 讀到的值要一樣（assignment conversion）。
- 一個會一直配置的程式，確認 GC 發生之後結果還是對的。這同時測到[codegen.md](codegen.md)「和 GC 的約定」。
- 每個測試程式都開、關最佳化各跑一次，測「哪些 trap 可以變」：
  - 不開最佳化時不 trap 的，開了之後也不能 trap，最後的值要一樣。
  - 不開最佳化時觸發第 4 類 trap（TYPE_ERROR、OVERFLOW、DIV_ZERO、BOUNDS）的，開了之後要觸發第 4 類的 trap，或者不 trap。
  - 結果有人用的 TYPE_ERROR、DIV_ZERO、BOUNDS，例如算出來的值有回傳或用 `mem-set!` 寫出去，開了最佳化之後一定還要 trap。每一種 cause 至少一個這樣的測試。
  - 只有中間值溢位的程式，開了最佳化之後可以不 trap，但值要等於數學上的正確值。

## Q&A 可能會問的取捨

| 問題 | 答案的方向 |
| --- | --- |
| 為什麼堆疊機適合當 Lisp 的編譯目標 | 巢狀的運算式照「先算子運算式、再做運算」的順序輸出，就是堆疊機的指令順序，不用分配暫存器 |
| 為什麼每個運算式要剛好留一個值 | 每種寫法可以單獨編，分支兩邊的 stack 高度一定一樣 |
| 為什麼參數由右到左算 | `call` 規定第 0 個參數最後 push；反過來做每次呼叫要多幾條指令 |
| closure 為什麼用複製的 | `makeenv` 一條指令就做完，讀取是一條 `ldenv`。代價是被抓走又被修改的變數要另外放進盒子 |
| `lambda` 怎麼呼叫自己 | 直接 `call` 不改 `ENV`，本體執行時 `ENV` 就是自己的 environment，所以直接 `call` 自己的 label 就對了。要當成值時用 `rdreg env` 加 `makeclosure` 重做一個 |
| 被抓走的變數為什麼可以 `set!` | assignment conversion：被抓又被修改的變數自動放進盒子，寫法和一般的 Lisp 一樣。代價是 `set!` 會帶出原始碼看不見的 heap 配置。12/8 原本選 `ref`：配置看得見、不用多一個 pass，但寫法囉嗦，12/17 換掉 |
| 位元運算為什麼可以用 raw 指令 | FIXNUM 的 tag 是 `000`，AND、OR、XOR、左移都不會弄髒低 3 位元 |
| raw value 規則怎麼保證 | 靠樣式的寫法：子運算式全部算完才產生 raw value，用掉之前不放會觸發 GC 的指令 |
| 有 tail call 為什麼還要 `while` | `while` 只用一定有的指令，不依賴 OS 的 handler；寫畫圖迴圈的人不用懂 tail call |
| tail call 為什麼分兩種 | 自己呼叫自己可以只用 `starg` 和 `jmp`，比 `call` 還快；其他的要搬 frame，用 `tailcall`，min 版 CPU 上靠軟體，換成硬體就是效能 bonus 的候選 |
| 為什麼先建 AST 再做 pass | 每個最佳化各自是一個 pass，可以單獨開關、單獨測；一趟做完的話，最佳化都擠在產生指令的函式裡 |
| 最佳化為什麼只讓一部分 trap 消失 | 只拿掉結果沒人用的檢查，所以程式不會拿錯的值繼續算；有人用的值照樣由硬體檢查型別。OVERFLOW 放得比較寬，因為溢位消失時值一定是數學上的正確值。完全不能變的話，連沒用到的 `(car x)` 都不能刪 |
| 為什麼報的錯可以換成另一個 | 會 trap 的純運算才能調順序（例如結合律）。只在第 4 類之間換，而且不跨過副作用，trap 沒消失時，停機前看到的東西和不開最佳化時一樣 |
| 最佳化主要省在哪 | 避開 `fxmul`、`fxdiv`、`fxmod`：min 版 CPU 要進 UNIMPL handler，比普通指令慢很多 |

## 要決定的事

要全組決定：

- [ ] 讀寫 32 位元的字用什麼寫法（影響 TinyLM 和畫圖的程式）。負責人 12/16 先照提案寫 compiler：拆成兩個 16 位元，`mem-set2!`、`let-word`、`mem-hi`、`mem-lo`，見[codegen.md](codegen.md)「32 位元的字」。全組還要確認；要不要加有號的版本，和寫 TinyLM 的人一起定

負責人決定：

- [x] 語法用 Scheme 的名字（`define`、`set!`、`begin`），不用 Common Lisp 的名字（`defun`、`setq`、`progn`）：函式和變數共用一種名字，呼叫 closure 不用另外寫 `funcall`（12/16）
- [x] 真假寫成 `#nil`、`#t`，不用 `nil`、`t`：`t` 可以當變數名，`#` 開頭的都是常數，見[language.md](language.md)「語法」（12/17）
- [x] 註解用 `;` 到行尾（12/17）
- [x] `and`、`or` 可以接兩個以上的運算元（12/17）
- [x] 內建運算只有 `+`、`*` 可以接兩個以上的運算元，見[codegen.md](codegen.md)「算術和比較」（12/17）
- [x] 整數支援十六進位，寫成 `#xFF`（12/17）
- [x] 全域變數用最外層的 `(define x <e>)`，初始值照順序收進設定初始值的函式，見[codegen.md](codegen.md)「全域變數」（12/17）
- [x] 全域變數的初始值讀到自己或下面的全域變數時報錯，`<e>` 裡的 `lambda` 本體也算；呼叫的函式不檢查，見[codegen.md](codegen.md)「全域變數」（12/17）
- [x] 名字只能用英文字母、數字和 `+ - * / < > = ? ! _`，表外的字元報錯，見[language.md](language.md)「語法」（12/17）
- [x] 名字分大小寫（12/17）
- [x] OS 只有在 trap 外執行的程式用 Lisp，trap 裡照 spec 用組合語言，見[interop.md](interop.md)「和組合語言互通」（12/17）
- [x] Lisp 呼叫組合語言的函式：在最外層寫 `(extern (名字 參數...) label)`，參數數量在編譯時檢查，見[interop.md](interop.md)「和組合語言互通」（12/17）
- [x] 組合語言呼叫 Lisp 不給固定的 label，只用 `程式名.start` 和 Lisp 傳進去的 closure，見[interop.md](interop.md)「和組合語言互通」（12/17）
- [x] Lisp 的系統呼叫用 `extern` 包一層組合語言的函式，見[interop.md](interop.md)「和組合語言互通」（12/17）
- [x] 不在 Lisp 裡嵌組合語言，需要時寫成組合語言的函式再用 `extern` 呼叫，見[interop.md](interop.md)「和組合語言互通」（12/17）
- [x] 字元有三個名稱：`#\space`、`#\newline`、`#\tab`，見[language.md](language.md)「語法」（12/17）。`#\` 後面接兩個以上的英文字母時，整串要是三個名稱之一，否則報錯
- [x] 特殊形式的名字不能當變數或函式的名字，見[language.md](language.md)「語法」（12/17）
- [x] 內建運算的名字也不能當變數、參數或函式的名字，在建 AST 時報錯，見[language.md](language.md)「語法」（12/17）
- [x] 內建運算不能當成值，只能放在呼叫的第一個位置；要傳出去時自己包一個 `lambda`，見[language.md](language.md)「語法」（12/17）
- [x] 先建 AST 再跑 pass，不是一趟做完（12/8，提案）
- [x] HIR 之後先變成 MIR（ANF、block 參數）、再變成 LIR，最後才輸出指令，不直接從 HIR 產生指令，見[pipeline.md](pipeline.md)「中間表示法」（12/17）
- [x] 第一版每個 MIR 的值都放進一格 local，之後再做 stackify；格子不重用，一個函式超過 255 格時報錯；raw value 不放進 local，見[pipeline.md](pipeline.md)「MIR 的值放在哪裡」（12/17）
- [x] 第一版先打通到輸出：沒有 `lambda` 的程式先走完 HIR → MIR → LIR → 組合語言；遇到 `lambda` 和 named let 報「還沒支援」，見[pipeline.md](pipeline.md)「第一版先打通到輸出」（12/17）
- [x] MIR 的變數（參數、`let` 變數）和暫存值（SSA）分開；`if`、`and`、`or` 的結果用 block 參數接；只有 `jump` 能帶參數，`branch` 不能，見[pipeline.md](pipeline.md)「MIR 的形狀」（12/17）
- [x] MIR 的運算元可以是暫存值或常數；變數分成「第 n 個參數」和「第 k 個 `let` 變數」；`let-word` 是一條直接寫兩個變數的特別指令，見[pipeline.md](pipeline.md)「MIR 的形狀」（12/17）
- [x] MIR 可以印成像組合語言的文字，格式見[pipeline.md](pipeline.md)「MIR 印成文字」（12/17）
- [x] 算術最佳化用 egg（12/8，提案）
- [x] trap 照 cause 分成四類：不是錯誤的（UNIMPL、VBLANK、HEAP_FULL）可以出現或消失，但不能多配置記憶體；USER 不能動；INVALID、ALIGNMENT、BAD_FRAME 不能產生；程式的錯不能新增，可以換成另一個程式的錯，不能跨過副作用（12/19，提案，見[optimization.md](optimization.md)「最重要的規定：哪些 trap 可以變」）。12/8 原本是 trap 行為完全不能變
- [x] 程式的錯什麼時候可以消失：TYPE_ERROR、DIV_ZERO、BOUNDS 只在結果沒人用時；OVERFLOW 結果有人用時也可以，但值要等於數學上的正確值（12/19，提案）
- [x] N5 故意觸發錯誤的示範程式用組合語言寫，不受最佳化規則影響（12/19）
- [x] 被 closure 抓走的變數可以 `set!`：用 assignment conversion，被抓又被修改的變數自動放進盒子（12/17）。12/8 原本選的是「不能 `set!`，改用 `ref`」
- [x] assignment conversion 的盒子什麼時候做：參數和 `let-word` 的變數在本體開頭，`let` 的變數在給初始值的時候；named let 的名字不能 `set!`，不放盒子（12/18），見 closure 一節
- [ ] assignment conversion 的盒子用什麼表示、讀寫用哪幾條指令，見 closure 一節
- [x] 拿掉 `ref`、`deref`、`set-ref!`（12/17）
- [x] `lambda` 可以呼叫自己：呼叫的位置用直接 `call`，當成值時用 `rdreg env`、`makeclosure`；不支援區域 `lambda` 互相呼叫（12/8，提案）
- [x] `lambda` 呼叫自己的寫法用 named let；`(fn 名字 (參數) ...)` 之後需要再加（12/8，提案）
- [x] compiler 用 Rust 寫：egg 是 Rust 的函式庫，也可以和 assembler 共用讀規格檔的程式（12/8，提案）
- [ ] `fxmul`、`fxdiv`、`fxmod` 的成本設多少（等模擬器能量）
- [x] 放不進 `pushi` 的整數用常數池加 `load_abs`，不用五條指令組出來：手寫的位元樣式太容易出錯，見[codegen.md](codegen.md)「常數」（12/20）
- [x] 原始碼放 `tools/` 的 Cargo workspace，和 assembler 共用讀規格檔的 crate；測試放 `tests/`，不寫在 `src/` 裡；輸出的組合語言放 `build/asm/`，不進版控（2026-12-09，提案，見 [project-structure.md](../project-structure.md)）
- [x] `make-vector` 不是內建運算：程式用 `extern` 宣告組合語言的函式 `rt.make_vector`，參數固定兩個，見[codegen.md](codegen.md)「cons 和 vector」（12/21）。12/16 原本選的是「內建運算，用一個 pass 改寫成填值的迴圈」
- [x] `rt.make_vector` 放在 `tools/lispc/rt/make_vector.asm`，要用的程式自己把它一起交給 assembler（12/21）
- [x] `rt` 前綴保留給 runtime，只是約定，compiler 和 assembler 都不檢查，見[codegen.md](codegen.md)「cons 和 vector」（12/21）
- [x] IDE 自動把 runtime 的檔案加進組譯，文字的 `.lisp` 和積木都一樣；`extern` 只有積木自動加。給 IDE 讀的 `;! (extern ...)` 格式確認，見[codegen.md](codegen.md)「cons 和 vector」（12/21）
- [x] tail call：自己呼叫自己編成 `starg` 加 `jmp`；其他的輸出 `tailcall`、`tailcallc`（12/8，提案）
- [x] `main` 回傳之後一直呼叫 `yield` 空轉，見[interop.md](interop.md)「需要 OS 配合的事」（12/16）
- [x] 全域區前面一格放格數，GC 從 `GB − 4` 讀，見[interop.md](interop.md)「需要 OS 配合的事」（12/16）
- [x] 起始 label 叫 `程式名.start`，例如 `bad.start`（12/16）
- [x] Lisp 的名字怎麼變成 label：不換字元，函式編號成 `程式名.fn編號`（12/20 依目前的實作改，原本是 `.f編號`），見[interop.md](interop.md)「需要 assembler 配合的事」（12/16）。旁邊目前不寫原本名字的註解（12/20 依目前的實作改）
- [x] compiler 產生的其他 label：block 是 `函式的label.b編號`，設定初始值的函式是 `程式名.init`，全域區是 `程式名.globals`，常數池是 `程式名.k編號`（12/20 依目前的實作寫上）
- [x] label 前面加的程式名字用原始檔的檔名：`bad.lisp` 的程式名是 `bad`。檔名不符合 label 的規則（英文字母、數字、`_`，不能用數字開頭）時 compiler 報錯；兩支程式同名時 assembler 報 label 重複（12/16）。12/20 依目前的實作寫清楚：程式名是檔名第一個 `.` 前面那段（`a.b.lisp` 是 `a`），只收 ASCII，檢查的是程式名

---

本檔由 Claude 依 2026-12-08 與 Brian Duan 的討論起草；同日依討論改成「先建 AST 再跑 pass」，並加上「最佳化」一節，closure 一節加上 `ref` 和「`lambda` 呼叫自己」，並定了 tail call 的做法。2026-12-09 加上「什麼時候要能用」和「32 位元的字」。2026-12-16 記下負責人的決定：用 Scheme 的名字，32 位元的字先照提案做，函式的 label 用編號，程式名用檔名，`make-vector` 用一個 pass 改寫成迴圈，`main` 回傳之後呼叫 `yield` 空轉，全域區前面一格放格數，起始 label 叫 `程式名.start`。2026-12-17 依負責人的決定加上「語法」一節（含 EBNF）和「全域變數」一節，真假改寫成 `#nil`、`#t`，`and`、`or` 改成可以接兩個以上的運算元；同日定了名字可以用的字元，名字分大小寫，字元加上三個名稱；同日負責人確認 `#x` 的寫法、全域變數的規則、保留字和字元名稱的分法。同日依負責人的決定，把被抓走的變數改成 assignment conversion，`ref`、`deref`、`set-ref!` 一起拿掉。同日加上「和組合語言互通」一節，記下 OS 只有在 trap 外的程式用 Lisp，Lisp 用 `extern` 呼叫組合語言的函式，組合語言呼叫 Lisp 不給固定的 label，系統呼叫用 `extern` 包一層，不在 Lisp 裡嵌組合語言。同日依負責人的決定，記下內建運算只有 `+`、`*` 可以接兩個以上的運算元，內建運算的名字不能當變數、參數或函式的名字，內建運算不能當成值。同日依負責人的決定加上「中間表示法」和「MIR 的值放在哪裡」兩小節：HIR 之後先變成 MIR、LIR 再輸出指令，第一版每個值都放進 local，超過 255 格時報錯；再依負責人的決定在「全域變數」寫上初始值讀到自己、`lambda` 裡讀到下面的全域變數也報錯，呼叫的函式不檢查。內容是設計提案，沒有包含 compiler 的程式碼。2026-12-17 依負責人的要求照章節拆成 `docs/lispc/` 底下的六個檔案，內文沒有改，只改了連結和指向別的檔案的「見某某節」。同日依負責人的決定在 pipeline.md 加上「第一版先打通到輸出」和「MIR 的形狀」兩小節。同日再依負責人的決定在「MIR 的形狀」加上運算元、兩種變數、`let-word`、指令清單，並加上「MIR 印成文字」一節。2026-12-18 依負責人的決定，在 codegen.md 的 assignment conversion 寫上盒子什麼時候做，在 language.md 寫上 named let 的名字不能 `set!`；同日再寫上 `let-word` 的變數和參數一樣在本體開頭放進盒子。2026-12-19 依負責人的決定，在 interop.md、language.md 寫上 `extern` 不能當成值，拿掉 12/17 初稿裡「當成值用 `makeclosure`」那一列。2026-12-19 依負責人的決定，把最佳化「trap 行為不能變」改成「哪些 trap 可以變」：trap 照 cause 分成四類，OVERFLOW 結果有人用時也可以消失，TYPE_ERROR、DIV_ZERO、BOUNDS 只在結果沒人用時可以消失，程式的錯之間可以換，N5 的示範程式用組合語言寫；同時改了測試計畫和 Q&A。2026-12-20 依負責人的決定，在 codegen.md「常數」把大整數改成用常數池加 `load_abs`，五條指令的版本改成沒選的做法。同日依負責人的指示，照 `tools/lispc/src/codegen/emit.rs` 目前的實作改 label 的寫法：block 的 label 改成 `.b編號`，寫上 `程式名.init`、`程式名.globals`、`程式名.k編號`，函式 label 旁邊的註解改成目前不寫。同日再依負責人的指示照目前的實作改：函式的 label 改成 `.fn編號`，寫清楚程式名是檔名第一個 `.` 前面那段、只收 ASCII、檢查的是程式名。2026-12-21 依負責人的決定拿掉 `make-vector` 內建運算，改成用 `extern` 呼叫組合語言的 `rt.make_vector`，改寫成迴圈的 pass 改成沒選的做法；codegen.md、language.md 一起改；同日寫上它放在 `tools/lispc/rt/make_vector.asm`，要用的程式自己一起組譯，`rt` 前綴保留給 runtime，只是約定。同日依負責人的要求讓 IDE 的積木自動找到 runtime 的函式；寫法的約定放在 `tools/lispc/rt/README.md`；同日負責人確認 `;!` 那一行的格式，並決定 IDE 對文字的 `.lisp` 也自動加 runtime 的檔案（`extern` 只有積木自動加）。
