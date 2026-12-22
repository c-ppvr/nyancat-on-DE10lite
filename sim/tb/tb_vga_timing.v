`timescale 1ns/1ps

module tb_vga_timing;
    reg clock = 0;
    always #5 clock = ~clock;
    reg reset;

    wire [9:0] x;
    wire [9:0] y;
    wire active;
    wire hsync;
    wire vsync;
    wire vblank;

    integer errors = 0;

    vga_timing u_vga_timing(
        .clock(clock),
        .reset(reset),
        .x(x),
        .y(y),
        .active(active),
        .hsync(hsync),
        .vsync(vsync),
        .vblank(vblank)
    );

    task init;
        begin
            reset = 1'b1;
            #20 reset = 1'b0;
        end
    endtask

    function integer check_xy;
        input [9:0] ex;
        input [9:0] ey;
        integer e_active, e_hsync, e_vsync, e_vblank;
        begin
            check_xy = 0;
            if (x !== ex || y !== ey) begin
                $display("FAIL: (x, y) = (%0d, %0d), expected (%0d, %0d)", x, y, ex, ey);
                check_xy = 1;
            end
            else begin 
                e_active = ex < 640 && ey < 480;
                e_hsync = !(ex >= 656 && ex < 752);
                e_vsync = !(ey >= 490 && ey < 492);
                e_vblank = ex === 0 && ey === 480;
                if (active !== e_active) begin
                    $display("FAIL at (%0d, %0d): active = %0d, expected %0d", ex, ey, active, e_active);
                    check_xy = 1;  
                end
                if (hsync !== e_hsync) begin
                    $display("FAIL at (%0d, %0d): hsync = %0d, expected %0d", ex, ey, hsync, e_hsync);
                    check_xy = 1;  
                end
                if (vsync !== e_vsync) begin
                    $display("FAIL at (%0d, %0d): vsync = %0d, expected %0d", ex, ey, vsync, e_vsync);
                    check_xy = 1;  
                end
                if (vblank !== e_vblank) begin
                    $display("FAIL at (%0d, %0d): vblank = %0d, expected %0d", ex, ey, vblank, e_vblank);
                    check_xy = 1;  
                end
            end
        end
    endfunction

    task test_normal;
        integer i, j, active_count, hsync_count, vsync_count, vblank_count;
        begin
            active_count = 0;
            hsync_count = 0;
            vsync_count = 0;
            vblank_count = 0;
            for (i = 0; i < 525; i = i + 1) begin
                for (j = 0; j < 800; j = j + 1) begin
                    errors = errors + check_xy(j, i);
                    active_count = active_count + active;
                    hsync_count = hsync_count + 1 - hsync;
                    vsync_count = vsync_count + 1 - vsync;
                    vblank_count = vblank_count + vblank;
                    #10;
                end
            end
            if (active_count !== 640 * 480) begin
                $display("FAIL: active_count = %0d, expected %0d", active_count, 640 * 480);
                errors = errors + 1;
            end
            if (hsync_count !== 96 * 525) begin
                $display("FAIL: hsync_count = %0d, expected %0d", hsync_count, 96 * 525);
                errors = errors + 1;
            end
            if (vsync_count !== 2 * 800) begin
                $display("FAIL: vsync_count = %0d, expected %0d", vsync_count, 2 * 800);
                errors = errors + 1;
            end
            if (vblank_count !== 1) begin
                $display("FAIL: vblank_count = %0d, expected 1", vblank_count);
                errors = errors + 1;
            end
        end
    endtask

    task test_reset_held;
        begin
            #200;
            reset = 1'b1;
            #10;
            repeat (100) begin
                #(1 + {$random} % 50);
                errors = errors + check_xy(0, 0);
            end
        end
    endtask

    initial begin
        init;
        test_normal;
        test_normal;
        test_reset_held;
        if (errors == 0) begin
            $display("PASS");
        end
        else begin
            $display("FAIL: %0d total errors.", errors);
        end
        $finish;
    end
    
endmodule
