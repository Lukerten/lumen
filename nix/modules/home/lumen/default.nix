{
  config,
  lib,
  pkgs,
  ...
}:
with lib; let
  cfg = config.programs.lumen;
  mkConfig = (pkgs.formats.yaml {}).generate;
  calendardPackage = pkgs.callPackage ../../../packages/calendard.nix {};
  lumenCalendarPackage = pkgs.callPackage ../../../packages/lumen-calendar.nix {};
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
        perSystem.self = {
          calendarctl = pkgs.callPackage ../../../packages/calendarctl.nix {};
          lumen-calendar = lumenCalendarPackage;
        };
      };
    };

    colorscheme = mkOption {
      type = types.path;
      default = "${pkgs.base16-schemes}/share/themes/gruvbox-dark-hard.yaml";
    };
  };

  config = mkIf cfg.enable {
    # lumen-calendar in the profile puts its desktop entry and command on the user's PATH.
    home.packages = [cfg.package] ++ optional cfg.config.services.calendar.enable lumenCalendarPackage;

    xdg.configFile."lumen/config.yaml".source = mkConfig "lumen-config.yaml" (pruneConfig cfg.config);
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
        PartOf = ["graphical-session.target"];
        After = ["graphical-session.target"];
        X-Restart-Triggers = [config.xdg.configFile."lumen/config.yaml".source];
      };
      Service = {
        ExecStart = getExe calendardPackage;
        Environment = ["XDG_RUNTIME_DIR=%t" "DBUS_SESSION_BUS_ADDRESS=unix:path=%t/bus"];
        Restart = "on-failure";
        RestartSec = "5s";
      };
      Install.WantedBy = ["graphical-session.target"];
    };
  };
}
