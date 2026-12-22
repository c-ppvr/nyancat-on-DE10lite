; hex7seg.asm：十六進位數字 0..F 的七段碼表
;
; handlers.asm 的 rt.trap.halt 停機時用它把 cause 和 EPC 寫到七段顯示器。
; 每個 Lisp 程式都要和 handlers.asm 一起組譯，放在 codegen 的輸出之後
; （不能緊接在 handlers.asm 後面：reset 跳到 lisp.start，會跑進表裡）。
; rt.trap.halt 用 pushraw 取表的位址，位址是 U16，所以要在 0x10000 以下。

; rt.hex7seg：十六進位數字 d 的七段碼在 rt.hex7seg + 4 * d
; 0 是亮。bit 0..6 = 段 a..g，bit 7 = 小數點。b、d 用小寫。
; 小數點不亮，所以每格的 bit 7 都是 1（docs/os.md 第 4b 題）。
rt.hex7seg:
        .word 192           ; 0  0xC0
        .word 249           ; 1  0xF9
        .word 164           ; 2  0xA4
        .word 176           ; 3  0xB0
        .word 153           ; 4  0x99
        .word 146           ; 5  0x92
        .word 130           ; 6  0x82
        .word 248           ; 7  0xF8
        .word 128           ; 8  0x80
        .word 144           ; 9  0x90
        .word 136           ; A  0x88
        .word 131           ; b  0x83
        .word 198           ; C  0xC6
        .word 161           ; d  0xA1
        .word 134           ; E  0x86
        .word 142           ; F  0x8E
