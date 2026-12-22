module vga_timing (
    input  wire      clock,
    input  wire      reset,
    output reg [9:0] x,
    output reg [9:0] y,
    output wire      active,
    output wire      hsync,
    output wire      vsync,
    output wire      vblank
);

always @(posedge clock) begin
    if (reset) begin
        x <= 10'd0;
        y <= 10'd0;
    end
    else begin
        if (x == 10'd799) begin
            x <= 10'd0;
            if (y == 10'd524) begin
                y <= 10'd0;
            end
            else begin
                y <= y + 10'd1;
            end
        end
        else begin
            x <= x + 10'd1;
        end
    end
end

assign active = x < 10'd640 && y < 10'd480;
assign hsync  = !(x >= 10'd656 && x < 10'd752);
assign vsync  = !(y >= 10'd490 && y < 10'd492);
assign vblank = x == 10'd0 && y == 10'd480;

endmodule
