import QtQuick
import "../../core"
import QtQuick.Controls as Controls

Item {
    id: root

    readonly property real em: Config.fontSizeMedium
    readonly property real gap: root.em * 0.45
    required property var events
    required property string status
    required property bool loading
    property color textColor: Theme.palette.base05
    property color accentColor: Theme.palette.base0D

    implicitWidth: root.em * 18

    ScrollArea {
        id: agendaScroll

        anchors.fill: parent

        Column {
            width: agendaScroll.width
            height: childrenRect.height
            spacing: root.gap * 0.35

            Item {
                width: parent.width
                height: visible ? agendaScroll.height : 0
                visible: root.loading || root.status !== "" || root.events.length === 0

                Column {
                    anchors.centerIn: parent
                    spacing: root.gap * 0.5

                    Controls.BusyIndicator {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: root.em * 1.5
                        height: width
                        running: root.loading
                        visible: root.loading
                    }

                    Text {
                        width: agendaScroll.width
                        horizontalAlignment: Text.AlignHCenter
                        text: root.loading ? "Loading agenda" : root.status || "No events"
                        color: root.status ? Theme.palette.base08 : root.textColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeSmall
                        wrapMode: Text.Wrap
                    }
                }
            }

            Repeater {
                model: root.events

                delegate: Item {
                    id: agendaEntry
                    required property var modelData

                    width: agendaScroll.width
                    height: root.em * 3.1

                    Rectangle {
                        width: Math.max(2, root.em / 8)
                        height: parent.height - root.em * 0.7
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        radius: width / 2
                        color: root.accentColor
                    }

                    Column {
                        anchors.fill: parent
                        anchors.leftMargin: root.em * 0.65
                        anchors.rightMargin: root.em * 0.25
                        anchors.topMargin: root.em * 0.35
                        anchors.bottomMargin: root.em * 0.3
                        spacing: root.em * 0.08

                        Text {
                            width: parent.width
                            text: agendaEntry.modelData.time
                            color: root.accentColor
                            font.family: Config.fontFamily
                            font.pixelSize: Config.fontSizeSmall
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                        }

                        Text {
                            width: parent.width
                            text: agendaEntry.modelData.title
                            textFormat: Text.PlainText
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
