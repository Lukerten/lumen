import QtQuick
import "../../core"
import ".."

Rectangle {
    id: root

    required property string title
    required property string accent
    required property var palette
    signal clicked
    readonly property real em: Config.fontSizeMedium
    radius: Config.barRounding * 0.25
    color: Qt.alpha(Theme.palette[root.accent] ?? root.palette.menuAccentColor, 0.14)

    Rectangle {
        anchors.left: parent.left
        anchors.leftMargin: root.em * 0.2
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(2, root.em * 0.24)
        height: width
        radius: width / 2
        color: Theme.palette[root.accent] ?? root.palette.menuAccentColor
    }

    Text {
        anchors.fill: parent
        anchors.leftMargin: root.em * 0.58
        anchors.rightMargin: root.em * 0.2
        text: root.title
        color: root.palette.menuTextColor
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeMedium * 0.72
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
