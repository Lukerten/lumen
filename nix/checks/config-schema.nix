{
  flake,
  pkgs,
  ...
}: let
  evaluate = settings: (import ../../scripts/eval-config.nix {inherit flake pkgs settings;}).evaluated.config;
  defaults = evaluate {};
  disabled = evaluate {config.services.calendar.enable = false;};
  notificationsDisabled = evaluate {config.services.notify.enable = false;};
  legacy = evaluate {services.calendar.enable = false;};
  legacyNotifications = evaluate {config.notifications.enable = false;};
  explicitNotifications = evaluate {
    config.notifications.enable = false;
    config.services.notify.enable = true;
  };
  legacyCalendarMenu = evaluate {config.menus.calendar-overview.color = "base0B";};
  rejects = config: !(builtins.tryEval (builtins.toJSON (evaluate {inherit config;}).programs.lumen.config)).success;
  yaml = cfg: cfg.xdg.configFile."lumen/config.yaml".source;
in
  assert defaults.systemd.user.services ? calendard;
  assert !(disabled.systemd.user.services ? calendard);
  assert defaults.systemd.user.services ? notifyd;
  assert !(notificationsDisabled.systemd.user.services ? notifyd);
  assert builtins.elem "lumen.service" defaults.systemd.user.services.notifyd.Unit.BindsTo;
  assert builtins.elem "lumen.service" defaults.systemd.user.services.calendard.Unit.BindsTo;
  assert builtins.elem "lumen.service" defaults.systemd.user.services.notifyd.Unit.After;
  assert !legacy.programs.lumen.config.services.calendar.enable;
  assert !(legacyNotifications.systemd.user.services ? notifyd);
  assert explicitNotifications.systemd.user.services ? notifyd;
  assert legacyCalendarMenu.programs.lumen.config.menus.calendar.color == "base0B";
  assert (evaluate {enable = false;}).home.packages == [];
  assert rejects {services.calendar.enable = "yes";};
  assert rejects {services.unknown.enable = true;};
  assert rejects {background = "invalid";};
    pkgs.runCommand "lumen-config-schema-check" {nativeBuildInputs = [pkgs.yq-go];} ''
      yq -e '.services.calendar.enable == true' ${yaml defaults}
      yq -e '.services.calendar.enable == false' ${yaml disabled}
      yq -e '.services.notify.enable == true' ${yaml defaults}
      yq -e '.services.notify.enable == false' ${yaml notificationsDisabled}
      yq -e '.services.notify.enable == false and .notifications.enable == null' ${yaml legacyNotifications}
      yq -e '.menus.calendar.color == "base0B" and .menus."calendar-overview" == null' ${yaml legacyCalendarMenu}
      test -x ${pkgs.lib.getExe defaults.programs.lumen.package}
      test -x ${pkgs.lib.getExe' defaults.programs.lumen.package "notifyctl"}
      touch $out
    ''
