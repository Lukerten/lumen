{
  lib,
  stdenvNoCC,
  bash,
  yq-go,
  quickshell,
  dbus,
  wireplumber,
  power-profiles-daemon,
  networkmanager,
  bluez,
  playerctl,
}:
stdenvNoCC.mkDerivation {
  pname = "lumen";
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ../src;
    fileset = ../src;
  };

  dontBuild = true;

  installPhase = ''
    runHook preInstall

    mkdir -p $out/share/lumen
    cp -r . $out/share/lumen/
    chmod -R u+w $out/share/lumen

    mkdir -p $out/bin
    substitute ${../scripts/lumen-launch.sh} $out/bin/lumen \
      --replace-fail "#!/usr/bin/env bash" "#!${lib.getExe bash}" \
      --replace-fail "@yq@" "${lib.getExe yq-go}" \
      --replace-fail "@quickshell@" "${lib.getExe quickshell}" \
      --replace-fail "@path@" "${lib.makeBinPath [bash dbus wireplumber power-profiles-daemon networkmanager bluez playerctl]}" \
      --replace-fail "@shell@" "$out/share/lumen"
    chmod +x $out/bin/lumen

    runHook postInstall
  '';

  meta = {
    description = "Lumen: a Quickshell status bar";
    mainProgram = "lumen";
    platforms = lib.platforms.linux;
  };
}
