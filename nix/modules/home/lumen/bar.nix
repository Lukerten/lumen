{lib, ...}:
with lib; let
  inherit ((import ../../../lib {inherit lib;}).types) base16Slot;

  blockOptions = {
    separator = mkOption {
      type = types.nullOr types.str;
      default = null;
    };
    background = mkOption {
      type = types.nullOr base16Slot;
      default = null;
    };
    color = mkOption {
      type = types.nullOr base16Slot;
      default = null;
    };
    font.family = mkOption {
      type = types.nullOr types.str;
      default = null;
    };
    font.size = mkOption {
      type = types.nullOr (types.either (types.enum ["small" "medium" "large"]) types.ints.positive);
      default = null;
    };
    reverse-colors = mkOption {
      type = types.bool;
      default = false;
      description = "When the bar is docked, swap the block's background and text colours.";
    };
    innerPadding = mkOption {
      type = types.nullOr types.ints.unsigned;
      default = null;
    };
    outerPadding = mkOption {
      type = types.nullOr types.ints.unsigned;
      default = null;
    };
  };

  layoutEntry = types.either types.str blockEntry;

  blockEntry = types.submodule {
    options = {
      modules = mkOption {
        type = types.listOf types.str;
        default = [];
      };
      options = mkOption {
        type = types.submodule {options = blockOptions;};
        default = {};
      };
    };
  };
in {
  options.programs.lumen.config.bar = {
    enable = mkOption {
      type = types.bool;
      default = true;
    };
    height = mkOption {
      type = types.int;
      default = 36;
    };
    rounding = mkOption {
      type = types.int;
      default = 10;
    };
    gap = mkOption {
      type = types.int;
      default = 8;
    };
    innerPadding = mkOption {
      type = types.ints.unsigned;
      default = 10;
      description = "Space on each side of a module inside a block.";
    };
    outerPadding = mkOption {
      type = types.ints.unsigned;
      default = 10;
      description = "Space on both outer edges of a block.";
    };
    spacing = mkOption {
      type = types.ints.unsigned;
      default = 6;
    };
    margin = mkOption {
      type = types.ints.unsigned;
      default = 12;
    };
    background = mkOption {
      type = base16Slot;
      default = "base00";
    };
    color = mkOption {
      type = base16Slot;
      default = "base05";
    };
    speed = mkOption {
      type = types.int;
      default = 240;
    };

    layout = {
      left = mkOption {
        type = types.listOf layoutEntry;
        default = [];
      };

      center = mkOption {
        type = types.listOf layoutEntry;
        default = [];
      };

      right = mkOption {
        type = types.listOf layoutEntry;
        default = [];
      };
    };
  };
}
