# assembler 的測試

這個資料夾放 assembler 的測試。assembler 本身在 `../src/`。設計見 [assembler.md](../../../docs/assembler.md)。

## judge

`judge.rs` 對 `cases/` 裡的每個測試執行一次 assembler，把結果和答案比：

```bash
cd tools
cargo test -p asm --test judge                     # 全部
cargo test -p asm --test judge -- --nocapture      # 通過的測試也列出來
JUDGE_CASE=err_ cargo test -p asm --test judge     # 只跑資料夾名稱含有 err_ 的
```

裡面有兩個 test：

- `cases_are_well_formed`：檢查每個測試資料夾的格式（答案檔有沒有、`.hex` 的每行是不是 8 個十六進位數字、錯誤位置的檔名在不在 `files` 裡）。測試寫錯時在這裡報，不會變成看不懂的失敗。
- `judge`：真的執行 assembler。全部跑完才報告；失敗時印出第一個不一樣的字和它的位址，或少報、多報的錯誤位置，再附上 stderr。

assembler 要有一個叫 `asm` 的執行檔（`src/main.rs`），judge 才編譯得過。現在的 `main.rs` 是 `cargo new` 產生的 hello world，所以 `judge` 每個測試都會失敗，這是預期的。

### 執行方式

```text
asm -o <暫存檔> <檔案...>
```

工作目錄是那個測試的資料夾，所以指令列上的檔名是 `prog.asm` 這種沒有路徑的名字。輸出的 `.hex` 寫在系統的暫存目錄，比完就刪掉，不會留在 repo 裡。一個測試跑超過 10 秒會被停掉，算失敗。

### 怎麼比

- **成功的測試**：結束碼要是 0。`.hex` 去掉 `//` 註解和空行之後，剩下的每一行要是一個 8 位十六進位數字的字，不分大小寫，個數和每個字都要和 `expected.hex` 一樣。個數一樣也檢查了「只輸出到最後一個用到的位址」。註解的排版不比，之後可以隨意改。
- **出錯的測試**：結束碼不是 0，而且沒有寫出輸出檔。stderr 裡的錯誤位置收集起來，要和 `expected.errors` 一模一樣：不能少報，也不能多報。訊息的文字不比。錯誤位置有兩種寫法，對應 assembler 的兩種錯誤格式（assembler.md「檢查哪些錯誤」）：
  - assembler 自己的格式：一行開頭的 `檔名:行號:`，例如 `prog.asm:3: ...`。
  - ariadne 的報告：第一行框線裡的 `檔名:行號:欄`，例如 `╭─[ prog.asm:3:17 ]`，取前面的 `檔名:行號`。同一份報告裡別的檔案的 `├─[ ... ]` 不算另一個位置。
  
  比之前先拿掉 stderr 裡的顏色碼。judge 只看行號，所以一行該報語義錯誤、卻報了 parse error，也算報到了。
- **重複定義的測試**（label 兩個、`.equ` 一個）：assembler.md 只說「指出兩個位置」，沒說哪一個寫在行首，所以這三個測試用 `expected.mentions`：兩個 `檔名:行號` 都要出現在 stderr 的某個地方就好（`a.asm:3` 不會被 `a.asm:30` 當成有出現）。

## judge 先假設、要負責人確認的事

指令列的形狀是負責人選的：`-o` 給輸出檔，後面接一個或多個組合語言檔。assembler 不讀規格檔（2026-12-11 負責人決定，指令的編碼沿用 `isa` crate 手寫的）。下面幾點是寫測試時為了能比對先假設的，assembler.md 沒寫。不同意的話告訴寫測試的人，改 `judge.rs` 就好，案例本身大多不用動：

- 錯誤的位置用指令列上給的檔名原樣印，不轉成絕對路徑。
- 行號從 1 算（assembler.md 輸出範例的 `count.asm:5  pushi START` 就是從 1 算）。
- 每一個錯誤有一個位置：自己的格式是一行開頭的 `檔名:行號:`，ariadne 是報告第一行的框線。一行一個錯誤的位置，所以一行裡有兩個錯（例如 `call here, here` 兩個運算元都不對）只算一個位置。
- 有錯時不寫輸出檔，連空的也不寫。結束碼只要求不是 0，不規定是哪個值。

