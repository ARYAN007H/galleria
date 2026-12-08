{
  description = "Galleria Expressive photo library and RAW developer";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      packages = forAllSystems (system: {
        galleria = nixpkgs.legacyPackages.${system}.callPackage ./packaging/nix/galleria.nix { };
        default = self.packages.${system}.galleria;
      });

      overlays.default = final: _prev: {
        galleria = final.callPackage ./packaging/nix/galleria.nix { };
      };
    };
}
