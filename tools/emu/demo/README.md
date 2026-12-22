# 模擬器的 demo 程式

這個資料夾放在 SLM32 模擬器上跑的動畫程式，用來 demo「程式畫進 frame buffer → 請求交換 → vblank 對調 → 存成圖檔」這整條路。這裡的程式和腳本都是 AI（Claude Code）寫的。

它們不是 judge 的測試：judge 只比對 stdout 和狀態碼，不比對圖；而且模擬器會把每張畫面存在工作目錄，放進 `tests/cases/` 的話每跑一次 judge 就會在 repo 裡多出幾十張 `.ppm`。

## 三個 demo

| 檔案 | 畫面 | 程式怎麼畫 | 張數 |
| --- | --- | --- | --- |
| `stripes.hex` | 45 度的彩色斜條紋，每張往左移 8 個像素 | 每個字現場算顏色 `c = (X + (Y >> 3) + F) & 15`，再從一張 16 個字的表查出 8 個像素都是 c 的字 | 32 |
| `cat.hex` | 自己設計的像素貓拖著 6 色彩虹，背景是星空 | 4 張整張的圖放在資料區，每張畫面把第 `F & 3` 張複製進 frame buffer | 32 |
| `parkour.hex` | 綠色圓角矩形的果凍（深綠色的圓角眼睛和嘴巴，造型由 Brian 指定）在三個平台之間跳躍 | 資料區放一張背景、兩個姿勢（一般、壓扁）和一張路徑表。每張畫面先複製背景，再照路徑表把果凍畫上去：每個字算 `(背景 AND 遮罩) OR 果凍`，圓角外面就會露出背景 | 64 |

三個程式的共同點：

- `0x00` – `0x40` 是 trap 進入點表，每一格都是 `halt`。程式出錯的話會停在第 n 號進入點（位址 ÷ 4 就是 cause）。程式從 `0x44` 開始。
- 等 vblank 用讀 `0xFF48` 的記號（[interfaces.md](../../../docs/interfaces.md) 的 P6）：寫 `0xFF48` 請求交換，一直讀到記號變回 0。不用中斷。
- 只用到模擬器已經做好的指令：`pushraw`、`dup`、`radd`、`rand`、`ror`、`rshl`、`rshr`、`req`、`jmp`、`brnil`、`load_abs`、`store_abs`、`load_32`、`store_32`、`halt`。
- 每張畫面不超過 7 萬條指令，比預設的每 84,000 條一次 vblank 少，所以每次 vblank 都畫得完一張。
- 變數放在 `0x3000` 或 `0xFE00` 附近，在程式和資料的後面、I/O 區（`0xFF00`）的前面。

## 怎麼跑

模擬器會把圖存在工作目錄，所以在 repo 以外的資料夾跑：

```bash
cd tools && cargo build -p emu
mkdir -p /tmp/emu-demo && cd /tmp/emu-demo
<repo>/tools/target/debug/emu <repo>/tools/emu/demo/parkour.hex
ffmpeg -framerate 12 -i frame_%04d.ppm -vf "scale=640:480:flags=neighbor" parkour.gif
```

正常的結果：最後印出 `halt at ...`、狀態碼 0，資料夾裡有 `frame_0000.ppm` 開始的圖。`scale=640:480:flags=neighbor` 把 160 × 120 放大成螢幕的大小而且不模糊，和板子上 4 × 4 放大一樣。

| 檔案 | 最後停在 | 存出幾張 |
| --- | --- | --- |
| `stripes.hex` | `0x0000014c` | 32 |
| `cat.hex` | `0x00000128` | 32 |
| `parkour.hex` | `0x00000240` | 64 |

## 這些圖靠的像素順序和調色盤

下面兩件事照 [emulator.md](../../../docs/emulator.md) 的「畫面」（模擬器的做法，2026-12-10）。[interfaces.md](../../../docs/interfaces.md) 寫著它們由組員 2 決定，組員 2 決定的不一樣時，demo 要跟著改：

- 像素順序：一個字最左邊的像素在最高 4 bit。`stripes.hex` 一個字的 8 個像素同色，不受影響；`cat.hex` 和 `parkour.hex` 換了順序的話，每 8 個像素會左右鏡像，要用腳本重新產生。
- 調色盤：模擬器暫定的 16 色。顏色編號寫在每支腳本的開頭。

## 產生 `.hex` 的腳本

`gen_stripes.py`、`gen_cat.py`、`gen_parkour.py` 各產生一個 `.hex`：

```bash
python3 gen_parkour.py parkour.hex
```

它們是只給這幾個 demo 用的一次性腳本，不是專題的 assembler：裡面只有這些程式用到的十幾條指令的編碼，和一個算 label 位址的小迴圈。圖（貓、果凍、背景、路徑）也是腳本畫的。assembler 寫好以後，這些程式應該改寫成組合語言，由 assembler 組譯。

`.hex` 每一行的註解寫位址和原本的指令；資料區的字寫 `.word`。
