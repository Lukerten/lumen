{
  flake,
  pkgs,
  ...
}:
pkgs.runCommand "lumen-config-schema-check" {
  nativeBuildInputs = [pkgs.python3];
} ''
  cd ${flake.outPath}
  python3 scripts/generate-config-schema.py --check
  touch $out
''
