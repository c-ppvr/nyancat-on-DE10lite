; handlers.asm：trap 的骨架
;
; 這個檔要放在組譯輸入的「最前面」，因為向量表必須從位址 0 開始。
; codegen 的輸出接在它後面，而且 codegen 不能再輸出
; `jmp lisp.start` 和 `.org 516`（向量表改由這裡提供）。
;
; 結構：
;   向量表（0..515）   每個 cause 都跳到 rt.dispatch，0 號跳到 lisp.start
;   rt.dispatch        讀 CAUSE，查 rt.handlers，呼叫 handler，依回傳值處理
;   rt.set_trap_handler  給 Lisp 呼叫，掛上 handler，回傳原本的 handler
;   rt.handlers        129 個 word，初始全部是 NIL（沒有人掛）
;
; handler 的規則：
;   呼叫方式  (handler cause epc)，cause 和 epc 都是 fixnum
;   回傳值    0 = resume：回到 EPC
;                 硬體 fault：重新執行出錯的指令（例如 GC 完重新配置）
;                 trap user、中斷：EPC 本來就指向下一條，所以是繼續往下執行
;             1 = skip：跳過出錯的指令
;                 只對硬體 fault（cause < 16）有作用：EPC + 4
;                 trap user、中斷：跟 0 一樣，不會多跳過一條
;             其他（包括非 fixnum）= abort：跟沒有人掛一樣，停機
;
; 規則：軟體只用 `trap user`，不要用 `trap` 觸發 fault 的 cause
;   （例如 `trap bounds`）。trap 指令的 EPC 指向下一條，但 CAUSE 跟硬體
;   fault 一樣，dispatcher 分不出來，skip 就會多跳過一條指令。
;   軟體要回報錯誤時，執行一條真的會 fault 的指令，或用 `trap user`。
;   這樣 cause < 16 一定是硬體 fault，cause >= 16 一定是中斷或 trap user。
;   限制      handler 執行時 in_trap = 1，任何 fault 都會直接 HALT。
;             所以 handler 裡不能配置記憶體、不能用硬體沒實作的 [opt] 指令、
;             不能發生型別錯誤或 overflow、不能執行 trap。
;             除了 HEAP_FULL 的 handler，其他 handler 都不能做 GC：
;             fault 可能發生在一段 raw 序列的中間。
;
; 停機時（沒有人掛，或 handler 回傳 abort）：
;   stack top 是 cause（fixnum），下面是 epc（fixnum）


