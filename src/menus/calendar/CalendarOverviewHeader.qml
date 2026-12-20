import QtQuick
import "../../core"

Item {
    id: root

    required property date now
    required property string countdownText
    required property color textColor
    required property color mutedColor
    required property color hoverSurfaceColor
    signal closeRequested

    readonly property real em: Config.fontSizeMedium
    implicitHeight: root.em * 2

    Text {
        id: title
        anchors.verticalCenter: parent.verticalCenter
        text: "Today"
        color: root.textColor
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeLarge
        font.weight: Font.DemiBold
    }

    Text {
        anchors.left: title.right
        anchors.leftMargin: root.em * 0.75
        anchors.baseline: title.baseline
        anchors.right: countdown.left
        anchors.rightMargin: root.em * 0.5
        text: Qt.formatDate(root.now, "d. MMMM yyyy")
        color: root.mutedColor
        font.family: Config.fontFamily
        font.pixelSize: root.em * 0.8
        elide: Text.ElideRight
    }

    Text {
        id: countdown
        anchors.right: closeButton.left
        anchors.rightMargin: root.em * 0.6
        anchors.baseline: title.baseline
        text: root.countdownText
        color: root.mutedColor
        font.family: Config.fontFamily
        font.pixelSize: root.em * 0.8
    }

    Rectangle {
        id: closeButton
        anchors.top: parent.top
        anchors.right: parent.right
        width: root.em * 2
        height: width
        radius: Config.barRounding * 0.5
        color: closeMouse.containsMouse ? root.hoverSurfaceColor : "transparent"

        Text {
            anchors.centerIn: parent
            text: "×"
            color: root.mutedColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeLarge
        }

        MouseArea {
            id: closeMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.closeRequested()
        }
    }
}
