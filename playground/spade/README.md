# Spade playground

先用 [Spade](https://spade-lang.org/) 把想法寫出來、跑測試確認會動，再自己翻譯成 Verilog 放進 `rtl/`。這裡只是草稿區，不屬於繳交的程式碼：Quartus 和 `just sim`、`just lint` 都不會讀這個資料夾。

## 規則

AI 的規則見 [docs/ai-policy.md](../../docs/ai-policy.md)。

- `rtl/` 裡的 Verilog 要自己照著 Spade 的邏輯手寫，不要把 `build/spade.sv` 複製過去。那是編譯器產生的 SystemVerilog，命名和結構都不是人寫的樣子，Q&A 也講不清楚。
- 翻譯完要用 `just sim` 跑 Verilog 版本自己的 testbench。Spade 測試通過不代表手寫的 Verilog 正確。

`src/main.spade` 和 `test/add.py` 只是確認工具能用的最小例子（8 位元加法器），和專題無關，可以刪掉換成自己的。

## 環境

用另一個 dev shell，不影響其他組員的 `nix develop`：

```bash
nix develop .#spade
```

第一次 `swim build` 會從 git 下載 `swim.lock` 指定的 Spade 編譯器並用 cargo 編譯；第一次 `swim test` 會在 `build/.env` 建 Python venv 並安裝 cocotb。兩者都需要網路，加起來大約 2 分鐘，之後都用快取。

## 指令

在 repo 根目錄：

| 指令 | 做什麼 |
| --- | --- |
| `just spade build` | 編譯 `src/` 底下的 `.spade`，輸出 `build/spade.sv` |
| `just spade test` | 跑 `test/` 底下的 cocotb 測試，每個測試的波形在 `build/` 底下以測試名稱命名的資料夾（例如 `build/add_add.adds/add.fst`） |
| `just spade clean` | 刪 `build/` 裡的編譯結果和 Python venv，保留已下載的 Spade 編譯器 |

也可以 `cd playground/spade` 直接打 `swim build`、`swim test`。看波形：`surfer build/add_add.adds/add.fst`。

## 寫測試

每個測試檔是一個 cocotb 測試，第一行必須是 `# top=<模組名>`，指定要測的 entity，透過 `SpadeExt(dut)` 的 `s.i.<輸入>` 設定輸入、`s.o.assert_eq(...)` 檢查輸出。寫法見 `test/add.py` 和 [Spade 文件的測試章節](https://docs.spade-lang.org/)。

## 已知狀況

- macOS 上 cocotb 的 makefile 會呼叫 `gmake`，`nix develop .#spade` 已經提供；不在這個 shell 裡執行 `swim test` 可能找不到它。
- 換了 shell 或 Python 版本後 `swim test` 出錯，先 `just spade clean` 再試。
- `swim.lock` 記錄編譯器的 commit（從 Codeberg 抓），全組因此用同一版 Spade。更新 `flake.lock` 換了 swim 版本後如果 `swim build` 失敗，刪掉 `swim.lock` 和 `build/` 讓它重新產生。
