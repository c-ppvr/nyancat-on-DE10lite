; handlers.asm：trap 的骨架
;
; 這個檔要放在組譯輸入的「最前面」，原因有兩個：
;   - 向量表必須從位址 0 開始。
;   - 存放區用 load_abs / store_abs 存取，位址是 U16。
; codegen 的輸出接在它後面，而且 codegen 不能再輸出
; `jmp lisp.start` 和 `.org 516`（向量表改由這裡提供）。
;
; 結構：
;   向量表（0..515）     每個 cause 都跳到 rt.dispatch，0 號跳到 lisp.start
;   rt.dispatch          把被中斷的程式的暫存器存進存放區，換到 OS stack，
;                        讀 CAUSE，查 rt.handlers，呼叫 handler，依回傳值處理
;   rt.trap.exit         共用的出口：從存放區讀回暫存器，最後讀回 SP，再 iret
;   rt.trap.halt         把 cause 和 EPC 寫到七段顯示器，然後停機
;   rt.set_trap_handler  給 Lisp 呼叫，掛上 handler，回傳原本的 handler
;   rt.handlers          129 個 word，初始全部是 NIL（沒有人掛）
;   存放區               9 個 word，從 rt.saved_sp 開始，
;                        第 i 格放暫存器編號 i（照 fields.sysreg）
;   rt.hex7seg           16 個 word，十六進位數字 0..F 的七段碼
;
; OS stack：
;   handler 在 OS stack 上執行。rt.dispatch 存完暫存器後把 SP 設成 0xF800，
;   OS stack 使用 0xF800..0xFBFF。
;   沒有 OS 的 Lisp 程式（測試、IDE）也會走到這段，所以這些程式
;   不能使用 0xF800..0xFBFF。
;   換 stack 時，pushraw 會寫到被中斷的程式 SP 上面那一個 word。
;
; 暫存器的存與還：
;   進來時把 SP、FP、HP、HL、ENV、EPC、GB 存進存放區。
;   出口照存放區的值寫回這些暫存器，最後寫回 SP，然後 iret。
;   所以 handler 裡對這些暫存器的改變，離開 trap 時都會被蓋掉：
;     - callc 回來時，ret 換回的 FP、ENV 會被蓋掉。這是刻意的：
;       開機和切換 task 就是靠改存放區，決定 iret 之後回到哪裡。
;     - GB 在出口換回原本的值。
;     - HP、HL 也會換回存放區的值。HEAP_FULL 的 handler 做完 GC 後，
;       要把新的 HP、HL 寫進 rt.saved_hp、rt.saved_hl。
;   要改 iret 之後的暫存器，就改存放區。
;   os/sys.asm 的 saved-ref 用 rt.saved_sp + 4i 找第 i 格。
;
; handler 的規則：
;   呼叫方式  (handler cause epc)，cause 和 epc 都是 fixnum
;   回傳值    0 = resume：回到 EPC
;                 硬體 fault：重新執行出錯的指令（例如 GC 完重新配置）
;                 trap user、中斷：EPC 本來就指向下一條，所以是繼續往下執行
;             1 = skip：跳過出錯的指令
;                 只對硬體 fault（cause < 16）有作用：rt.saved_epc + 4
;                 trap user、中斷：跟 0 一樣，不會多跳過一條
;             其他（包括非 fixnum）= abort：跟沒有人掛一樣，停機
;
; 規則：軟體只用 `trap user`，不要用 `trap` 觸發 fault 的 cause
;   （例如 `trap bounds`）。trap 指令的 EPC 指向下一條，但 CAUSE 跟硬體
;   fault 一樣，dispatcher 分不出來，skip 就會多跳過一條指令。
;   軟體要回報錯誤時，執行一條真的會 fault 的指令，或用 `trap user`。
;   這樣 cause < 16 一定是硬體 fault，cause >= 16 一定是中斷或 trap user。
;
; trap 裡只能用一部分 Lisp：
;   handler 執行時 in_trap = 1，任何 fault 都會直接 HALT。所以 handler 裡：
;     - 不能配置記憶體
;     - 不能用硬體沒實作的 [opt] 指令
;     - 不能發生型別錯誤或 overflow
;     - 不能執行 trap
;   OS stack 只有 1 KB（0xF800..0xFBFF），handler 的呼叫不能太深。
;   除了 HEAP_FULL 的 handler，其他 handler 都不能做 GC，
;   因為 fault 可能發生在一段 raw 序列的中間。
;   HEAP_FULL 的 handler 做 GC 時要注意：
;     - SP 指向 OS stack。被中斷的程式的 stack 頂端在 rt.saved_sp。
;     - 被中斷的程式的 ENV 在 rt.saved_env。
;     - 新的 HP、HL 要寫回存放區。
;
; 停機時（沒有人掛，或 handler 回傳 abort）：
;   七段顯示器：HEX5、HEX4 是 cause，HEX3..HEX0 是 EPC 的低 16 位元（十六進位）
;   stack top 是 cause（fixnum），下面是 epc（fixnum）。這時 SP 在 OS stack 上。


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
; 進來時 operand stack 是被中斷的程式的狀態（precise）。
; 先把暫存器存進存放區，再換到 OS stack，之後的東西都推在 OS stack 上。
; 離開時，被中斷的程式的狀態由存放區還原：SP 從存放區讀回來。
; OS stack 上剩下什麼都沒關係，只要不 underflow。
; 存下的 raw 值只在存放區，不在任何 stack 上。
; rdreg 讀出、推在 OS stack 上的 raw 值，都在 callc 之前轉成 fixnum 或用掉了。
rt.dispatch:
        ; 1. 存下被中斷的程式的暫存器。這之前不能推任何東西。
        ;    rdreg sp 推的是執行這條指令之前的 SP，所以 SP 要第一個存。
        ;    之後每組 rdreg / store_abs 是一推一拿，SP 不變。
        rdreg sp
        store_abs rt.saved_sp
        rdreg fp
        store_abs rt.saved_fp
        rdreg hp
        store_abs rt.saved_hp
        rdreg hl
        store_abs rt.saved_hl
        rdreg env
        store_abs rt.saved_env
        rdreg epc
        store_abs rt.saved_epc
        rdreg gb
        store_abs rt.saved_gb
        ; 2. 換到 OS stack。
        ;    pushraw 會寫到被中斷的程式 SP 上面那一格（9a 的代價）。
        pushraw 63488             ; 0xF800
        wrreg sp                  ;                     （OS stack，空的）
        ; 3. 查表，呼叫 handler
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
        ; callc 回來時，ret 換回的 FP、ENV 之後會被出口蓋掉（刻意的，見檔案開頭）。
        ; 用 eq，不用 fxeq：fxeq 會檢查型別，handler 回傳非 fixnum 時會在
        ; in_trap = 1 的狀態下觸發 TYPE_ERROR，變成 nested fault。
        ; eq 只比較 bit pattern，非 fixnum 一律不相等，自然落到 abort。
        dup
        pushi 0
        eq
        brtrue rt.trap.exit       ; action              （resume：留在 OS stack 上沒關係）
        pushi 1
        eq
        brtrue rt.trap.skip       ;                     （OS stack，空的）
        jmp rt.trap.abort         ;                     （OS stack，空的）

