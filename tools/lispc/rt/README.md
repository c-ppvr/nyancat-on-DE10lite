# Lisp 的 runtime

這個資料夾放 Lisp 程式用 `extern` 呼叫的組合語言函式，例如 `rt.make_vector`。設計見 [docs/lispc/codegen.md](../../../docs/lispc/codegen.md)「cons 和 vector」。

## 怎麼用

### `handlers.asm` 和 `hex7seg.asm`：每個 Lisp 程式都要

`handlers.asm` 是 trap 向量表（從位址 0 開始）、`rt.dispatch` 和 `rt.set_trap_handler`。lispc 的輸出不再自己寫 `jmp 名字.start` 和 `.org 516`，所以每個 Lisp 程式組譯時，`handlers.asm` 一律放在**第一個**，lispc 的輸出緊接在後面（負責人 12/21 決定）。

`handlers.asm` 的 `rt.trap.halt` 停機時查 `hex7seg.asm` 的七段碼表 `rt.hex7seg`，所以 `hex7seg.asm` 也一律要加，放在**最後面**（負責人 12/22 決定拆出來）。它不能緊接在 `handlers.asm` 後面：reset 跳到 `lisp.start`，也就是 `handlers.asm` 的結尾，會跑進表裡。

```bash
lispc -o build/asm/foo.s foo.lisp
asm -o out.hex tools/lispc/rt/handlers.asm build/asm/foo.s tools/lispc/rt/hex7seg.asm
```

handler 的寫法和限制見 `handlers.asm` 開頭的說明。

### 其他函式：用到才加

compiler 不會自動把這裡的檔案加進輸出。要用的程式自己寫 `extern`，再把檔案和其他檔案一起交給 assembler，放在 lispc 的輸出後面：

```lisp
(extern (make-vector n x) rt.make_vector)
```

```bash
lispc -o build/asm/foo.s foo.lisp
asm -o out.hex tools/lispc/rt/handlers.asm build/asm/foo.s tools/lispc/rt/make_vector.asm tools/lispc/rt/hex7seg.asm
```

所有檔案共用一份 label 表，所以一次組譯只能放一份；沒有放進去時，assembler 會報 `rt.make_vector` 沒有定義。

SLM32 IDE 是例外：每個 Lisp 程式都自動把 `handlers.asm` 放在最前面、`hex7seg.asm` 放在最後面；程式呼叫了 runtime 的函式時，IDE 自動把那個檔案加進組譯，文字的 `.lisp` 和積木都一樣；積木另外自動加 `extern`，文字的 `.lisp` 照舊自己寫。見 [tools/ide/README.md](../../ide/README.md)。

## 寫法的約定

- 一個檔案放一個或幾個函式，副檔名 `.asm`。
- label 用 `rt.` 開頭，後面只用英文字母、數字、`_`，例如 `rt.make_vector`。函式裡的 label 再加一段，例如 `rt.make_vector.loop`。`rt` 這個前綴保留給 runtime，但只是約定，compiler 和 assembler 都不檢查：程式不要取名 `rt`，手寫的組合語言 label 也不要用 `rt.` 開頭。
- 照 Lisp 的呼叫規則寫（[interop.md](../../../docs/lispc/interop.md)「Lisp 呼叫組合語言的函式」）：`ldarg 0` 是第一個參數，最後剛好留一個 tagged 的值再 `ret`，不能改 `GB`，raw value 不能跨過可能觸發 GC 的指令。
- 每個給 Lisp 用的函式，在 label 前面寫一行 `;!`，內容是 Lisp 程式要寫的那一行 `extern`：

  ```text
  ;! (extern (make-vector n x) rt.make_vector)
  rt.make_vector:
  ```

  格式由負責人 12/21 確認。IDE 讀這一行，知道函式在 Lisp 裡叫什麼、有幾個參數。它的格式只有這一種，和 Lisp 的 `extern` 一字不差，所以 IDE 直接把它抄進積木產生的 Lisp。label 要在同一個檔案裡定義，而且是 `rt.` 加一段，不然 IDE 不列出它（`tools/ide/src/rt.rs`）。

## 檔案

| 檔案 | 函式 | 做什麼 |
| --- | --- | --- |
| `handlers.asm` | `(set-trap-handler cause handler)` | trap 向量表和 `rt.dispatch`，每個 Lisp 程式都要，放在組譯輸入的第一個。`set-trap-handler` 替 cause 1–128 掛上 handler（closure 或 `#nil`），回傳原本的 handler |
| `hex7seg.asm` | （沒有，給 `handlers.asm` 用） | `rt.hex7seg`：十六進位數字 0–F 的七段碼表，`rt.trap.halt` 停機時用它把 cause 和 EPC 寫到七段。每個 Lisp 程式都要，放在組譯輸入的最後面 |
| `make_vector.asm` | `(make-vector n x)` | 配一個長度 `n` 的 vector，每一格填 `x`。`allocv` 的 payload 沒有初始化，所以要在下一次可能觸發 GC 之前填完 |

---

本檔由 Claude 依 2026-12-21 與 Brian Duan 的討論寫成。`rt` 前綴、放在這裡、要用的程式自己組譯是負責人的決定；`;!` 那一行的格式是 Claude 提的，負責人同日確認；IDE 對文字的 `.lisp` 也自動加檔案是負責人的決定。2026-12-22 依負責人的決定把七段碼表拆到 `hex7seg.asm`。
