{
  flake,
  pkgs,
  ...
}: let
  evaluate = settings: (import ../../scripts/eval-config.nix {inherit flake pkgs settings;}).evaluated.config;
  defaults = evaluate {};
  disabled = evaluate {config.services.calendar.enable = false;};
  legacy = evaluate {services.calendar.enable = false;};
  rejects = config: !(builtins.tryEval (builtins.toJSON (evaluate {inherit config;}).programs.lumen.config)).success;
  yaml = cfg: cfg.xdg.configFile."lumen/config.yaml".source;
in
  assert defaults.systemd.user.services ? calendard;
  assert !(disabled.systemd.user.services ? calendard);
  assert !legacy.programs.lumen.config.services.calendar.enable;
  assert (evaluate {enable = false;}).home.packages == [];
  assert rejects {services.calendar.enable = "yes";};
  assert rejects {services.unknown.enable = true;};
  assert rejects {background = "invalid";};
    pkgs.runCommand "lumen-config-schema-check" {nativeBuildInputs = [pkgs.yq-go];} ''
      yq -e '.services.calendar.enable == true' ${yaml defaults}
      yq -e '.services.calendar.enable == false' ${yaml disabled}
      test -x ${pkgs.lib.getExe defaults.programs.lumen.package}
      touch $out
    ''
