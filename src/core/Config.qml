pragma Singleton

import QtQuick
import Quickshell
import "Fail.js" as Fail

YamlFile {
    parsedEnvironment: "LUMEN_CONFIG_JSON"
    relativePath: "lumen/config.yaml"

    readonly property bool barEnable: requireKey("bar.enable")
    readonly property int barHeight: requireKey("bar.height")
    readonly property int rounding: optionalKey("rounding") ?? 10
    readonly property string background: optionalKey("background") ?? "base00"
    readonly property string backgroundAlt: optionalKey("background-alt") ?? "base02"
    readonly property string backgroundAccent: optionalKey("background-accent") ?? "base01"
    readonly property string color: optionalKey("color") ?? "base05"
    readonly property string colorAlt: optionalKey("color-alt") ?? "base04"
    readonly property string colorAccent: optionalKey("color-accent") ?? "base0D"

    readonly property int barRounding: optionalKey("bar.rounding") ?? rounding
    readonly property int barGap: requireKey("bar.gap")
    readonly property int barSpeed: requireKey("bar.speed")
    readonly property int barInnerPadding: requireKey("bar.innerPadding")
    readonly property int barOuterPadding: requireKey("bar.outerPadding")
    readonly property int barSpacing: requireKey("bar.spacing")
    readonly property int barMargin: requireKey("bar.margin")
    readonly property string barBackground: optionalKey("bar.background") ?? background
    readonly property string barColor: optionalKey("bar.color") ?? color
    // Notification config was added after the original YAML format; every
    // accessor is optional so older config files continue to work.
    readonly property bool notificationsEnable: optionalKey("notifications.enable") ?? false
    readonly property string notificationsBackground: optionalKey("notifications.background") ?? background
    readonly property string notificationsColor: optionalKey("notifications.color") ?? color
    readonly property string notificationsColorUrgent: optionalKey("notifications.color-urgent") ?? "base0A"
    readonly property string notificationsColorNormal: optionalKey("notifications.color-normal") ?? "base0B"
    readonly property string notificationsColorLow: optionalKey("notifications.color-low") ?? "base0E"
    readonly property string notificationsMonitor: optionalKey("notifications.monitor") ?? ""
    readonly property string notificationsPosition: optionalKey("notifications.position") ?? "top-right"
    readonly property int notificationsWidth: optionalKey("notifications.width") ?? 380
    readonly property int notificationsMaxVisible: optionalKey("notifications.maxVisible") ?? 3
    readonly property int notificationsTimeout: optionalKey("notifications.timeout") ?? 5000
    readonly property int notificationsSpacing: optionalKey("notifications.spacing") ?? 8
    readonly property int notificationsPadding: optionalKey("notifications.padding") ?? 14
    readonly property int notificationsRounding: optionalKey("notifications.rounding") ?? rounding
    readonly property int notificationsMargin: optionalKey("notifications.margin") ?? 52
    readonly property var barLeft: requireKey("bar.layout.left")
    readonly property var barCenter: requireKey("bar.layout.center")
    readonly property var barRight: requireKey("bar.layout.right")
    // Only font.family and font.size are configured; the three bar sizes are derived here.
    readonly property string fontFamily: requireKey("font.family")

    readonly property int fontSizeMedium: requireKey("font.size")
    readonly property int fontSizeSmall: Math.round(fontSizeMedium / 2)
    readonly property int fontSizeLarge: Math.round(fontSizeMedium * 1.5)

    readonly property string menusColor: optionalKey("menus.color") ?? color
    readonly property string menusColorAccent: optionalKey("menus.color-accent") ?? colorAccent
    readonly property string menusColorAlt: optionalKey("menus.color-alt") ?? colorAlt
    readonly property string menusBackground: optionalKey("menus.background") ?? background
    readonly property string menusBackgroundAccent: optionalKey("menus.background-accent") ?? backgroundAccent
    readonly property string menusBackgroundAlt: optionalKey("menus.background-alt") ?? backgroundAlt

    function serviceEnable(slug) {
        return optionalKey("services." + slug + ".enable") ?? true;
    }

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

    function menuOption(slug, option) {
        const override = optionalKey("menus." + slug + "." + option);
        if (override !== null)
            return override;

        switch (option) {
        case "color":
            return menusColor;
        case "color-accent":
            return menusColorAccent;
        case "color-alt":
            return menusColorAlt;
        case "background":
            return menusBackground;
        case "background-accent":
            return menusBackgroundAccent;
        case "background-alt":
            return menusBackgroundAlt;
        default:
            return null;
        }
    }
}