### 還沒寫測試的行為

assembler.md「要決定的事」裡負責人還沒決定的事，等決定了再補測試：

- 規格檔裡的名字（`sp`、`cons`）和指示詞分不分大小寫。現在的測試只用小寫。

另外幾件 assembler.md 沒寫清楚、所以也沒測的事：`.equ` 能不能跨檔案用、空的輸入檔、不認得的指示詞（例如 `.byte`）、逗號前後沒有空白、`0X` 大寫前綴。

## 一個測試

`cases/<名稱>/` 裡有：

| 檔案 | 內容 |
| --- | --- |
| `prog.asm` | 程式。只有一個檔案的測試用這個名字。第一行的註解寫這個測試在測什麼 |
| `files` | （可以沒有）多個檔案的測試，照順序列出檔名，用空白隔開。有這個檔案時不用 `prog.asm` |
| `expected.hex` | 成功的測試才有：照規格檔的 `pattern` 手算的字。每行後面的註解寫位址和原本的指令 |
| `expected.errors` | 出錯的測試：一行一個 `檔名:行號` |
| `expected.mentions` | 出錯的測試：一行一個 `檔名:行號`，只要出現在 stderr 裡就好 |

答案是照規格檔手算的，沒有拿任何 assembler 的輸出當答案。另外用一支一次性的腳本對過兩件事：每個字的 opcode（最高 8 位元）和規格檔的 `pattern` 一致，`ok_all_instructions` 剛好用到規格檔的 97 條指令各一次。運算元的欄位沒有用腳本產生，因為那等於另寫一個 assembler，讀規格檔的方式錯了，答案會跟著錯（assembler.md 的「怎麼測」）。

assembler 不讀規格檔，編碼來自手寫的 `isa` crate，所以這些答案同時也在檢查 `isa` 有沒有抄錯規格檔：`ok_all_instructions` 和 `ok_named_operands` 涵蓋每一條指令和每一個名字。

## 每個測試在測什麼

### 成功的測試

