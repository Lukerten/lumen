{pkgs, ...}:
pkgs.rustPlatform.buildRustPackage {
  pname = "calendard";
  version = "0.1.0";
  src = ../../tools;
  cargoLock.lockFile = ../../tools/Cargo.lock;
  buildAndTestSubdir = "apps/calendard";
  nativeBuildInputs = [pkgs.pkg-config];
  buildInputs = [pkgs.dbus];
  meta = {
    description = "Calendar reminder monitor for Lumen";
    mainProgram = "calendard";
    platforms = pkgs.lib.platforms.linux;
  };
}
