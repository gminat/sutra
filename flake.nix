{
  description = "A sanctuary for thought";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          let
            pkgs = import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            };
            toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
            rustPlatform = pkgs.makeRustPlatform {
              cargo = toolchain;
              rustc = toolchain;
            };
          in
          f { inherit pkgs toolchain rustPlatform; }
        );
    in
    {
      packages = forAllSystems (
        { pkgs, rustPlatform, ... }:
        rec {
          lexeme = pkgs.callPackage ./nix/package.nix { inherit rustPlatform; };
          default = lexeme;
        }
      );

      devShells = forAllSystems (
        { pkgs, toolchain, ... }:
        {
          default = pkgs.mkShell {
            nativeBuildInputs =
              with pkgs;
              [
                toolchain
                pkg-config
                cmake
                cargo-nextest
                cargo-expand
                cargo-edit
                bacon
              ]
              ++ lib.optionals stdenv.isDarwin [ libiconv ];
            buildInputs =
              with pkgs;
              [ zstd ]
              ++ lib.optionals stdenv.isLinux [
                fontconfig
                libxkbcommon
                wayland
              ];
            LD_LIBRARY_PATH = pkgs.lib.optionalString pkgs.stdenv.isLinux (
              pkgs.lib.makeLibraryPath (
                with pkgs;
                [
                  wayland
                  libxkbcommon
                  vulkan-loader
                  libGL
                  xorg.libX11
                  xorg.libXcursor
                  xorg.libXi
                  xorg.libXrandr
                ]
              )
            );
            RUST_SRC_PATH = "${toolchain}/lib/rustlib/src/rust/library";
          };
        }
      );

      formatter = forAllSystems ({ pkgs, ... }: pkgs.nixfmt-tree);
    };
}
