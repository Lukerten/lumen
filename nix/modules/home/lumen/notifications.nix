{lib, ...}:
with lib; let
  base16Slot = (import ../../../lib {inherit lib;}).types.base16Slot;
in {
  options.programs.lumen.config.notifications = {
    enable = mkOption {
      type = types.bool;
      default = false;
      description = "Whether Lumen should own org.freedesktop.Notifications and show notification popups.";
    };

    background = mkOption {
      type = types.nullOr base16Slot;
      default = null;
      description = "Notification card background Base16 slot; defaults to base00.";
    };
    color = mkOption {
      type = types.nullOr base16Slot;
      default = null;
      description = "Notification text Base16 slot; defaults to base05.";
    };
    color-urgent = mkOption {
      type = types.nullOr base16Slot;
      default = null;
      description = "Urgent notification accent Base16 slot; defaults to base0A.";
    };
    color-normal = mkOption {
      type = types.nullOr base16Slot;
      default = null;
      description = "Normal notification accent Base16 slot; defaults to base0B.";
    };
    color-low = mkOption {
      type = types.nullOr base16Slot;
      default = null;
      description = "Low notification accent Base16 slot; defaults to base0E.";
    };

    monitor = mkOption {
      type = types.nullOr types.str;
      default = null;
      description = "Monitor name for notification popups; when unset, use Hyprland's focused monitor.";
    };
    position = mkOption {
      type = types.enum ["top-right" "top-left" "bottom-right" "bottom-left"];
      default = "top-right";
    };
    width = mkOption {
      type = types.ints.positive;
      default = 380;
    };
    maxVisible = mkOption {
      type = types.ints.positive;
      default = 3;
      description = "Maximum number of active notification cards across all outputs.";
    };
    timeout = mkOption {
      type = types.ints.unsigned;
      default = 5000;
      description = "Default Low/Normal notification timeout in milliseconds.";
    };
    spacing = mkOption {
      type = types.ints.unsigned;
      default = 8;
    };
    padding = mkOption {
      type = types.ints.unsigned;
      default = 14;
    };
    rounding = mkOption {
      type = types.ints.unsigned;
      default = 10;
    };
    margin = mkOption {
      type = types.ints.unsigned;
      default = 52;
    };
  };
}