rt.trap.skip:                     ;                     （OS stack）
        ; CAUSE 暫存器到這裡還是對的：in_trap = 1 時不會再有 trap 進來。
        rdreg cause
        pushraw 16
        rult                      ; cause < 16：硬體 fault
        brnil rt.trap.exit        ; 中斷或 trap user：EPC 已經是下一條
        ; 改存放區，不改 EPC 暫存器：出口會用存放區的值把 EPC 蓋掉。
        load_abs rt.saved_epc
        pushraw 4
        radd
        store_abs rt.saved_epc
        ; 往下接到出口

; rt.trap.exit：resume 和 skip 共用的出口
;   iret 只做 PC = EPC，所以 EPC 一定要在 iret 之前寫回。
;   SP 最後才寫回：寫回之後就回到被中斷的程式的 stack。
rt.trap.exit:                     ;                     （OS stack，剩什麼都沒關係）
        load_abs rt.saved_fp
        wrreg fp
        load_abs rt.saved_env
        wrreg env
        load_abs rt.saved_epc
        wrreg epc
        load_abs rt.saved_hp
        wrreg hp
        load_abs rt.saved_hl
        wrreg hl
        load_abs rt.saved_gb
        wrreg gb                  ; GB 換回原本的值
        load_abs rt.saved_sp
        wrreg sp                  ; 回到被中斷的程式的 stack
        iret

