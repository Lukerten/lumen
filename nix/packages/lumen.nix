{pkgs, ...}: let
  inherit (pkgs) bash bluez dbus lib networkmanager playerctl power-profiles-daemon stdenvNoCC wireplumber yq-go quickshell;
  # Only what the shell's own modules call. The calendar tools are added by package.nix,
  # so changing them never rebuilds the shell.
  runtimePath = lib.makeBinPath [
    bash
    dbus
    wireplumber
    power-profiles-daemon
    networkmanager
    bluez
    playerctl
  ];
in
  stdenvNoCC.mkDerivation {
    pname = "lumen";
    version = "0.1.0";

    src = lib.fileset.toSource {
      root = ../../src;
      fileset = ../../src;
    };

    dontBuild = true;
    installPhase = ''
      runHook preInstall

      mkdir -p $out/share/lumen
      cp -r . $out/share/lumen/
      chmod -R u+w $out/share/lumen

      ${lib.getExe yq-go} eval-all -o=json -I=0 \
        '. as $m ireduce ({}; . + {($m.slug): ($m.config | with_entries(.value |= .default))})' \
        modules/*/module.json > "$out/share/lumen/module-defaults.json"

      mkdir -p $out/bin
      substitute ${../../scripts/lumen-launch.sh} $out/bin/lumen \
        --replace-fail "#!/usr/bin/env bash" "#!${lib.getExe bash}" \
        --replace-fail "@yq@" "${lib.getExe yq-go}" \
        --replace-fail "@quickshell@" "${lib.getExe quickshell}" \
        --replace-fail "@path@" "${runtimePath}" \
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
