import QtQuick
import "../../core"

Text {
    id: root

    property string monitorName: ""
    property var style: ({})

    text: "󰍡"
    font.family: root.style.family
    font.pixelSize: root.style.pixelSize
    color: root.style.color

    ClickArea {
        anchors.fill: parent
        moduleName: "notifications"
    }
}
