import QtQuick
import "../../core"
import ".."

Rectangle {
    id: root

    required property var event
    required property var palette
    required property var workspace
    readonly property real em: Config.fontSizeMedium
    height: root.em * 4.5
    radius: Config.barRounding * 0.6
    color: hover.containsMouse ? root.palette.menuAltSurfaceColor : Qt.alpha(root.palette.menuAltSurfaceColor, 0.58)
    border.color: Qt.alpha(root.palette.menuAltColor, 0.08)

    Row {
        anchors.fill: parent
        anchors.margins: root.em * 0.6
        spacing: root.em * 0.55

        Rectangle {
            width: root.em * 0.22
            height: parent.height
            radius: width
            color: Theme.palette[root.workspace.colorFor(root.event)] ?? root.palette.menuAccentColor
        }

        Column {
            width: parent.width - root.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: root.em * 0.1
            Text {
                text: root.event.all_day ? "All day" : root.event.local_start.slice(11, 16)
                color: root.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
            }
            Text {
                width: parent.width
                text: root.event.title
                color: root.palette.menuTextColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                text: (root.event.calendar_name || root.event.calendar_id) + " · " + root.workspace.durationLabel(root.event)
                color: root.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
                elide: Text.ElideRight
            }
        }
    }

    MouseArea {
        id: hover
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.workspace.selectEvent(root.event)
    }
}
