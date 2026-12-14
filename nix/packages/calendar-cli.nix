{pkgs, ...}:
pkgs.rustPlatform.buildRustPackage {
  pname = "calendar-cli";
  version = "0.1.0";

  src = ../../tools;
  cargoLock.lockFile = ../../tools/Cargo.lock;
  buildAndTestSubdir = "apps/calendar-cli";

  postInstall = ''
    ln -s calendar-cli $out/bin/lumen-calendar
  '';

  meta = {
    description = "Calendar utility for Lumen";
    mainProgram = "calendar-cli";
    platforms = pkgs.lib.platforms.linux;
  };
}
