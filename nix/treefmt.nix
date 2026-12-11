{
  projectRootFile = "flake.nix";

  programs = {
    alejandra.enable = true;
    deadnix.enable = true;
    statix.enable = true;
    qmlformat.enable = true;
    shfmt.enable = true;
    shellcheck.enable = true;
  };

  settings.global.excludes = ["flake.lock"];
}