| 測試 | 測什麼 | 答案的重點 |
| --- | --- | --- |
| `ok_example` | assembler.md 的倒數迴圈例子，原封不動 | `pushi START` = `1000000a`；`count.loop` 在 `0x04`，所以 `brtrue count.loop` = `43000004`；`.equ` 那行和 label 那行不佔位址 |
| `ok_all_instructions` | 規格檔的 97 條指令每條一次，照規格檔的順序，只用數字當運算元 | 每一條都要認得；`[opt]` 的指令（`in`、`fxmul`、`tailcall`…）照樣組譯；`pushnil` 這類 alias 是完整的機器碼（`12000000`）；`jmp_star` 是規格檔裡的名字 |
| `ok_named_operands` | 規格檔 `[fields.*]` 五組裡的每一個名字 | cause 放在第 23–16 位元（`trap user` = `02800000`）；sysreg 只佔第 23–20 位元（`rdreg status` = `04900000`）；tag 佔第 23–21 位元（`settag char` = `b5800000`）；名字和數字在同一條指令（`pushptr cons, 0x1234` = `1a201234`，`alloc record, 65535` = `6507ffff`） |
| `ok_ranges` | 每種運算元的最小和最大值 | S16 收 −32768 到 32767，負數取 16 位元的二補數（`pushi -1` = `1000ffff`）；U16 收 0 到 65535；U8 收 0 到 255；`call 0xffff, 255` 兩個欄位都是最大值 = `44ffffff` |
| `ok_number_formats` | `0x`、`0b`、十進位、負號 | 十六進位的數字不分大小寫（`0xAb`）；負號可以接 `0x`、`0b`（`-0x10` = `fff0`） |
| `ok_case` | 指令名稱不分大小寫；label、`.equ` 的名字分大小寫 | `PushI`、`Jmp_Star` 都認得；`Loop`、`loop` 是兩個不同的 label（`0x10`、`0x14`），不算重複；`N`、`n` 是兩個不同的常數 |
| `ok_labels` | 往後跳和往回跳、label 自己一行或和指令同一行、兩個 label 在同一個位址、名字裡的 `.` 和 `_`、最後一條指令後面的 label，以及每一種收 label 的運算元 | `first`、`second` 都是 `0x08`；`end` 是 `0x38`，它後面沒有東西，所以不多輸出字；`_x9: jmp _x9` 跳到自己 = `40000034` |
| `ok_equ` | `.equ` 的名字用在每一種收數字的運算元和 `.word` | 只收數字的 `ldglobal G` 可以填 `.equ` 的名字；負的常數給 S16（`pushi NEG` = `1000fffe`）；`.equ` 那幾行不佔位址，第一條指令在 `0x00` |
| `ok_org` | `.org` 跳過一段，洞用 `halt` 填；`.org` 到目前的位址不算往回 | `0x04`–`0x0c` 和 `0x18`–`0x1c` 是 `01000000`；`.org 0` 在開頭、`.org 0x14` 剛好等於目前位址，都不報錯 |
| `ok_trap_vectors` | OS 會用到的 trap 進入點表：`0x000`、`0x004`、`0x040`、`0x200` | 和 assembler.md 的表一致：`0x008`–`0x03c` 空 14 格、`0x044`–`0x1fc` 空 111 格，都填 `halt`；一共 133 個字 |
| `ok_word` | `.word` 放數字、一行放好幾個、放 label 的位址 | `0xffffffff` 放得下（32 位元）；`.word data, main` = `00000004`、`0000001c`；label 和 `.word` 可以在同一行 |
| `ok_word_negative` | `.word` 放負數，包括 `.equ` 的負值；32 位元的兩端 | 負數放二補數：`.word -1` = `ffffffff`、`-0x80000000` = `80000000`、`-0x10` = `fffffff0`、`NEG`（−2）= `fffffffe`；`0x7fffffff` 原樣放 |
| `ok_comments_blank_lines` | 空行、整行註解、縮排的註解、tab、行尾的空白、label 後面接註解 | 只有兩個字：`nop`、`halt` |
| `ok_two_files` | 兩個檔案一起組譯 | 第二個檔案接在第一個後面（`game.main` = `0x08`）；兩個檔案互相引用對方的 label |
| `ok_label_equ_same_name` | label 和 `.equ` 同名不算錯；只收數字的運算元用 `.equ` | `.equ N` 是 5，label `N` 是 `0x00`，查錯表就會差一個字：`pushi N` = `10000005`、`pick N` = `19050000`、`call 0x10, N` = `44050010` |
| `ok_equ_forward` | `.equ` 的名字寫在 `.equ` 那行前面 | `pushi LATER` = `10000007`、`pick LATER` = `19070000`、`jmp TARGET` = `40000020`；後面兩行 `.equ` 不佔位址，所以只有三個字 |

### 出錯的測試

每一行最多一個錯，而且故意不引用寫錯的 label，避免一個錯引出另一個錯。測試裡夾著正確的行，確認 assembler 不會多報。每個測試都有好幾個錯，也就同時測了「一次列出所有錯誤」。

