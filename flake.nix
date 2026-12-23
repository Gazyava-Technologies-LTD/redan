{
  description = "Redan screenshot editor for x86_64 Linux";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { nixpkgs, ... }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      ocr = pkgs.tesseract.override { enableLanguages = [ "eng" ]; };
      redan = pkgs.callPackage ./nix/source.nix {
        inherit ocr;
        rustPlatform = pkgs.rustPackages_1_100.rustPlatform;
      };
    in {
      packages.${system} = {
        inherit redan;
        default = redan;
        stable = pkgs.callPackage ./nix/package.nix { inherit ocr; };
      };

      checks.${system}.smoke = pkgs.runCommand "redan-check" { } ''
        test -x ${redan}/bin/redan
        test -f ${redan}/share/applications/Redan.desktop
        ${ocr}/bin/tesseract ${./tests/email.png} stdout --psm 6 | grep -F '@'
        touch "$out"
      '';
    };
}
