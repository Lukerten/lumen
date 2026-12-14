{pkgs, ...}:
pkgs.rustPlatform.buildRustPackage {
  pname = "calendarctl";
  version = "0.1.0";

  src = ../../tools;
  cargoLock.lockFile = ../../tools/Cargo.lock;
  buildAndTestSubdir = "apps/calendarctl";

  meta = {
    description = "Calendar utility for Lumen";
    mainProgram = "calendarctl";
    platforms = pkgs.lib.platforms.linux;
  };
}
