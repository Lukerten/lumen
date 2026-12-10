import QtQuick
import "../../core"
import "SampleAgenda.js" as SampleAgenda

Item {
    id: root

    readonly property real em: Config.fontSizeMedium
    readonly property real gap: root.em * 0.75
    readonly property real headerHeight: root.em * 2.8
    property var events: SampleAgenda.entries
    property color textColor: Theme.palette.base05
    property color accentColor: Theme.palette.base0D
    property color backgroundAccentColor: Theme.palette.base01

    implicitWidth: root.em * 18

    Column {
        anchors.fill: parent
        spacing: root.gap

        Text {
            width: parent.width
            height: root.headerHeight
            verticalAlignment: Text.AlignVCenter
            text: "UPCOMING"
            color: root.textColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium
            font.weight: Font.DemiBold
            elide: Text.ElideRight
        }

        ScrollArea {
            id: agendaScroll
            width: parent.width
            height: parent.height - root.headerHeight - root.gap

            Column {
                width: agendaScroll.width
                height: childrenRect.height
                spacing: root.gap * 0.4

                Repeater {
                    model: root.events

                    delegate: Rectangle {
                        id: agendaEntry
                        required property var modelData
                        width: agendaScroll.width
                        height: root.em * 4.1
                        radius: Config.barRounding
                        color: root.backgroundAccentColor

                        Rectangle {
                            width: Math.max(2, root.em / 7)
                            height: parent.height - root.em
                            anchors.left: parent.left
                            anchors.leftMargin: root.em * 0.5
                            anchors.verticalCenter: parent.verticalCenter
                            radius: width / 2
                            color: root.accentColor
                        }

                        Column {
                            anchors.fill: parent
                            anchors.leftMargin: root.em * 1.1
                            anchors.rightMargin: root.em * 0.5
                            anchors.topMargin: root.em * 0.45
                            anchors.bottomMargin: root.em * 0.35
                            spacing: root.em * 0.1

                            Text {
                                width: parent.width
                                text: agendaEntry.modelData.date + "  ·  " + agendaEntry.modelData.time
                                color: root.textColor
                                font.family: Config.fontFamily
                                font.pixelSize: Config.fontSizeMedium
                                elide: Text.ElideRight
                            }

                            Text {
                                width: parent.width
                                text: agendaEntry.modelData.title
                                color: root.textColor
                                font.family: Config.fontFamily
                                font.pixelSize: Config.fontSizeMedium
                                elide: Text.ElideRight
                            }
                        }
                    }
                }
            }
        }
    }
}
