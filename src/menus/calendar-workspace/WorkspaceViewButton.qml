import QtQuick
import "../../core"

Rectangle {
    id: root

    required property string mode
    required property var palette
    required property var workspace
    readonly property real em: Config.fontSizeMedium
    width: root.em * 4.5
    height: root.em * 2.2
    anchors.verticalCenter: parent.verticalCenter
    radius: Config.barRounding * 0.5
    color: root.workspace.viewMode === root.mode ? root.palette.menuAltSurfaceColor : pointer.containsMouse ? Qt.alpha(root.palette.menuAltSurfaceColor, 0.55) : "transparent"

    Text {
        anchors.centerIn: parent
        text: root.mode === "month" ? "Month" : "Week"
        color: root.workspace.viewMode === root.mode ? root.palette.menuTextColor : root.palette.menuAltColor
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeMedium * 0.78
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            root.workspace.viewMode = root.mode;
        }
    }
}
