import QtQuick
import "../core"

Loader {
    id: root

    required property string name
    required property var style
    property string monitorName: ""

    readonly property var registered: Registry.components[name]
    readonly property bool custom: Registry.isCustom(name)

    // Precedence: the module's own setting, then the block's, then the bar's. A module.json
    // default is the lowest level, so it is never read here.
    readonly property string colorSlot: Config.configuredOption(root.name, "color") ?? ""
    readonly property string backgroundSlot: Config.configuredOption(root.name, "background") ?? ""

    readonly property var moduleStyle: ({
            family: root.style.family,
            pixelSize: root.style.pixelSize,
            color: root.colorSlot === "" ? root.style.color : Theme.palette[root.colorSlot],
            maxWidth: root.style.maxWidth
        })

    sourceComponent: {
        if (registered !== undefined)
            return registered;
        return custom ? customComponent : fallback;
    }

    Component.onCompleted: {
        if (registered === undefined && !custom)
            console.warn(`lumen: module "${name}" is not in Registry.qml, showing its name instead`);
    }

    Rectangle {
        x: 0
        y: 0
        z: -1
        width: root.item ? root.item.width : 0
        height: root.item ? root.item.height : 0
        visible: root.backgroundSlot !== ""
        color: root.backgroundSlot === "" ? "transparent" : Theme.palette[root.backgroundSlot]
        radius: Config.barRounding
    }

    Binding {
        target: root.item
        property: "style"
        value: root.moduleStyle
    }

    Binding {
        target: root.item
        property: "monitorName"
        value: root.monitorName
    }

    Component {
        id: customComponent

        Custom {
            moduleName: root.name
        }
    }

    Component {
        id: fallback

        Fallback {
            text: root.name
            style: root.style
        }
    }
}
