{
  config,
  lib,
  ...
}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};
  lumenConfig = config.programs.lumen.config;
  base16Slot = lumenLib.types.base16Slot;
  optionSpecs = lumenLib.barOptions;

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
  barFields = lumenLib.types.optionsFromSpec lumenConfig "bar" optionSpecs;
in {
  options.programs.lumen.config.bar = mkOption {
    type = types.submodule {
      options =
        barFields
        // {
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
    };
    default = {};
  };
}
