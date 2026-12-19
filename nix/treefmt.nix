{
  projectRootFile = "flake.nix";

  programs = {
    alejandra.enable = true;
    deadnix.enable = true;
    statix.enable = true;
    qmlformat.enable = true;
    rustfmt.enable = true;
    shfmt.enable = true;
    shellcheck.enable = true;
    taplo.enable = true;
    prettier.enable = true;
    prettier.excludes = ["src/**/*.js"];
  };

  settings.global.excludes = ["flake.lock"];
}
