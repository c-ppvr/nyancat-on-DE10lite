; Lisp runtime：整數的小函式（tools/lispc/rt/README.md）
;
; 這個檔案的函式都不配置記憶體，也不 call 別的函式，所以中間不會觸發 GC。
; operand stack 上短暫出現的 raw value（移位量、fixraw 的結果）都在 ret 之前用掉；
; local 裡只放 FIXNUM。
; 也不用 [opt] 指令（fxmul、fxdiv、fxmod），min 版 CPU 上不會觸發 UNIMPL。
; 參數不是 FIXNUM 時，第一條碰到它的 FIXNUM 指令觸發 TYPE_ERROR。

; rt.abs(x)：|x|。x 是最小的 FIXNUM（-268435456）時 fxneg 觸發 OVERFLOW，和 (- x) 一樣。
;! (extern (abs x) rt.abs)
rt.abs:
        ldarg 0
        dup
        pushi 0
        fxlt                        ; x (x < 0)
        brnil rt.abs.done           ; x
        fxneg                       ; -x
rt.abs.done:
        ret

; rt.min(a, b)：比較小的那個；一樣大時回傳 a。
;! (extern (min a b) rt.min)
rt.min:
        ldarg 0
        ldarg 1
        fxle                        ; (a <= b)
        brnil rt.min.b
        ldarg 0
        ret
rt.min.b:
        ldarg 1
        ret

; rt.max(a, b)：比較大的那個；一樣大時回傳 a。
;! (extern (max a b) rt.max)
rt.max:
        ldarg 0
        ldarg 1
        fxge                        ; (a >= b)
        brnil rt.max.b
        ldarg 0
        ret
rt.max.b:
        ldarg 1
        ret

; rt.clamp(x, lo, hi)：x < lo 時回傳 lo，x > hi 時回傳 hi，否則回傳 x。
; 不檢查 lo <= hi。x < lo 時不會讀到 hi，所以 hi 的型別只在用到時才檢查。
;! (extern (clamp x lo hi) rt.clamp)
rt.clamp:
        ldarg 0
        ldarg 1
        fxlt                        ; (x < lo)
        brtrue rt.clamp.lo
        ldarg 0
        ldarg 2
        fxgt                        ; (x > hi)
        brtrue rt.clamp.hi
        ldarg 0
        ret
rt.clamp.lo:
        ldarg 1
        ret
rt.clamp.hi:
        ldarg 2
        ret

; rt.signum(x)：x < 0 時 -1，x = 0 時 0，x > 0 時 1。
;! (extern (signum x) rt.signum)
rt.signum:
        ldarg 0
        pushi 0
        fxlt                        ; (x < 0)
        brtrue rt.signum.neg
        ldarg 0
        pushi 0
        fxgt                        ; (x > 0)
        brtrue rt.signum.pos
        pushi 0
        ret
rt.signum.neg:
        pushi -1
        ret
rt.signum.pos:
        pushi 1
        ret

; rt.is_zero(x)：x = 0 時 #t，否則 #nil。
;! (extern (zero? x) rt.is_zero)
rt.is_zero:
        ldarg 0
        pushi 0
        fxeq
        ret

; rt.is_even(x)：x 是偶數時 #t。fixraw 檢查型別並去掉 tag，
; 負數是二補數，最低位元一樣代表奇偶。
;! (extern (even? x) rt.is_even)
rt.is_even:
        ldarg 0
        fixraw                      ; raw x
        pushraw 1
        rand                        ; raw (x & 1)
        pushraw 0
        req                         ; ((x & 1) = 0)
        ret

; rt.is_odd(x)：x 是奇數時 #t。
;! (extern (odd? x) rt.is_odd)
rt.is_odd:
        ldarg 0
        fixraw
        pushraw 1
        rand
        pushraw 1
        req                         ; ((x & 1) = 1)
        ret

