import QtQuick
import Quickshell.Bluetooth
import "../../core"

Item {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property var adapter: Bluetooth.defaultAdapter

    visible: root.adapter !== null
    width: Math.max(label.implicitWidth, 24)
    height: Math.max(label.implicitHeight, 24)

    Text {
        id: label

        text: root.adapter?.enabled ? "󰂯" : "󰂲"
        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        color: root.style.color
        anchors.centerIn: parent
    }

    ClickArea {
        anchors.fill: parent
        moduleName: "bluetooth"
        accessibleName: root.adapter?.enabled ? "Bluetooth on" : "Bluetooth off"
    }
}
