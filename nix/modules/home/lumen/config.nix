{
  config,
  lib,
  ...
}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};
  optionSpecs = removeAttrs lumenLib.configOptions ["menus"];
in {
  options.programs.lumen.config = lumenLib.types.optionsFromSpec config.programs.lumen.config "" optionSpecs;
}