; rt.isqrt(n)：不大於 √n 的最大整數，n >= 0。
; 逐位元開方：bit 從 4^13 = 2^26 開始（n 最大 2^28 - 1，4^14 已經超過），每圈除以 4。
;   num >= res + bit 時：num -= res + bit，res = res / 2 + bit
;   否則：res = res / 2
; 做完 14 圈 res 就是答案。中間的值都不超過 2^28 - 1，一直是 FIXNUM。
; FIXNUM 往右移：rsar 之後低 3 位元可能有資料掉進來，用 settag fixnum 清掉（codegen.md 的 shr）。
; n < 0 時故意對 #nil 做 fixraw，觸發 TYPE_ERROR。
;! (extern (isqrt n) rt.isqrt)
rt.isqrt:
        enter 3                     ; local 0 = num，1 = res，2 = bit
        ldarg 0
        dup
        pushi 0
        fxlt                        ; n (n < 0)
        brtrue rt.isqrt.neg         ; n
        stlocal 0                   ; num = n
        pushi 0
        stlocal 1                   ; res = 0
        pushi 1
        pushraw 26
        rshl                        ; FIXNUM 2^26：tag 是 000，整個字左移還是 FIXNUM
        stlocal 2                   ; bit = 2^26
rt.isqrt.loop:
        ldlocal 2
        pushi 0
        fxeq
        brtrue rt.isqrt.done        ; bit = 0 就做完了
        ldlocal 1
        ldlocal 2
        fxadd                       ; t = res + bit
        dup
        ldlocal 0                   ; t t num
        fxle                        ; t (t <= num)
        brnil rt.isqrt.smaller      ; t
        ldlocal 0
        swap                        ; num t
        fxsub
        stlocal 0                   ; num = num - t
        ldlocal 1
        pushraw 1
        rsar
        settag fixnum               ; res / 2
        ldlocal 2
        fxadd
        stlocal 1                   ; res = res / 2 + bit
        jmp rt.isqrt.next
rt.isqrt.smaller:
        drop
        ldlocal 1
        pushraw 1
        rsar
        settag fixnum
        stlocal 1                   ; res = res / 2
rt.isqrt.next:
        ldlocal 2
        pushraw 2
        rsar
        settag fixnum
        stlocal 2                   ; bit = bit / 4
        jmp rt.isqrt.loop
rt.isqrt.done:
        ldlocal 1
        ret
rt.isqrt.neg:
        pushnil
        fixraw                      ; TYPE_ERROR，不會往下走

; rt.xorshift(s)：29 位元 xorshift，回傳 s 的下一個狀態。
; 把 FIXNUM 的 29 位元 payload 看成無號數 u：
;   u ^= (u << 13) & (2^29 - 1)；u ^= u >> 9；u ^= (u << 6) & (2^29 - 1)
; (13, 9, 6) 這組移位量的週期是 2^29 - 1：除了 0 以外的值都會輪到一次。
; s = 0 時永遠是 0，種子不要用 0。
; 直接在 tag 過的字上算（字 = u << 3，低 3 位元是 0）：
;   左移：超過 32 位元的部分掉出去，等於 & (2^29 - 1)；低 3 位元還是 0。
;   右移：u 的低位元會掉進低 3 位元，用 settag fixnum 清掉。
;   rxor 兩個低 3 位元是 0 的字，結果的低 3 位元還是 0，仍是 FIXNUM。
; 回傳值是 29 位元有號的 FIXNUM，可能是負數。要 0 到 2^k - 1 的數就 (logand s (2^k - 1))。
; rt 自己不存狀態：rt 的 .word 不是 GC 的 root，狀態由程式放在自己的變數裡。
;! (extern (xorshift s) rt.xorshift)
rt.xorshift:
        ldarg 0
        dup
        fixraw                      ; 只用來檢查型別
        drop                        ; w
        dup
        pushraw 13
        rshl
        rxor                        ; w ^= w << 13
        dup
        pushraw 9
        rshr
        settag fixnum
        rxor                        ; w ^= w >> 9（低 3 位元清掉）
        dup
        pushraw 6
        rshl
        rxor                        ; w ^= w << 6
        ret
