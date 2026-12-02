{
  config,
  lib,
  pkgs,
  ...
}: let
  cfg = config.programs.lumen;
in {
  options.programs.lumen = {
    enable = lib.mkEnableOption "the Lumen bar";

    package = lib.mkOption {
      type = lib.types.package;
      default = pkgs.callPackage ./package.nix {};
      defaultText = lib.literalExpression "pkgs.callPackage ./package.nix {}";
      description = "The Lumen package, before the colorscheme is applied.";
    };

    colorscheme = lib.mkOption {
      type = lib.types.path;
      default = "${pkgs.base16-schemes}/share/themes/gruvbox-dark-hard.yaml";
      defaultText = lib.literalExpression ''"''${pkgs.base16-schemes}/share/themes/gruvbox-dark-hard.yaml"'';
      description = "Path to a base16 scheme YAML file (tinted-theming format, colors under `palette`).";
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [(cfg.package.override {inherit (cfg) colorscheme;})];

    systemd.user.services.lumen = {
      Unit = {
        Description = "Lumen Quickshell bar";
        PartOf = ["graphical-session.target"];
        After = ["graphical-session.target"];
      };
      Service = {
        ExecStart = lib.getExe cfg.package;
        Restart = "on-failure";
        RestartSec = 1;
      };
      Install.WantedBy = ["graphical-session.target"];
    };
  };
}
