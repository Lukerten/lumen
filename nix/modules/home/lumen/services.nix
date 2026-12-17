{
  config,
  lib,
  ...
}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};
  discovered = lumenLib.discoverServices.modules;
in {
  options.programs.lumen.services = mkOption {
    type = types.submodule {
      options =
        mapAttrs (name: _: {
          enable = mkEnableOption "the Lumen ${name} service" // {default = true;};
        })
        discovered;
    };
    default = {};
  };

  config.programs.lumen.config.services = mapAttrs (_: service: {inherit (service) enable;}) config.programs.lumen.services;
}