| 測試 | 測什麼 | 該報的行 |
| --- | --- | --- |
| `err_unknown_instruction` | 規格檔沒有的指令名稱 | 3（`push`）、4（`jmpstar`） |
| `err_operand_count` | 運算元太少或太多，包括別名寫了運算元（別名本身是完整的指令，沒有運算元） | 2–7、9–11（`pushnil 1`、`pusht nil`、`pusheof 1, 2`）；第 8 行的 `nop`、第 12 行的 `pushunbound` 是對的 |
| `err_bad_name` | 名字不在那一組的表裡，包括拿別組的名字來用（`tagp nil`，`nil` 是 special） | 2–10；第 11 行的 `rdreg sp` 是對的 |
| `err_number_in_name` | 用名字的運算元填了數字，五組都測，包括和數字運算元在同一條指令（`pushptr`、`alloc`）；`.equ` 的名字也不算那一組的名字 | 3–11；第 12、13 行用名字，是對的；第 2 行的 `.equ` 本身沒錯 |
| `err_range` | 每種運算元超出範圍一點點：U8 的 256、U16 的 65536 和 −1、S16 的 32768 和 −32769 | 2–9；第 10、11 行剛好在邊界上，是對的 |
| `err_range_equ` | `.equ` 的值在用的地方檢查範圍 | 5（`pick 300`）、6（`jmp -1`）；第 4 行 `pushi 300` 在 S16 的範圍內，是對的；`.equ` 那兩行本身沒錯 |
| `err_undefined_label` | label 沒定義，包括 `.word` 裡的；大小寫不同算沒定義 | 2、3、4、6（`Main`）；第 5 行的 `main` 是對的 |
| `err_undefined_equ` | 只收數字的運算元填了沒定義的名字，包括 `call` 的第二個運算元和 `alloc` 的長度；大小寫不同算沒定義 | 3–8（第 8 行 `pushi n`，定義的是 `N`）；第 9 行 `pushi N`、第 10 行 `pushi LATER`（`.equ` 在後面）是對的 |
| `err_label_in_immediate` | 只收數字的運算元填了 label | 3–7；第 6 行 `call here, here` 的第二個運算元錯；第 8 行 `jmp here` 是對的 |
| `err_duplicate_label` | 同一個檔案裡 label 定義兩次 | stderr 要提到 2 和 4 |
| `err_duplicate_across_files` | 兩個檔案定義同一個 label | stderr 要提到 `a.asm:2` 和 `b.asm:3` |
| `err_duplicate_equ` | 同一個 `.equ` 名字定義兩次 | stderr 要提到 2 和 4 |
| `err_equ_value_name` | `.equ` 的值寫了名字：另一個 `.equ`、label、自己、沒定義的名字 | 3、5、6、7，報在 `.equ` 那行；第 8 行 `pushi A` 是對的。錯的 `.equ` 之後沒有被用到，避免一個錯引出另一個錯 |
| `err_ambiguous_name` | 名字同時是 label 和 `.equ`，用在數字和 label 都收的運算元：`jmp`、`call` 的目標、`pushptr` 的位址、`.word` | 5–8；第 9–11 行只收數字，用 `.equ`，是對的；第 3、4 行的定義本身沒錯 |
| `err_org_backward` | `.org` 往回指 | 4 |
| `err_org_misaligned` | `.org` 的位址不是 4 的倍數 | 3 |
| `err_bad_label_name` | 名字用數字開頭、有 `-` 或 `?`，label 和 `.equ` 都測 | 2–5 |
| `err_target_over_64k` | 全部排好之後，16 位元的目標超過 `0xFFFF` | 2（`jmp`）、3（`call`）；第 4 行 `.word far` 是 32 位元，放得下，是對的；`.org 0x10000` 本身也沒錯 |
| `err_word_range` | `.word` 的值超出 32 位元：太大、太小、`.equ` 的值太大 | 4（`0x100000000`）、5（`-0x80000001`）、7（`.word BIG`）；第 2、3 行剛好在兩端，是對的；第 6 行的 `.equ` 本身沒錯 |
| `err_second_file` | 第二個檔案的錯誤用它自己的檔名和行號 | `lib.asm:2`、`lib.asm:4`；`main.asm` 裡引用 `lib.f` 是對的 |

## 之後要補的

- 上面「還沒寫測試的行為」決定之後的測試。
- 對照表（給模擬器第二版用）的格式定了之後，比對對照表的測試。
- assembler.md「怎麼測」的最後一項：產生的 `.hex` 用 Icarus 的 `$readmemh` 讀一次。這要寫 testbench，不在這裡。
