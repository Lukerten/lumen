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

# Action defaults come from each module's module.json, so they apply even when
# the user's config does not set them.
module_defaults() {
	# shellcheck disable=SC2016 # $m is a yq variable, not a shell one.
	if ! @yq@ eval-all -o=json -I=0 \
		'. as $m ireduce ({}; . + {($m.slug): ($m.config | with_entries(.value |= .default))})' \
		"@shell@"/modules/*/module.json; then
		echo "lumen: cannot read module.json defaults" >&2
		return 1
	fi
}

LUMEN_CONFIG_JSON="$(parse_yaml config)"
LUMEN_THEME_JSON="$(parse_yaml theme)"
LUMEN_MODULE_DEFAULTS_JSON="$(module_defaults)"
export LUMEN_CONFIG_JSON LUMEN_THEME_JSON LUMEN_MODULE_DEFAULTS_JSON
export PATH="@path@:$PATH"
# Qt warns on every popup open/close when it releases a text-input surface that has no focus.
export QT_LOGGING_RULES="qt.qpa.wayland.textinput.warning=false${QT_LOGGING_RULES:+;$QT_LOGGING_RULES}"
exec @quickshell@ -p @shell@ "$@"
