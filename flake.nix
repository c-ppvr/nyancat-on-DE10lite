{
  description = "nyancat-on-DE10lite simulation environment (Icarus Verilog + waveform viewers)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      # Quartus does not run on macOS, but simulation does.
      # This shell only covers simulation, so it supports Linux and macOS.
      # Intel Macs (x86_64-darwin) are left out: nixpkgs 26.11 dropped them.
      # On an Intel Mac, install Icarus Verilog with Homebrew instead.
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});

      simPackages = pkgs: [
        pkgs.iverilog # compile and run testbenches (the whole group must use the same version)
        pkgs.gtkwave # waveform viewer
        pkgs.surfer # waveform viewer, alternative to GTKWave
        pkgs.verilator # optional: `verilator --lint-only` for extra warnings
        pkgs.just # task runner: `just sim tb_xxx`, `just lint`, see ./justfile
        (pkgs.python3.withPackages (ps: [
          ps.pillow # read GIF frames for the GIF -> .hex tool
        ]))
        # Rust for the SLM32 assembler (docs/assembler.md). Everyone who writes SLM32 programs builds it once.
        pkgs.cargo
        pkgs.rustc
      ];
    in
    {
      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          packages = simPackages pkgs ++ [
            # Rust editor tooling for the tools in tools/ (assembler, emulator, ...).
            pkgs.rust-analyzer
            pkgs.rustfmt
            pkgs.clippy
            # Linker for the wasm32 target: nixpkgs' rustc links wasm with `lld`,
            # and tools/ide/build.sh (the SLM32 IDE) fails with "linker `lld` not found" without it.
            pkgs.lld
            # Verilog editor tooling: a language server (diagnostics, hover, go to definition).
            # Not verible: nixpkgs has no macOS binary of it, and it fails to build there.
            pkgs.slang-server
          ];

          # nixpkgs' rustc ships without rust-src; rust-analyzer needs it to resolve `std`.
          RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";

          shellHook = ''
            echo "iverilog: $(iverilog -V 2>&1 | head -n 1)"
          '';
        };

        # Optional shell for playground/spade/ (`nix develop .#spade`).
        # Try designs in Spade first, then translate them to Verilog by hand. See playground/spade/README.md.
        # swim downloads the Spade compiler pinned in swim.lock and builds it with cargo
        # (cargo and rustc come from simPackages), and creates its own Python venv with cocotb
        # (first run needs network, about 2 minutes).
        spade = pkgs.mkShell {
          packages = simPackages pkgs ++ [
            pkgs.swim # Spade build tool: `swim build`, `swim test`
            pkgs.gnumake
            # cocotb's makefiles call `gmake` on macOS; nixpkgs only installs it as `make`.
            (pkgs.writeShellScriptBin "gmake" ''exec ${pkgs.gnumake}/bin/make "$@"'')
          ];

          shellHook = ''
            echo "swim: $(swim --version 2>&1 | head -n 1)"
          '';
        };
      });
    };
}
