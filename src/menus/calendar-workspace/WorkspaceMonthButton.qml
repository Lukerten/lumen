import QtQuick
import "../../core"

Rectangle {
    id: root

    required property int direction
    required property var palette
    required property var workspace
    readonly property real em: Config.fontSizeMedium
    width: root.em * 2.2
    height: root.em * 2.2
    anchors.verticalCenter: parent.verticalCenter
    radius: Config.barRounding * 0.55
    color: pointer.containsMouse ? root.palette.menuAltSurfaceColor : "transparent"

    Text {
        anchors.centerIn: parent
        text: root.direction < 0 ? "‹" : "›"
        color: root.palette.menuAltColor
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeLarge
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.workspace.navigatePeriod(root.direction)
    }
}
