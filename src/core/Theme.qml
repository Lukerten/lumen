pragma Singleton

import QtQuick
import "Fail.js" as Fail

YamlFile {
    parsedEnvironment: "LUMEN_THEME_JSON"
    relativePath: "lumen/theme.yaml"

    readonly property var palette: requireBase16(requireKey("palette"))

    readonly property color barBackground: slotColor(Config.barBackground)
    readonly property color barColor: slotColor(Config.barColor)
    readonly property color notificationsBackground: slotColor(Config.notificationsBackground)
    readonly property color notificationsColor: slotColor(Config.notificationsColor)
    readonly property color notificationsColorUrgent: slotColor(Config.notificationsColorUrgent)
    readonly property color notificationsColorNormal: slotColor(Config.notificationsColorNormal)
    readonly property color notificationsColorLow: slotColor(Config.notificationsColorLow)

    function base16Slots() {
        return ["base00", "base01", "base02", "base03", "base04", "base05", "base06", "base07", "base08", "base09", "base0A", "base0B", "base0C", "base0D", "base0E", "base0F"];
    }

    function requireBase16(palette) {
        base16Slots().forEach(slot => {
            if (palette[slot] === undefined)
                Fail.fail(filePath + " palette has no " + slot);
        });
        return palette;
    }

    function slotColor(slot) {
        if (!base16Slots().includes(slot))
            Fail.fail("color slot " + slot + " is not a base16 slot");
        return palette[slot];
    }
}
