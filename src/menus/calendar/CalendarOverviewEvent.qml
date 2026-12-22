import QtQuick
import "../../core"

Item {
    id: root

    required property var event
    required property color eventColor
    required property bool past
    required property bool firstEvent
    required property bool lastEvent
    required property string metadata
    required property string timeLabel
    required property color textColor
    required property color mutedColor
    required property bool highlighted
    required property color highlightColor
    readonly property real em: Config.fontSizeMedium
    opacity: root.past ? 0.56 : 1

    Rectangle {
        anchors.fill: parent
        radius: Config.barRounding * 0.55
        color: root.highlighted ? root.highlightColor : "transparent"
    }

    Text {
        width: root.em * 3.1
        anchors.verticalCenter: parent.verticalCenter
        text: root.timeLabel
        color: root.mutedColor
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeSmall
        horizontalAlignment: Text.AlignRight
    }

    Rectangle {
        x: root.em * 4.45
        y: root.firstEvent ? parent.height / 2 : 0
        width: 1
        height: Math.max(0, parent.height - (root.firstEvent ? parent.height / 2 : 0) - (root.lastEvent ? parent.height / 2 : 0))
        visible: !(root.firstEvent && root.lastEvent)
        color: Theme.palette.base02
    }

    Rectangle {
        x: root.em * 4.18
        anchors.verticalCenter: parent.verticalCenter
        width: root.em * 0.55
        height: width
        radius: width / 2
        color: root.eventColor
    }

    Column {
        x: root.em * 5.3
        width: parent.width - x - root.em * 0.35
        anchors.verticalCenter: parent.verticalCenter
        spacing: root.em * 0.08

        Text {
            width: parent.width
            text: root.event.title
            color: root.textColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium
            font.weight: Font.DemiBold
            elide: Text.ElideRight
        }

        Text {
            width: parent.width
            text: root.metadata
            color: root.eventColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeSmall
            elide: Text.ElideRight
        }
    }
}