; 向量表：TVEC = 0，cause c 的進入點在 4 * c，每個進入點只有一條指令
        jmp lisp.start        ; 0：reset
        jmp rt.dispatch       ; 1：TYPE_ERROR
        jmp rt.dispatch       ; 2：OVERFLOW
        jmp rt.dispatch       ; 3：DIV_ZERO
        jmp rt.dispatch       ; 4：BOUNDS
        jmp rt.dispatch       ; 5：HEAP_FULL
        jmp rt.dispatch       ; 6：INVALID
        jmp rt.dispatch       ; 7：ALIGNMENT
        jmp rt.dispatch       ; 8：BAD_FRAME
        jmp rt.dispatch       ; 9：UNIMPL
        jmp rt.dispatch       ; 10：reserved
        jmp rt.dispatch       ; 11：reserved
        jmp rt.dispatch       ; 12：reserved
        jmp rt.dispatch       ; 13：reserved
        jmp rt.dispatch       ; 14：reserved
        jmp rt.dispatch       ; 15：reserved
        jmp rt.dispatch       ; 16：VBLANK
        jmp rt.dispatch       ; 17：reserved
        jmp rt.dispatch       ; 18：reserved
        jmp rt.dispatch       ; 19：reserved
        jmp rt.dispatch       ; 20：reserved
        jmp rt.dispatch       ; 21：reserved
        jmp rt.dispatch       ; 22：reserved
        jmp rt.dispatch       ; 23：reserved
        jmp rt.dispatch       ; 24：reserved
        jmp rt.dispatch       ; 25：reserved
        jmp rt.dispatch       ; 26：reserved
        jmp rt.dispatch       ; 27：reserved
        jmp rt.dispatch       ; 28：reserved
        jmp rt.dispatch       ; 29：reserved
        jmp rt.dispatch       ; 30：reserved
        jmp rt.dispatch       ; 31：reserved
        jmp rt.dispatch       ; 32：reserved
        jmp rt.dispatch       ; 33：reserved
        jmp rt.dispatch       ; 34：reserved
        jmp rt.dispatch       ; 35：reserved
        jmp rt.dispatch       ; 36：reserved
        jmp rt.dispatch       ; 37：reserved
        jmp rt.dispatch       ; 38：reserved
        jmp rt.dispatch       ; 39：reserved
        jmp rt.dispatch       ; 40：reserved
        jmp rt.dispatch       ; 41：reserved
        jmp rt.dispatch       ; 42：reserved
        jmp rt.dispatch       ; 43：reserved
        jmp rt.dispatch       ; 44：reserved
        jmp rt.dispatch       ; 45：reserved
        jmp rt.dispatch       ; 46：reserved
        jmp rt.dispatch       ; 47：reserved
        jmp rt.dispatch       ; 48：reserved
        jmp rt.dispatch       ; 49：reserved
        jmp rt.dispatch       ; 50：reserved
        jmp rt.dispatch       ; 51：reserved
        jmp rt.dispatch       ; 52：reserved
        jmp rt.dispatch       ; 53：reserved
        jmp rt.dispatch       ; 54：reserved
        jmp rt.dispatch       ; 55：reserved
        jmp rt.dispatch       ; 56：reserved
        jmp rt.dispatch       ; 57：reserved
        jmp rt.dispatch       ; 58：reserved
        jmp rt.dispatch       ; 59：reserved
        jmp rt.dispatch       ; 60：reserved
        jmp rt.dispatch       ; 61：reserved
        jmp rt.dispatch       ; 62：reserved
        jmp rt.dispatch       ; 63：reserved
        jmp rt.dispatch       ; 64：reserved
        jmp rt.dispatch       ; 65：reserved
        jmp rt.dispatch       ; 66：reserved
        jmp rt.dispatch       ; 67：reserved
        jmp rt.dispatch       ; 68：reserved
        jmp rt.dispatch       ; 69：reserved
        jmp rt.dispatch       ; 70：reserved
        jmp rt.dispatch       ; 71：reserved
        jmp rt.dispatch       ; 72：reserved
        jmp rt.dispatch       ; 73：reserved
        jmp rt.dispatch       ; 74：reserved
        jmp rt.dispatch       ; 75：reserved
        jmp rt.dispatch       ; 76：reserved
        jmp rt.dispatch       ; 77：reserved
        jmp rt.dispatch       ; 78：reserved
        jmp rt.dispatch       ; 79：reserved
        jmp rt.dispatch       ; 80：reserved
        jmp rt.dispatch       ; 81：reserved
        jmp rt.dispatch       ; 82：reserved
        jmp rt.dispatch       ; 83：reserved
        jmp rt.dispatch       ; 84：reserved
        jmp rt.dispatch       ; 85：reserved
        jmp rt.dispatch       ; 86：reserved
        jmp rt.dispatch       ; 87：reserved
        jmp rt.dispatch       ; 88：reserved
        jmp rt.dispatch       ; 89：reserved
        jmp rt.dispatch       ; 90：reserved
        jmp rt.dispatch       ; 91：reserved
        jmp rt.dispatch       ; 92：reserved
        jmp rt.dispatch       ; 93：reserved
        jmp rt.dispatch       ; 94：reserved
        jmp rt.dispatch       ; 95：reserved
        jmp rt.dispatch       ; 96：reserved
        jmp rt.dispatch       ; 97：reserved
        jmp rt.dispatch       ; 98：reserved
        jmp rt.dispatch       ; 99：reserved
        jmp rt.dispatch       ; 100：reserved
        jmp rt.dispatch       ; 101：reserved
        jmp rt.dispatch       ; 102：reserved
        jmp rt.dispatch       ; 103：reserved
        jmp rt.dispatch       ; 104：reserved
        jmp rt.dispatch       ; 105：reserved
        jmp rt.dispatch       ; 106：reserved
        jmp rt.dispatch       ; 107：reserved
        jmp rt.dispatch       ; 108：reserved
        jmp rt.dispatch       ; 109：reserved
        jmp rt.dispatch       ; 110：reserved
        jmp rt.dispatch       ; 111：reserved
        jmp rt.dispatch       ; 112：reserved
        jmp rt.dispatch       ; 113：reserved
        jmp rt.dispatch       ; 114：reserved
        jmp rt.dispatch       ; 115：reserved
        jmp rt.dispatch       ; 116：reserved
        jmp rt.dispatch       ; 117：reserved
        jmp rt.dispatch       ; 118：reserved
        jmp rt.dispatch       ; 119：reserved
        jmp rt.dispatch       ; 120：reserved
        jmp rt.dispatch       ; 121：reserved
        jmp rt.dispatch       ; 122：reserved
        jmp rt.dispatch       ; 123：reserved
        jmp rt.dispatch       ; 124：reserved
        jmp rt.dispatch       ; 125：reserved
        jmp rt.dispatch       ; 126：reserved
        jmp rt.dispatch       ; 127：reserved
        jmp rt.dispatch       ; 128：USER


