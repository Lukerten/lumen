#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
dest="${XDG_CONFIG_HOME:-$HOME/.config}/lumen/config.yaml"

read -r -d '' expr <<'NIX' || true
let
  lumen = import (builtins.getEnv "LUMEN_ROOT" + "/scripts/eval-config.nix") {};
  inherit ((import (builtins.getEnv "LUMEN_ROOT" + "/nix/lib") {lib = lumen.pkgs.lib;})) pruneConfig;
in
  (lumen.pkgs.formats.yaml {}).generate "lumen-config.yaml" (pruneConfig lumen.evaluated.config.programs.lumen.config)
NIX

store_path="$(LUMEN_ROOT="$root" nix build --impure --no-link --print-out-paths --expr "$expr")"

mkdir -p "$(dirname "$dest")"
install -m 0644 "$store_path" "$dest"
echo "wrote $dest"
