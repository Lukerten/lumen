{
  config,
  lib,
  pkgs,
  ...
}:
with lib; let
  cfg = config.programs.lumen;
  mkConfig = (pkgs.formats.yaml {}).generate;
  shellConfig =
    cfg.config
    // {
      menus = removeAttrs cfg.config.menus ["calendar-overview"];
      notifications = removeAttrs cfg.config.notifications ["enable"];
    };
  lumenPackages = {
    lumen = pkgs.callPackage ../../../packages/lumen.nix {};
    calendard = pkgs.callPackage ../../../packages/calendard.nix {};
    calendarctl = pkgs.callPackage ../../../packages/calendarctl.nix {};
    calendar = pkgs.callPackage ../../../packages/calendar.nix {};
    notifyd = pkgs.callPackage ../../../packages/notifyd.nix {};
    notifyctl = pkgs.callPackage ../../../packages/notifyctl.nix {};
  };
  inherit ((import ../../../lib {inherit lib;})) pruneConfig;
in {
  imports = [
    ./bar.nix
    ./config.nix
    ./font.nix
    ./apps.nix
    ./menus.nix
    ./modules.nix
    ./services.nix
  ];

  options.programs.lumen = {
    enable = mkEnableOption "the Lumen bar";

    package = mkOption {
      type = types.package;
      default = import ../../../package.nix {
        inherit pkgs;
        perSystem.self = lumenPackages;
      };
    };

    colorscheme = mkOption {
      type = types.path;
      default = "${pkgs.base16-schemes}/share/themes/gruvbox-dark-hard.yaml";
    };
  };

  config = mkIf cfg.enable {
    home.packages = [cfg.package];

    xdg.configFile."lumen/config.yaml".source = mkConfig "lumen-config.yaml" (pruneConfig shellConfig);
    xdg.configFile."lumen/theme.yaml".source = cfg.colorscheme;

    systemd.user.services.lumen = {
      Unit = {
        Description = "Lumen Quickshell bar";
        PartOf = ["graphical-session.target"];
        After = ["graphical-session.target"];
        X-Restart-Triggers = [
          config.xdg.configFile."lumen/config.yaml".source
          config.xdg.configFile."lumen/theme.yaml".source
        ];
      };
      Service = {
        ExecStart = getExe cfg.package;
        Restart = "no";
      };
      Install.WantedBy = ["graphical-session.target"];
    };

    systemd.user.services.calendard = mkIf cfg.config.services.calendar.enable {
      Unit = {
        Description = "Lumen calendar reminders";
        BindsTo = ["lumen.service"];
        PartOf = ["graphical-session.target" "lumen.service"];
        After = ["graphical-session.target" "lumen.service"];
        X-Restart-Triggers = [config.xdg.configFile."lumen/config.yaml".source];
      };
      Service = {
        ExecStart = getExe' cfg.package "calendard";
        Environment = ["XDG_RUNTIME_DIR=%t" "DBUS_SESSION_BUS_ADDRESS=unix:path=%t/bus"];
        Restart = "on-failure";
        RestartSec = "5s";
      };
      Install.WantedBy = ["graphical-session.target"];
    };

    systemd.user.services.notifyd = mkIf cfg.config.services.notify.enable {
      Unit = {
        Description = "Lumen notification service";
        BindsTo = ["lumen.service"];
        PartOf = ["graphical-session.target" "lumen.service"];
        After = ["graphical-session.target" "lumen.service"];
      };
      Service = {
        ExecStart = getExe' cfg.package "notifyd";
        Environment = ["XDG_RUNTIME_DIR=%t" "DBUS_SESSION_BUS_ADDRESS=unix:path=%t/bus"];
        Restart = "on-failure";
        RestartSec = "5s";
      };
      Install.WantedBy = ["graphical-session.target"];
    };
  };
}
