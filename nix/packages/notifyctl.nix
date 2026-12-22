{pkgs, ...}:
pkgs.rustPlatform.buildRustPackage {
  pname = "notifyctl";
  version = "0.1.0";
  src = ../../tools;
  cargoLock.lockFile = ../../tools/Cargo.lock;
  buildAndTestSubdir = "apps/notifyctl";
  meta = {
    description = "Control Lumen notification service";
    mainProgram = "notifyctl";
    platforms = pkgs.lib.platforms.linux;
  };
}
