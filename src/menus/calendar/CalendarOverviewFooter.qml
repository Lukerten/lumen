import QtQuick
import "../../core"
import ".."

Row {
    id: root

    required property color accentColor
    required property color mutedColor
    required property string date
    signal newEventRequested(string date)
    signal openCalendarRequested(string date)
    readonly property real em: Config.fontSizeMedium
    readonly property int labelSize: Math.round(root.em * 0.875)
    spacing: root.em
    height: root.em * 3.2

    CalendarOverviewFooterButton {
        id: newEventButton
        height: root.em * 2.4
        anchors.verticalCenter: parent.verticalCenter
        horizontalPadding: root.em * 1.8
        radius: Config.barRounding * 0.65
        color: root.accentColor
        label: "+  New event"
        labelColor: Theme.palette.base00
        labelSize: root.labelSize
        onClicked: root.newEventRequested(root.date)
    }

    Item {
        width: Math.max(0, parent.width - newEventButton.width - openCalendarButton.width - root.em * 2)
        height: 1
    }

    CalendarOverviewFooterButton {
        id: openCalendarButton
        height: root.em * 2.4
        anchors.verticalCenter: parent.verticalCenter
        radius: Config.barRounding * 0.55
        label: "Open calendar  →"
        labelColor: root.mutedColor
        labelSize: root.labelSize
        onClicked: root.openCalendarRequested(root.date)
    }
}
