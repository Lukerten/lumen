import QtQuick
import Quickshell
import "Fail.js" as Fail

QtObject {
    id: root

    required property string relativePath

    readonly property string configHome: Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")
    readonly property string filePath: configHome + "/" + relativePath

    required property string parsedEnvironment

    readonly property var cachedContent: createContentCache()

    function createContentCache() {
        let parsed = null;
        return () => {
            if (parsed === null)
                parsed = parseFile();
            return parsed;
        };
    }

    function content() {
        return cachedContent();
    }

    function parseFile() {
        const text = Quickshell.env(root.parsedEnvironment);
        if (text.length === 0)
            Fail.fail(root.filePath + " is missing or empty");
        try {
            return JSON.parse(text);
        } catch (err) {
            Fail.fail("invalid parsed YAML in " + root.filePath + ": " + err.message);
        }
    }

    function requireKey(path) {
        const value = optionalKey(path);
        if (value === null)
            Fail.fail(root.filePath + " has no key " + path);
        return value;
    }

    function optionalKey(path) {
        const value = path.split(".").reduce((node, key) => (node || {})[key], content());
        return value === undefined ? null : value;
    }
}
