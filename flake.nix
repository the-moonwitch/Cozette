{
  description = "A bitmap programming font optimized for coziness";

  # 26.11 comes with Rust 1.99, and a dependency needs 1.100.
  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
  inputs.flake-utils.url = "github:numtide/flake-utils";

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
        inherit ((nixpkgs.lib.importTOML ./Cargo.toml).workspace.package) version;
      in
      {
        # Everything for working on the font. The website also needs bun and the
        # wasm32-unknown-unknown target.
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            rustc
            clippy
            rustfmt
          ];
        };
        packages = rec {
          # The command line tool that builds and checks the font
          cozette-cli = pkgs.rustPlatform.buildRustPackage {
            pname = "cozette-cli";
            inherit version;
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [
              "-p"
              "cozette-cli"
            ];
            cargoTestFlags = [
              "-p"
              "cozette-cli"
            ];
            # Some tests compare glyphs with an older commit.
            nativeCheckInputs = [ pkgs.git ];
            meta.mainProgram = "cozette";
          };
          # Derivation to build and install cozette
          cozette = pkgs.stdenvNoCC.mkDerivation {
            pname = "cozette";
            inherit version;
            src = self;
            nativeBuildInputs = [ cozette-cli ];

            buildPhase = ''
              runHook preBuild
              cozette build --all --out dist
              runHook postBuild
            '';

            doCheck = true;
            checkPhase = ''
              runHook preCheck
              cozette verify dist
              runHook postCheck
            '';

            installPhase = ''
              runHook preInstall

              cd dist

              install -Dm644 *.ttf -t $out/share/fonts/truetype
              install -Dm644 *.otf -t $out/share/fonts/opentype
              install -Dm644 *.bdf -t $out/share/fonts/misc
              install -Dm644 *.otb -t $out/share/fonts/misc
              install -Dm644 *.woff2 -t $out/share/fonts/woff2
              install -Dm644 *.psf -t $out/share/consolefonts

              runHook postInstall
            '';
          };
          default = cozette;
        };
      }
    );
}
