pragma ComponentBehavior: Bound

import QtQuick
import "../../core"
import ".."

Rectangle {
    id: root

    required property var palette
    required property var calendars
    required property string selectedId
    readonly property real em: Config.fontSizeMedium

    signal picked(string calendarId)

    radius: Config.barRounding * 0.55
    color: root.palette.menuSurfaceColor
    border.color: root.palette.menuAltSurfaceColor

    ListView {
        id: calendarList
        anchors.fill: parent
        anchors.margins: root.em * 0.35
        clip: true
        spacing: root.em * 0.15
        model: root.calendars

        delegate: Rectangle {
            id: calendarOption
            required property var modelData
            readonly property bool selected: calendarOption.modelData.id === root.selectedId
            width: ListView.view.width
            height: root.em * 2.35
            radius: Config.barRounding * 0.35
            color: calendarOption.selected || itemMouse.containsMouse ? root.palette.menuAltSurfaceColor : "transparent"

            Row {
                anchors.fill: parent
                anchors.leftMargin: root.em * 0.55
                anchors.rightMargin: root.em * 0.45
                spacing: root.em * 0.45

                Rectangle {
                    id: optionDot
                    width: root.em * 0.48
                    height: width
                    radius: width / 2
                    anchors.verticalCenter: parent.verticalCenter
                    color: Theme.palette[calendarOption.modelData.color] ?? root.palette.menuAccentColor
                }

                Text {
                    width: parent.width - optionDot.width - checkLabel.implicitWidth - root.em * 0.9
                    height: parent.height
                    text: calendarOption.modelData.display_name
                    color: root.palette.menuTextColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium * 0.78
                    elide: Text.ElideRight
                    verticalAlignment: Text.AlignVCenter
                }

                Text {
                    id: checkLabel
                    visible: calendarOption.selected
                    anchors.verticalCenter: parent.verticalCenter
                    text: "✓"
                    color: root.palette.menuAccentColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium * 0.72
                    font.weight: Font.DemiBold
                }
            }

            MouseArea {
                id: itemMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.picked(calendarOption.modelData.id)
            }
        }
    }

    VerticalScrollFades {
        anchors.fill: parent
        anchors.margins: root.em * 0.35
        z: 2
        flickable: calendarList
        fadeColor: root.palette.menuSurfaceColor
        fadeHeight: root.em * 1.1
    }
}
