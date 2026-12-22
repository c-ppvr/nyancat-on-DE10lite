; Lisp runtime：frame buffer（tools/lispc/rt/README.md）
;
; frame buffer 視窗照 docs/interfaces.md：0x0010_0000 起 2,400 個字，只能寫；
; 第 y 行（0–119）的第 w 個字（0–19）在 0x0010_0000 + 4 × (y × 20 + w)。
; 一個字裡 8 個像素怎麼排、16 色是哪些還沒定（interfaces.md 還沒定的第 1、2 項），
; 所以這裡只處理整個字，不畫單一像素。
;
; 這些函式都不配置記憶體，也不 call 別的函式，中間的 raw value 不會碰到 GC。
; 0x0010_0000 超過 pushraw 的 16 位元，用 pushraw 16、pushraw 16、rshl 做出來。

; rt.fb_addr(y, w)：第 y 行第 w 個字的位址（FIXNUM），給 mem-set2! 用。
; 不檢查 y、w 的範圍，和 mem-set! 一樣。
; y × 20 用 y × 16 + y × 4 算，不用 fxmul（[opt]）。
;! (extern (fb-addr y w) rt.fb_addr)
rt.fb_addr:
        ldarg 0
        fixraw                      ; y
        dup
        pushraw 4
        rshl                        ; y  y×16
        swap
        pushraw 2
        rshl                        ; y×16  y×4
        radd                        ; y×20
        ldarg 1
        fixraw
        radd                        ; y×20 + w
        pushraw 2
        rshl                        ; 4 × (y×20 + w)
        pushraw 16
        pushraw 16
        rshl                        ; 0x0010_0000
        radd
        rawfix                      ; 位址在 256 MB 以下，是 FIXNUM
        ret

; rt.fb_fill(hi, lo)：2,400 個字都寫成「高 16 位元 hi、低 16 位元 lo」，回傳 #nil。
; hi、lo 的意思和 mem-set2! 一樣（codegen.md「32 位元的字」）：lo 沒有遮掉高位元，
; 要放 0 到 65535。寫的是目前 task 的背面，要 swap-request! 才看得到。
;! (extern (fb-fill hi lo) rt.fb_fill)
rt.fb_fill:
        ldarg 1
        fixraw                      ; lo
        ldarg 0
        fixraw                      ; lo hi
        pushraw 16
        rshl                        ; lo  hi<<16
        ror                         ; word（raw）
        pushraw 0                   ; word off（off 從 0 到 0x257C）
rt.fb_fill.loop:
        dup                         ; word off off
        pushraw 16
        pushraw 16
        rshl                        ; word off off 0x0010_0000
        ror                         ; word off addr（off < 0x0010_0000，OR 等於加）
        pick 2                      ; word off addr word
        store_32                    ; word off
        pushraw 4
        radd                        ; word off+4
        dup
        pushraw 0x2580              ; 2400 × 4
        req
        brnil rt.fb_fill.loop       ; word off
        drop
        drop
        pushnil
        ret
