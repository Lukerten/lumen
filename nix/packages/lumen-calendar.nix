{pkgs, ...}:
pkgs.rustPlatform.buildRustPackage {
  pname = "lumen-calendar";
  version = "0.1.0";

  src = ../../tools;
  cargoLock.lockFile = ../../tools/Cargo.lock;
  buildAndTestSubdir = "apps/lumen-calendar";

  meta = {
    description = "Calendar utility for Lumen";
    mainProgram = "lumen-calendar";
    platforms = pkgs.lib.platforms.linux;
  };
}
