{
  config,
  lib,
  ...
}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};
  lumenConfig = config.programs.lumen.config;
  discovered = lumenLib.discoverApps.modules;
  calendar = config.programs.lumen.apps.calendar;

  appOption = slug: spec:
    mkOption {
      type = types.submodule {
        options = mapAttrs (name: optionSpec:
          lumenLib.types.optionFromSpec lumenConfig "apps.${slug}.${name}" optionSpec)
        spec.config;
      };
      default = {};
    };

  calendarClass = "lumen-calendar";
  calendarWindowRules = {
    lua.window_rule = [
      {
        match.class = calendarClass;
        float = true;
        center = true;
        size = ["70%" "80%"];
      }
    ];
    hyprlang.windowrule = [
      "match:class ^${calendarClass}$, float on, center on, size (monitor_w*0.7) (monitor_h*0.8)"
    ];
  };
in {
  options.programs.lumen.config.apps = mkOption {
    type = types.submodule {
      options = mapAttrs appOption discovered;
    };
    default = {};
  };

  options.programs.lumen.apps.calendar.hyprlandRules.enable = mkOption {
    type = types.bool;
    default = config.wayland.windowManager.hyprland.enable or false;
    description = "Enable Hyprland window rules for lumen-calendar";
  };

  config = mkIf (config.programs.lumen.enable && calendar.hyprlandRules.enable) {
    wayland.windowManager.hyprland.settings = calendarWindowRules.${config.wayland.windowManager.hyprland.configType};
  };
}
