import QtQuick
import "../../core"

Text {
    id: root

    property string monitorName: ""
    property var style: ({})

    text: IdleInhibit.inhibited ? "󰒳" : "󰒲"
    font.family: root.style.family
    font.pixelSize: root.style.pixelSize
    color: root.style.color
    width: Math.max(implicitWidth, 24)
    height: Math.max(implicitHeight, 24)
    verticalAlignment: Text.AlignVCenter

    ClickArea {
        anchors.fill: parent
        moduleName: "idle-inhibit"
        accessibleName: IdleInhibit.inhibited ? "Allow the display to sleep" : "Keep the display awake"
        leftBuiltIn: () => IdleInhibit.toggle()
    }
}