; rt.dispatch：所有 trap 和中斷都從這裡進來
;
; 進來時 operand stack 是被中斷的程式的狀態（precise），這裡只在它上面
; 加東西，離開時一定要剛好恢復原狀。
; rdreg 讀出的 raw 值都在 callc 之前轉成 fixnum 或用掉了。
rt.dispatch:
        rdreg epc
        rawfix                    ; epc                 （handler 的 arg1）
        rdreg cause
        rawfix                    ; epc cause           （arg0）
        rdreg cause
        pushraw 2
        rshl                      ; epc cause 4c'
        pushraw rt.handlers
        radd                      ; epc cause &handlers[c]'
        load_32                   ; epc cause h
        dup
        brnil rt.trap.default     ; epc cause h         （h 是 NIL：沒有人掛）
        callc 2                   ; action
        ; 用 eq，不用 fxeq：fxeq 會檢查型別，handler 回傳非 fixnum 時會在
        ; in_trap = 1 的狀態下觸發 TYPE_ERROR，變成 nested fault。
        ; eq 只比較 bit pattern，非 fixnum 一律不相等，自然落到 abort。
        dup
        pushi 0
        eq
        brtrue rt.trap.resume     ; action
        pushi 1
        eq
        brtrue rt.trap.skip       ;                     （原狀）
        jmp rt.trap.abort         ;                     （原狀）

rt.trap.resume:                   ; action
        drop                      ;                     （原狀）
        iret

rt.trap.skip:                     ;                     （原狀）
        rdreg cause
        pushraw 16
        rult                      ; cause < 16：硬體 fault
        brnil rt.trap.iret        ; 中斷或 trap user：EPC 已經是下一條
        rdreg epc
        pushraw 4
        radd
        wrreg epc
rt.trap.iret:
        iret

rt.trap.abort:                    ;                     （原狀）
        rdreg epc
        rawfix
        rdreg cause
        rawfix                    ; epc cause
        jmp rt.trap.halt

rt.trap.default:                  ; epc cause NIL
        drop                      ; epc cause
rt.trap.halt:
        ; 之後要在硬體上顯示錯誤，就在這裡加：
        ; 例如把 cause 和 epc 寫到 7 段顯示器或 LED 的 MMIO 位址。
        halt


; rt.set_trap_handler(cause, handler)：給 Lisp 呼叫
;
;   cause    fixnum，1..128；超出範圍 -> BOUNDS（在 ldarg 255）
;   handler  closure，或 NIL（拿掉 handler）；其他 -> TYPE_ERROR（在 car）
;   回傳     原本掛著的 handler（NIL 或 closure），方便之後恢復
;
; 錯誤用「真的會 fault 的指令」觸發，不用 trap（理由見檔案開頭的規則）。
; 如果 BOUNDS / TYPE_ERROR 的 handler 回傳 skip，這裡會回傳 NIL。
;
; 不能用 mem-set!：它會對值做 fixraw，closure 的 pointer 會被破壞。
; 中間的 raw 位址只活在幾條指令之間，沒有 GC point。

;! (extern (set-trap-handler cause handler) rt.set_trap_handler)
rt.set_trap_handler:
        ldarg 0
        pushi 1
        fxlt                      ; cause < 1（不是 fixnum 的話這裡就 TYPE_ERROR）
        brtrue rt.set_trap_handler.bad_cause
        ldarg 0
        pushi 128
        fxgt                      ; cause > 128
        brtrue rt.set_trap_handler.bad_cause
        ldarg 1
        pushnil
        eq
        brtrue rt.set_trap_handler.ok     ; NIL 可以
        ldarg 1
        tagp closure
        brnil rt.set_trap_handler.bad_handler
rt.set_trap_handler.ok:
        ldarg 0
        fixraw
        pushraw 2
        rshl
        pushraw rt.handlers
        radd                      ; a'                  （&handlers[cause]，raw）
        dup                       ; a' a'
        load_32                   ; a' old
        swap                      ; old a'
        ldarg 1                   ; old a' handler
        store_32                  ; old
        ret
rt.set_trap_handler.bad_cause:
        ldarg 255                 ; 只有 2 個參數：BOUNDS
        pushnil                   ; skip 之後從這裡繼續：回傳 NIL
        ret
rt.set_trap_handler.bad_handler:
        pushnil
        car                       ; NIL 不是 cons：TYPE_ERROR
        ret                       ; skip 之後 stack top 是 NIL：回傳 NIL


