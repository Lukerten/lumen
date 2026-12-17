import QtQuick
import "../../core"

Row {
    id: root

    required property var palette
    signal openWorkspaceRequested(string date)
    required property string date
    readonly property real em: Config.fontSizeMedium
    readonly property int labelSize: Math.round(root.em * 0.875)
    spacing: root.em
    height: root.em * 3.2

    Rectangle {
        id: newEventButton
        width: newEventLabel.implicitWidth + root.em * 1.8
        height: root.em * 2.4
        anchors.verticalCenter: parent.verticalCenter
        radius: Config.barRounding * 0.65
        color: root.palette.menuAccentColor
        Text {
            id: newEventLabel
            anchors.centerIn: parent
            text: "+  New event"
            color: Theme.palette.base00
            font.family: Config.fontFamily
            font.pixelSize: root.labelSize
            font.weight: Font.DemiBold
        }
    }

    Item {
        width: Math.max(0, parent.width - newEventButton.width - openCalendarButton.width - root.em * 2)
        height: 1
    }

    Rectangle {
        id: openCalendarButton
        width: openCalendarLabel.implicitWidth + root.em
        height: root.em * 2.4
        anchors.verticalCenter: parent.verticalCenter
        radius: Config.barRounding * 0.55
        color: "transparent"
        Text {
            id: openCalendarLabel
            anchors.centerIn: parent
            text: "Open calendar  →"
            color: root.palette.menuAltColor
            font.family: Config.fontFamily
            font.pixelSize: root.labelSize
            font.weight: Font.DemiBold
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: root.openWorkspaceRequested(root.date)
        }
    }
}
