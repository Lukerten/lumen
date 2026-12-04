pragma Singleton

import QtQuick
import Quickshell
import "Fail.js" as Fail

YamlFile {
    parsedEnvironment: "LUMEN_CONFIG_JSON"
    relativePath: "lumen/config.yaml"

    readonly property bool barEnable: requireKey("bar.enable")
    readonly property int barHeight: requireKey("bar.height")
    readonly property int barRounding: requireKey("bar.rounding")
    readonly property int barGap: requireKey("bar.gap")
    readonly property int barSpeed: requireKey("bar.speed")
    readonly property int barInnerPadding: requireKey("bar.innerPadding")
    readonly property int barOuterPadding: requireKey("bar.outerPadding")
    readonly property int barSpacing: requireKey("bar.spacing")
    readonly property int barMargin: requireKey("bar.margin")
    readonly property string barBackground: requireKey("bar.background")
    readonly property string barColor: requireKey("bar.color")
    readonly property var barLeft: requireKey("bar.layout.left")
    readonly property var barCenter: requireKey("bar.layout.center")
    readonly property var barRight: requireKey("bar.layout.right")
    // Only font.family and font.size are configured; the three bar sizes are derived here.
    readonly property string fontFamily: requireKey("font.family")

    readonly property int fontSizeMedium: requireKey("font.size")
    readonly property int fontSizeSmall: Math.round(fontSizeMedium / 2)
    readonly property int fontSizeLarge: Math.round(fontSizeMedium * 1.5)

    // Action defaults from each module.json, exported by lumen-launch.sh.
    readonly property var moduleDefaults: parseModuleDefaults()

    function parseModuleDefaults() {
        const text = Quickshell.env("LUMEN_MODULE_DEFAULTS_JSON");
        if (text.length === 0)
            Fail.fail("LUMEN_MODULE_DEFAULTS_JSON is not set");
        return JSON.parse(text);
    }

    // Only what the user set; module.json defaults are not applied here.
    function configuredOption(slug, option) {
        return optionalKey("modules." + slug + "." + option);
    }

    function moduleOption(slug, option) {
        const configured = optionalKey("modules." + slug + "." + option);
        if (configured !== null)
            return configured;
        const defaultsKey = slug.startsWith("custom-") ? "custom" : slug;
        return moduleDefaults[defaultsKey]?.[option] ?? null;
    }

    function moduleAction(slug, option) {
        return moduleOption(slug, option);
    }
}
