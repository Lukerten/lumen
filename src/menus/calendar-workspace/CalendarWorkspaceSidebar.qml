import QtQuick
import "../../core"
import ".."

Item {
    id: root

    required property var palette
    required property var workspace
    readonly property real em: Config.fontSizeMedium

    function weekNumber(dateValue) {
        const date = new Date(Date.UTC(dateValue.getFullYear(), dateValue.getMonth(), dateValue.getDate()));
        const weekday = date.getUTCDay() || 7;
        date.setUTCDate(date.getUTCDate() + 4 - weekday);
        const yearStart = Date.UTC(date.getUTCFullYear(), 0, 1);
        return Math.ceil(((date.getTime() - yearStart) / 86400000 + 1) / 7);
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.alpha(root.palette.menuAltSurfaceColor, 0.16)
    }

    Rectangle {
        width: 1
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        color: Qt.alpha(root.palette.menuAltColor, 0.16)
    }

    Column {
        anchors.fill: parent
        anchors.margins: root.em
        spacing: root.em * 0.65

        Row {
            width: parent.width
            height: root.em * 3
            spacing: root.em * 0.3
            Column {
                id: agendaSummary
                width: root.workspace.panelMode === "agenda" ? Math.min(Math.max(dateLabel.implicitWidth, eventCountLabel.implicitWidth), Math.max(0, parent.width - todayButton.width - newButton.width - root.em * 0.9)) : 0
                anchors.verticalCenter: parent.verticalCenter
                spacing: root.em * 0.1
                visible: root.workspace.panelMode === "agenda"
                Text {
                    id: dateLabel
                    width: agendaSummary.width
                    text: Qt.formatDate(root.workspace.selectedDate, "dd MMMM yyyy")
                    color: root.palette.menuTextColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }
                Text {
                    id: eventCountLabel
                    width: agendaSummary.width
                    text: "Week " + root.weekNumber(root.workspace.selectedDate) + " · " + root.workspace.selectedEvents.length + (root.workspace.selectedEvents.length === 1 ? " event" : " events")
                    color: root.palette.menuAltColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium * 0.78
                    elide: Text.ElideRight
                }
            }
            Item {
                width: Math.max(0, parent.width - agendaSummary.width - todayButton.width - newButton.width - root.em * 0.9)
                height: 1
            }
            WorkspaceActionButton {
                id: todayButton
                label: "Today"
                palette: root.palette
                primary: false
                onClicked: root.workspace.goToToday()
            }
            WorkspaceActionButton {
                id: newButton
                label: "+ New"
                palette: root.palette
                primary: true
                onClicked: root.workspace.openEditor("new")
            }
        }

        Item {
            width: parent.width
            height: parent.height - root.em * 4.3

            Column {
                anchors.fill: parent
                spacing: root.em * 0.8
                visible: root.workspace.panelMode === "agenda"

                Item {
                    id: agendaSection
                    width: parent.width
                    height: Math.max(0, (parent.height - parent.spacing) * 0.6 - root.em * 2.2)

                    Column {
                        anchors.fill: parent
                        spacing: 0
                        Item {
                            width: parent.width
                            height: root.workspace.selectedEvents.length >= 4 ? parent.height : Math.max(root.em * 2.5, Math.min(root.workspace.selectedEvents.length, 3) * root.em * 4.5 + Math.max(0, Math.min(root.workspace.selectedEvents.length, 3) - 1) * root.em * 0.45)
                            ListView {
                                id: agendaEvents
                                anchors.fill: parent
                                clip: true
                                spacing: root.em * 0.45
                                model: root.workspace.selectedEvents
                                delegate: WorkspaceAgendaCard {
                                    required property var modelData
                                    width: ListView.view.width
                                    event: modelData
                                    palette: root.palette
                                    workspace: root.workspace
                                }
                            }
                            Text {
                                anchors.centerIn: parent
                                visible: root.workspace.selectedEvents.length === 0 && !root.workspace.loading
                                text: root.workspace.status || "No events on this day"
                                color: root.workspace.status ? Theme.palette.base08 : root.palette.menuAltColor
                                font.family: Config.fontFamily
                                font.pixelSize: Config.fontSizeMedium * 0.78
                            }
                            VerticalScrollFades {
                                anchors.fill: parent
                                z: 2
                                flickable: agendaEvents
                                fadeColor: root.palette.menuSurfaceColor
                                fadeHeight: root.em * 1.25
                            }
                        }
                    }
                }
                Column {
                    width: parent.width
                    height: Math.max(0, parent.height - agendaSection.height - parent.spacing)
                    spacing: root.em * 0.55
                    Item {
                        width: parent.width
                        height: root.em * 0.55
                    }
                    Text {
                        x: root.em * 0.45
                        height: root.em * 1.2
                        text: "Calendars"
                        color: root.palette.menuTextColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeMedium
                        font.weight: Font.DemiBold
                    }
                    Item {
                        width: parent.width
                        height: Math.max(0, parent.height - root.em * 2.9)
                        ListView {
                            id: calendarList
                            anchors.fill: parent
                            clip: true
                            model: root.workspace.calendars
                            delegate: CalendarVisibilityRow {
                                required property var modelData
                                required property int index
                                width: ListView.view.width
                                calendar: modelData
                                palette: root.palette
                                workspace: root.workspace
                                listView: calendarList
                                rowIndex: index
                            }
                        }
                        VerticalScrollFades {
                            anchors.fill: parent
                            z: 2
                            flickable: calendarList
                            fadeColor: root.palette.menuSurfaceColor
                            fadeHeight: root.em * 1.1
                        }
                    }
                }
            }
            WorkspaceEventDetails {
                anchors.fill: parent
                visible: root.workspace.panelMode === "detail"
                palette: root.palette
                workspace: root.workspace
            }

            WorkspaceEditor {
                anchors.fill: parent
                visible: root.workspace.panelMode === "edit"
                palette: root.palette
                workspace: root.workspace
            }
        }
    }
}
