{pkgs, ...}:
pkgs.rustPlatform.buildRustPackage {
  pname = "calendar-monitor";
  version = "0.1.0";
  src = ../../tools;
  cargoLock.lockFile = ../../tools/Cargo.lock;
  buildAndTestSubdir = "apps/calendar-monitor";
  nativeBuildInputs = [pkgs.pkg-config];
  buildInputs = [pkgs.dbus];
  meta = {
    description = "Calendar reminder monitor for Lumen";
    mainProgram = "calendar-monitor";
    platforms = pkgs.lib.platforms.linux;
  };
}
