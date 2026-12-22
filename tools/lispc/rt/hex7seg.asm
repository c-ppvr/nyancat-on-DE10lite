; hex7seg.asm：十六進位數字 0..F 的七段碼表
;
; handlers.asm 的 rt.trap.halt 停機時用它把 cause 和 EPC 寫到七段顯示器。
; 每個 Lisp 程式都要和 handlers.asm 一起組譯，放在 codegen 的輸出之後
; （不能緊接在 handlers.asm 後面：reset 跳到 lisp.start，會跑進表裡）。
; rt.trap.halt 用 pushraw 取表的位址，位址是 U16，所以要在 0x10000 以下。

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
