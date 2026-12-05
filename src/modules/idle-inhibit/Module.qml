import QtQuick
import "../../core"

Text {
    id: root

    property string monitorName: ""
    property var style: ({})

    // 󰒲 when the system may idle, 󰒳 while idling is inhibited.
    text: IdleInhibit.inhibited ? "󰒳" : "󰒲"
    font.family: root.style.family
    font.pixelSize: root.style.pixelSize
    color: root.style.color

    ClickArea {
        anchors.fill: parent
        moduleName: "idle-inhibit"
        leftBuiltIn: () => IdleInhibit.toggle()
    }
}
