#!/usr/bin/env bash
set -euo pipefail

config_home="${XDG_CONFIG_HOME:-$HOME/.config}"

parse_yaml() {
	local path="$config_home/lumen/$1.yaml"
	if [[ ! -s "$path" ]]; then
		echo "lumen: $path is missing or empty" >&2
		return 1
	fi
	if ! @yq@ -o=json -I=0 '.' "$path"; then
		echo "lumen: invalid YAML in $path" >&2
		return 1
	fi
}

LUMEN_CONFIG_JSON="$(parse_yaml config)"
LUMEN_THEME_JSON="$(parse_yaml theme)"
LUMEN_MODULE_DEFAULTS_JSON=$(<"@shell@/module-defaults.json")
export LUMEN_CONFIG_JSON LUMEN_THEME_JSON LUMEN_MODULE_DEFAULTS_JSON
export PATH="@path@:$PATH"
# Qt warns on every popup open/close when it releases a text-input surface that has no focus.
export QT_LOGGING_RULES="qt.qpa.wayland.textinput.warning=false${QT_LOGGING_RULES:+;$QT_LOGGING_RULES}"
exec @quickshell@ -p @shell@ "$@"
