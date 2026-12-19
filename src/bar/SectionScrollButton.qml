import QtQuick
import "../core"

Rectangle {
    id: root

    required property bool atStart
    required property bool rtl
    required property string accessibleName

    signal clicked

    width: 24
    height: 24
    x: root.atStart ? 0 : parent.width - width
    anchors.verticalCenter: parent.verticalCenter
    radius: 5
    color: Theme.palette.base02

    Text {
        anchors.centerIn: parent
        text: root.atStart === root.rtl ? "›" : "‹"
        color: Theme.palette.base05
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeMedium
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor

        Accessible.role: Accessible.Button
        Accessible.name: root.accessibleName

        onClicked: root.clicked()
    }
}
