import QtQuick
import Quickshell.Bluetooth
import "../../core"

Item {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property var adapter: Bluetooth.defaultAdapter

    visible: root.adapter !== null
    width: label.implicitWidth
    height: label.implicitHeight

    Text {
        id: label

        text: root.adapter?.enabled ? "󰂯" : "󰂲"
        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        color: root.style.color
    }

    ClickArea {
        anchors.fill: parent
        moduleName: "bluetooth"
    }
}