; rt.handlers：cause c 的 handler 在 rt.handlers + 4 * c
; 初始全部是 NIL（(0 << 3) | 0b110 = 6）
rt.handlers:
        .word 6               ; 0：reset，不會用到
        .word 6               ; 1：TYPE_ERROR
        .word 6               ; 2：OVERFLOW
        .word 6               ; 3：DIV_ZERO
        .word 6               ; 4：BOUNDS
        .word 6               ; 5：HEAP_FULL
        .word 6               ; 6：INVALID
        .word 6               ; 7：ALIGNMENT
        .word 6               ; 8：BAD_FRAME
        .word 6               ; 9：UNIMPL
        .word 6               ; 10：reserved
        .word 6               ; 11：reserved
        .word 6               ; 12：reserved
        .word 6               ; 13：reserved
        .word 6               ; 14：reserved
        .word 6               ; 15：reserved
        .word 6               ; 16：VBLANK
        .word 6               ; 17：reserved
        .word 6               ; 18：reserved
        .word 6               ; 19：reserved
        .word 6               ; 20：reserved
        .word 6               ; 21：reserved
        .word 6               ; 22：reserved
        .word 6               ; 23：reserved
        .word 6               ; 24：reserved
        .word 6               ; 25：reserved
        .word 6               ; 26：reserved
        .word 6               ; 27：reserved
        .word 6               ; 28：reserved
        .word 6               ; 29：reserved
        .word 6               ; 30：reserved
        .word 6               ; 31：reserved
        .word 6               ; 32：reserved
        .word 6               ; 33：reserved
        .word 6               ; 34：reserved
        .word 6               ; 35：reserved
        .word 6               ; 36：reserved
        .word 6               ; 37：reserved
        .word 6               ; 38：reserved
        .word 6               ; 39：reserved
        .word 6               ; 40：reserved
        .word 6               ; 41：reserved
        .word 6               ; 42：reserved
        .word 6               ; 43：reserved
        .word 6               ; 44：reserved
        .word 6               ; 45：reserved
        .word 6               ; 46：reserved
        .word 6               ; 47：reserved
        .word 6               ; 48：reserved
        .word 6               ; 49：reserved
        .word 6               ; 50：reserved
        .word 6               ; 51：reserved
        .word 6               ; 52：reserved
        .word 6               ; 53：reserved
        .word 6               ; 54：reserved
        .word 6               ; 55：reserved
        .word 6               ; 56：reserved
        .word 6               ; 57：reserved
        .word 6               ; 58：reserved
        .word 6               ; 59：reserved
        .word 6               ; 60：reserved
        .word 6               ; 61：reserved
        .word 6               ; 62：reserved
        .word 6               ; 63：reserved
        .word 6               ; 64：reserved
        .word 6               ; 65：reserved
        .word 6               ; 66：reserved
        .word 6               ; 67：reserved
        .word 6               ; 68：reserved
        .word 6               ; 69：reserved
        .word 6               ; 70：reserved
        .word 6               ; 71：reserved
        .word 6               ; 72：reserved
        .word 6               ; 73：reserved
        .word 6               ; 74：reserved
        .word 6               ; 75：reserved
        .word 6               ; 76：reserved
        .word 6               ; 77：reserved
        .word 6               ; 78：reserved
        .word 6               ; 79：reserved
        .word 6               ; 80：reserved
        .word 6               ; 81：reserved
        .word 6               ; 82：reserved
        .word 6               ; 83：reserved
        .word 6               ; 84：reserved
        .word 6               ; 85：reserved
        .word 6               ; 86：reserved
        .word 6               ; 87：reserved
        .word 6               ; 88：reserved
        .word 6               ; 89：reserved
        .word 6               ; 90：reserved
        .word 6               ; 91：reserved
        .word 6               ; 92：reserved
        .word 6               ; 93：reserved
        .word 6               ; 94：reserved
        .word 6               ; 95：reserved
        .word 6               ; 96：reserved
        .word 6               ; 97：reserved
        .word 6               ; 98：reserved
        .word 6               ; 99：reserved
        .word 6               ; 100：reserved
        .word 6               ; 101：reserved
        .word 6               ; 102：reserved
        .word 6               ; 103：reserved
        .word 6               ; 104：reserved
        .word 6               ; 105：reserved
        .word 6               ; 106：reserved
        .word 6               ; 107：reserved
        .word 6               ; 108：reserved
        .word 6               ; 109：reserved
        .word 6               ; 110：reserved
        .word 6               ; 111：reserved
        .word 6               ; 112：reserved
        .word 6               ; 113：reserved
        .word 6               ; 114：reserved
        .word 6               ; 115：reserved
        .word 6               ; 116：reserved
        .word 6               ; 117：reserved
        .word 6               ; 118：reserved
        .word 6               ; 119：reserved
        .word 6               ; 120：reserved
        .word 6               ; 121：reserved
        .word 6               ; 122：reserved
        .word 6               ; 123：reserved
        .word 6               ; 124：reserved
        .word 6               ; 125：reserved
        .word 6               ; 126：reserved
        .word 6               ; 127：reserved
        .word 6               ; 128：USER

; 接在這份後面組譯的成為整份程式最開始的地方
lisp.start:
