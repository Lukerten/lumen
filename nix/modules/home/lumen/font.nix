{
  config,
  lib,
  pkgs,
  ...
}:
with lib; let
  cfg = config.programs.lumen;

  fontsConf = pkgs.writeText "lumen-fonts.conf" ''
    <?xml version="1.0"?>
    <!DOCTYPE fontconfig SYSTEM "fonts.dtd">
    <fontconfig>
      <include ignore_missing="yes">/etc/fonts/fonts.conf</include>
      ${concatMapStrings (font: "<dir>${font}/share/fonts</dir>\n") cfg.fontPackages}
    </fontconfig>
  '';
in {
  options.programs.lumen = {
    fontPackages = mkOption {
      type = types.listOf types.package;
      description = "List of font packages to include in the font configuration for Lumen.";
      default = [];
    };

    config.font.family = mkOption {
      type = types.str;
      description = "Font family to use in Lumen.";
      default = "monospace";
    };
    config.font.size = mkOption {
      type = types.ints.positive;
      description = "Font size to use in Lumen.";
      default = 16;
    };
  };

  config = mkIf (cfg.enable && cfg.fontPackages != []) {
    systemd.user.services.lumen.Service.Environment = ["FONTCONFIG_FILE=${fontsConf}"];
  };
}
