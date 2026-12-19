import QtQuick
import "../../core"

Item {
    id: root

    property string moduleName: ""
    property string monitorName: ""
    property var style: ({})

    readonly property string text: Config.moduleOption(root.moduleName, "text") ?? ""

    visible: root.text.length > 0
    width: root.visible ? Math.max(label.implicitWidth, 24) : 0
    height: Math.max(label.implicitHeight, 24)

    Text {
        id: label

        anchors.centerIn: parent
        text: root.text
        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        color: root.style.color
    }

    ClickArea {
        anchors.fill: parent
        moduleName: root.moduleName
        accessibleName: root.text
    }
}
