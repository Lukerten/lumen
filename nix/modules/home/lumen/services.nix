{lib, ...}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};
  discovered = lumenLib.discoverServices.modules;
in {
  imports = [
    (mkAliasOptionModule ["programs" "lumen" "services"] ["programs" "lumen" "config" "services"])
  ];

  options.programs.lumen.config.services = mkOption {
    type = types.submodule {
      options =
        mapAttrs (name: _: {
          enable = mkEnableOption "the Lumen ${name} service" // {default = true;};
        })
        discovered;
    };
    default = {};
  };
}
