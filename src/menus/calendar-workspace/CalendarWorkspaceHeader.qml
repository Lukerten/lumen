import QtQuick
import "../../core"

Item {
    id: root

    required property var palette
    required property string status
    required property bool loading
    signal newEvent
    readonly property real em: Config.fontSizeMedium

    Row {
        anchors.fill: parent
        spacing: root.em

        Rectangle {
            id: brandMark
            width: root.em * 2.6
            height: width
            anchors.verticalCenter: parent.verticalCenter
            radius: Config.barRounding * 0.6
            color: root.palette.menuAccentSurfaceColor
            border.color: root.palette.menuAltSurfaceColor
            Text {
                anchors.centerIn: parent
                text: "▦"
                color: root.palette.menuAccentColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeLarge
            }
        }

        Column {
            id: titleGroup
            anchors.verticalCenter: parent.verticalCenter
            spacing: root.em * 0.1
            Text {
                text: "Calendar"
                color: root.palette.menuTextColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium
                font.weight: Font.DemiBold
            }
            Text {
                text: root.status || (root.loading ? "Loading calendar…" : "Your schedule, at a glance")
                color: root.status ? Theme.palette.base08 : root.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
                elide: Text.ElideRight
            }
        }

        Item {
            width: Math.max(0, parent.width - brandMark.width - titleGroup.width - newEventButton.width - root.em * 3)
            height: 1
        }

        Rectangle {
            id: newEventButton
            width: newLabel.implicitWidth + root.em * 1.8
            height: root.em * 2.6
            anchors.verticalCenter: parent.verticalCenter
            radius: Config.barRounding * 0.55
            color: root.palette.menuAccentColor
            Text {
                id: newLabel
                anchors.centerIn: parent
                text: "+  New event"
                color: Theme.palette.base00
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
                font.weight: Font.DemiBold
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.newEvent()
            }
        }
    }
}
