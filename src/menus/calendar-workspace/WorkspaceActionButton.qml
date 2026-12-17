import QtQuick
import "../../core"
import ".."

Rectangle {
    id: root

    required property string label
    required property var palette
    required property bool primary
    signal clicked
    readonly property real em: Config.fontSizeMedium
    width: actionLabel.implicitWidth + root.em * 1.4
    height: root.em * 2.35
    radius: Config.barRounding * 0.5
    color: root.primary ? root.palette.menuAccentColor : hover.containsMouse ? root.palette.menuAltSurfaceColor : "transparent"
    border.color: root.primary ? root.palette.menuAccentColor : root.palette.menuAltSurfaceColor

    Text {
        id: actionLabel
        anchors.centerIn: parent
        text: root.label
        color: root.primary ? Theme.palette.base00 : root.palette.menuAltColor
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeMedium * 0.78
        font.weight: root.primary ? Font.DemiBold : Font.Normal
    }

    MouseArea {
        id: hover
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
