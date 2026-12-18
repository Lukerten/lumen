#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
dest="${XDG_CONFIG_HOME:-$HOME/.config}/lumen/theme.yaml"

read -r -d '' expr <<'NIX' || true
let
  lumen = import (builtins.getEnv "LUMEN_ROOT" + "/scripts/eval-config.nix") {};
  scheme = lumen.evaluated.config.programs.lumen.colorscheme;
in
  lumen.pkgs.runCommand "lumen-theme.yaml" {nativeBuildInputs = [lumen.pkgs.yq-go];} ''
    yq -e '.palette.base00 != null and .palette.base0F != null' ${scheme} > /dev/null
    yq -o=yaml '{"system": .system, "name": .name, "author": .author, "variant": .variant, "palette": .palette}' ${scheme} > $out
  ''
NIX

store_path="$(LUMEN_ROOT="$root" nix build --impure --no-link --print-out-paths --expr "$expr")"

mkdir -p "$(dirname "$dest")"
install -m 0644 "$store_path" "$dest"
echo "wrote $dest"
