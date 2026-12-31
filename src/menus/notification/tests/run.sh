#!/usr/bin/env bash
set -euo pipefail

scratch=$(mktemp -d "${TMPDIR:-/tmp}/lumen-notification-tests.XXXXXX")
trap 'rm -rf "$scratch"' EXIT

export LUMEN_TEST_COMMANDS="$scratch/commands"
export PATH="$scratch:$PATH"
export QT_QPA_PLATFORM=offscreen
export LUMEN_MODULE_DEFAULTS_JSON='{"notifications":{"click-middle":"notifyctl gesture middle"}}'
export LUMEN_CONFIG_JSON='{"bar":{"enable":true,"height":40,"gap":0,"speed":0,"innerPadding":0,"outerPadding":0,"spacing":0,"margin":0,"layout":{"left":[],"center":[],"right":[]}},"font":{"family":"sans","size":16},"reduceMotion":true}'
export LUMEN_THEME_JSON='{"palette":{"base00":"#111111","base01":"#222222","base02":"#333333","base03":"#999999","base04":"#cccccc","base05":"#ffffff","base06":"#ffffff","base07":"#ffffff","base08":"#ff7777","base09":"#ff7777","base0A":"#ffff77","base0B":"#77ff77","base0C":"#77ffff","base0D":"#77aaff","base0E":"#ff77ff","base0F":"#ff7777"}}'
unset WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE

cat >"$scratch/notifyctl" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$LUMEN_TEST_COMMANDS"
if [[ $1 == image ]]; then
    printf '%s\n' 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYGAAAAAEAAH2FzhVAAAAAElFTkSuQmCC'
fi
STUB

cat >"$scratch/notifyd" <<'STUB'
#!/usr/bin/env bash
[[ $# == 1 && $1 == --client ]] || exit 1
printf '%s\n' 'notifyd --client' >>"$LUMEN_TEST_COMMANDS"
exec sleep 15
STUB
chmod +x "$scratch/notifyctl" "$scratch/notifyd"

tests=$(dirname "$0")
cp -r "$tests/../../.." "$scratch/project"
cp "$tests/shell.qml" "$scratch/project/notification-test.qml"
timeout 10 quickshell -p "$scratch/project/notification-test.qml" 2>&1 | tee "$scratch/output"
grep -q 'notification keyboard checks passed' "$scratch/output"
diff -u \
	<(printf '%s\n' 'action 51 --generation 1 -- -open' 'clear 10' 'clear 3 2 1 4' 'clear 4 3 2' 'gesture left' 'gesture left' 'gesture left' 'gesture middle' 'image 60 1' 'notifyd --client' 'seen-in-center 50:1 52:1' 'zen toggle') \
	<(LC_ALL=C sort "$LUMEN_TEST_COMMANDS")
