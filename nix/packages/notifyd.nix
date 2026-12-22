{pkgs, ...}:
pkgs.rustPlatform.buildRustPackage {
  pname = "notifyd";
  version = "0.1.0";
  src = ../../tools;
  cargoLock.lockFile = ../../tools/Cargo.lock;
  buildAndTestSubdir = "apps/notifyd";
  nativeBuildInputs = [pkgs.dbus];
  DBUS_SESSION_CONFIG = "${pkgs.dbus}/share/dbus-1/session.conf";
  meta = {
    description = "Freedesktop notification service for Lumen";
    mainProgram = "notifyd";
    platforms = pkgs.lib.platforms.linux;
  };
}
