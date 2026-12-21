; Lisp runtime：程式自己讀寫的 I/O 暫存器（tools/lispc/rt/README.md）
;
; 位址照 docs/interfaces.md 的「程式看到的東西」。這些暫存器都在前 64 KB，
; load_abs、store_abs 一條指令就讀寫得到。
; 這裡只放程式自己用的：開關、KEY1 目前的電位、交換畫面的請求。
; 按鈕的邊緣偵測、七段顯示十進位是 OS 的 I/O 程式，AI 不寫，這個檔案裡沒有；
; 七段和 LEDR 哪些給程式用還沒定（interfaces.md 還沒定的第 8、10 項），也先不放。
;
; 這些函式都不配置記憶體，也不 call 別的函式。load_abs 讀到的是 raw value，
; 在 ret 之前都已經變成 FIXNUM 或 #t、#nil。

; rt.read_sw()：SW9–SW0，0 到 1023 的 FIXNUM。bit 9–0 以外的位元不用。
;! (extern (read-sw) rt.read_sw)
rt.read_sw:
        load_abs 0xFF00             ; raw SW
        pushraw 0x3FF
        rand                        ; 只留 bit 9–0
        rawfix                      ; 最大 1023，不會 OVERFLOW
        ret

; rt.key1_down()：KEY1 現在按著時 #t，否則 #nil。KEY 按下是 0（bit 1 是 KEY1）。
; 只讀目前的電位，不做邊緣偵測。
;! (extern (key1-down?) rt.key1_down)
rt.key1_down:
        load_abs 0xFF04             ; raw KEY
        pushraw 2
        rand                        ; raw (KEY & 2)，按著時是 0
        pushraw 0
        req
        ret

; rt.swap_request()：請求在下一次 vblank 交換這個 task 的畫面（寫任何值都可以）。回傳 #nil。
;! (extern (swap-request!) rt.swap_request)
rt.swap_request:
        pushi 0
        store_abs 0xFF48
        pushnil
        ret

; rt.swap_pending()：請求還沒被處理（記號還在）時 #t，已經交換了時 #nil。
; 讀回的 bit 0 是目前 task 的記號。
;! (extern (swap-pending?) rt.swap_pending)
rt.swap_pending:
        load_abs 0xFF48
        pushraw 1
        rand                        ; raw bit 0
        pushraw 1
        req
        ret

; rt.debug_out(x)：用 out 把 x 整個 32 位元的字（含 tag）送出去，回傳 x。
; 只給模擬器除錯用：模擬器沒開 --min 時印出 `out 0x........`。
; out 是 [opt]，板子上的 min 版 CPU 觸發 UNIMPL，OS v1 當成錯誤停下來。
;! (extern (debug-out x) rt.debug_out)
rt.debug_out:
        ldarg 0
        out
        ldarg 0
        ret