rt.trap.abort:                    ;                     （OS stack，空的）
        rdreg epc
        rawfix
        rdreg cause
        rawfix                    ; epc cause
        jmp rt.trap.halt

rt.trap.default:                  ; epc cause NIL       （OS stack）
        drop                      ; epc cause
rt.trap.halt:                     ; epc cause           （OS stack）
        ; 七段顯示器：HEX5、HEX4 = cause，HEX3..HEX0 = EPC 的低 16 位元。
        ; 每一位：移位、取 4 bits、查 rt.hex7seg、寫進 MMIO。
        ; 直接讀 CAUSE、EPC 暫存器，值跟 stack 上的一樣。
        ; 每一段都一推一拿，stack 上的 epc cause 不動。
        rdreg cause               ; HEX5：cause[7:4]
        pushraw 4
        rshr
        pushraw 15
        rand
        pushraw 2
        rshl
        pushraw rt.hex7seg
        radd
        load_32
        store_abs 65316           ; 0xFF24

        rdreg cause               ; HEX4：cause[3:0]
        pushraw 15
        rand
        pushraw 2
        rshl
        pushraw rt.hex7seg
        radd
        load_32
        store_abs 65312           ; 0xFF20

        rdreg epc                 ; HEX3：epc[15:12]
        pushraw 12
        rshr
        pushraw 15
        rand
        pushraw 2
        rshl
        pushraw rt.hex7seg
        radd
        load_32
        store_abs 65308           ; 0xFF1C

        rdreg epc                 ; HEX2：epc[11:8]
        pushraw 8
        rshr
        pushraw 15
        rand
        pushraw 2
        rshl
        pushraw rt.hex7seg
        radd
        load_32
        store_abs 65304           ; 0xFF18

        rdreg epc                 ; HEX1：epc[7:4]
        pushraw 4
        rshr
        pushraw 15
        rand
        pushraw 2
        rshl
        pushraw rt.hex7seg
        radd
        load_32
        store_abs 65300           ; 0xFF14

        rdreg epc                 ; HEX0：epc[3:0]
        pushraw 15
        rand
        pushraw 2
        rshl
        pushraw rt.hex7seg
        radd
        load_32
        store_abs 65296           ; 0xFF10
                                  ; epc cause           （跟進來時一樣）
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


; 存放區：第 i 格放暫存器編號 i（照 fields.sysreg），位址是 rt.saved_sp + 4i。
; 5 號（TVEC）和 7 號（CAUSE）不存，但格子一定要留著。
; os/sys.asm 的 saved-ref 用 rt.saved_sp + 4i 找格子，少了空格，後面幾格的位置就錯了。
; 只用 load_abs / store_abs 存取（U16 位址），所以這個檔要排在最前面。
; 裡面放的是 raw 值，不是 Lisp 值。
rt.saved_sp:
        .word 0               ; 0：SP
rt.saved_fp:
        .word 0               ; 1：FP
rt.saved_hp:
        .word 0               ; 2：HP
rt.saved_hl:
        .word 0               ; 3：HL
rt.saved_env:
        .word 0               ; 4：ENV
        .word 0               ; 5：TVEC（不存，空格）
rt.saved_epc:
        .word 0               ; 6：EPC
        .word 0               ; 7：CAUSE（不存，空格）
rt.saved_gb:
        .word 0               ; 8：GB


; rt.hex7seg：十六進位數字 d 的七段碼在 rt.hex7seg + 4 * d
; 0 是亮。bit 0..6 = 段 a..g。b、d 用小寫。
rt.hex7seg:
        .word 64              ; 0  0x40
        .word 121             ; 1  0x79
        .word 36              ; 2  0x24
        .word 48              ; 3  0x30
        .word 25              ; 4  0x19
        .word 18              ; 5  0x12
        .word 2               ; 6  0x02
        .word 120             ; 7  0x78
        .word 0               ; 8  0x00
        .word 16              ; 9  0x10
        .word 8               ; A  0x08
        .word 3               ; b  0x03
        .word 70              ; C  0x46
        .word 33              ; d  0x21
        .word 6               ; E  0x06
        .word 14              ; F  0x0E

; 接在這份後面組譯的成為整份程式最開始的地方
lisp.start:
