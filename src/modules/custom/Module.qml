import QtQuick
import "../../core"

Item {
    id: root

    // The layout slug, custom-<name>. Its options live under modules.custom-<name>.
    property string moduleName: ""
    property string monitorName: ""
    property var style: ({})

    readonly property string text: Config.moduleOption(root.moduleName, "text") ?? ""
    readonly property real pad: Math.round((root.style.pixelSize ?? 16) / 2)

    visible: root.text.length > 0
    width: root.visible ? label.implicitWidth + root.pad * 2 : 0
    height: label.implicitHeight

    Text {
        id: label

        anchors.centerIn: parent
        text: root.text
        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        color: root.style.color
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton

        onClicked: mouse => {
            const option = mouse.button === Qt.LeftButton ? "click-left" : mouse.button === Qt.MiddleButton ? "click-middle" : "click-right";
            Actions.run(Config.moduleOption(root.moduleName, option));
        }
    }
}
