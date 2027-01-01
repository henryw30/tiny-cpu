{
  description = "Rust development environment";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs = { self, nixpkgs }:
    let
      system = "aarch64-linux";
      pkgs = import nixpkgs { inherit system; };
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [
          rustc
          cargo
          rustfmt
          clippy
          rust-analyzer

          pkg-config
          SDL2
          mesa
        ];

        __EGL_VENDOR_LIBRARY_DIRS = "${pkgs.mesa}/share/glvnd/egl_vendor.d";
        LIBGL_DRIVERS_PATH = "${pkgs.mesa}/lib/dri";
        # Optional: also expose the Freedreno Vulkan ICD if you ever use Vulkan
        VK_DRIVER_FILES = "${pkgs.mesa}/share/vulkan/icd.d/freedreno_icd.aarch64.json";

        shellHook = ''
          echo "Rust development environment"
          rustc --version
          cargo --version
        '';

        RUST_BACKTRACE = "1";
      };
    };
}
