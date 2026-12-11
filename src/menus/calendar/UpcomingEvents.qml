import QtQuick
import "../../core"
import QtQuick.Controls as Controls

Item {
    id: root

    readonly property real em: Config.fontSizeMedium
    readonly property real gap: root.em * 0.75
    readonly property real headerHeight: root.em * 2.8
    required property date date
    required property var events
    required property string status
    required property bool loading
    required property bool syncing
    signal syncRequested
    property color textColor: Theme.palette.base05
    property color accentColor: Theme.palette.base0D
    property color backgroundAccentColor: Theme.palette.base01

    implicitWidth: root.em * 18

    Column {
        anchors.fill: parent
        spacing: root.gap

        Item {
            width: parent.width
            height: root.headerHeight

            Text {
                anchors.left: parent.left
                anchors.right: syncButton.left
                anchors.rightMargin: root.gap
                anchors.verticalCenter: parent.verticalCenter
                text: Qt.formatDate(root.date, "ddd, d MMM")
                color: root.textColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }

            Controls.Button {
                id: syncButton
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                enabled: !root.syncing
                Accessible.name: "Sync calendars"
                width: root.headerHeight
                height: root.headerHeight
                onClicked: root.syncRequested()
                contentItem: Text {
                    text: "⟳"
                    color: root.accentColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeLarge
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    color: root.backgroundAccentColor
                    radius: Config.barRounding
                    border.width: syncButton.visualFocus ? 1 : 0
                    border.color: root.accentColor
                }
            }
        }

        ScrollArea {
            id: agendaScroll
            width: parent.width
            height: parent.height - root.headerHeight - root.gap

            Column {
                width: agendaScroll.width
                height: childrenRect.height
                spacing: root.gap * 0.4

                Item {
                    width: parent.width
                    height: visible ? (root.loading ? root.em * 7 : root.em * 3) : 0
                    visible: root.loading || root.status !== "" || root.events.length === 0

                    Controls.BusyIndicator {
                        id: busyIndicator
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.top: parent.top
                        width: root.em * 1.8
                        height: width
                        running: root.loading
                        visible: root.loading
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.top: root.loading ? busyIndicator.bottom : parent.top
                        anchors.topMargin: root.loading ? root.gap * 0.4 : 0
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: root.loading ? "Loading your calendar" : root.status || "No events for this day"
                        color: root.status ? Theme.palette.base08 : root.textColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeMedium
                        wrapMode: Text.Wrap
                    }
                }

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
                                text: agendaEntry.modelData.time
                                color: root.textColor
                                font.family: Config.fontFamily
                                font.pixelSize: Config.fontSizeMedium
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
}
