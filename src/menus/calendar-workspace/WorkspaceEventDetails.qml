import QtQuick
import "../../core"
import ".."

Item {
    id: root

    required property var palette
    required property var workspace
    readonly property real em: Config.fontSizeMedium
    property bool confirmDelete: false
    property string deleteScope: "all"

    function cycleDeleteScope() {
        const scopes = ["all", "upcoming", "instance"];
        root.deleteScope = scopes[(scopes.indexOf(root.deleteScope) + 1) % scopes.length];
    }

    Column {
        anchors.fill: parent
        spacing: root.em * 0.8

        Text {
            text: "‹  " + Qt.formatDate(root.workspace.selectedDate, "dddd, MMM d")
            color: root.palette.menuAccentColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium * 0.78
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    root.confirmDelete = false;
                    root.workspace.panelMode = "agenda";
                    root.workspace.selectedEvent = null;
                }
            }
        }

        Text {
            width: parent.width
            text: root.workspace.selectedEvent?.title ?? ""
            color: root.palette.menuTextColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeLarge
            font.weight: Font.DemiBold
            wrapMode: Text.Wrap
        }

        Text {
            width: parent.width
            text: root.eventTime
            color: root.palette.menuAltColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium * 0.78
            wrapMode: Text.Wrap
        }

        Row {
            spacing: root.em * 0.45
            Rectangle {
                width: root.em * 0.55
                height: width
                radius: width / 2
                anchors.verticalCenter: parent.verticalCenter
                color: Theme.palette[root.workspace.colorFor(root.workspace.selectedEvent ?? ({}))] ?? root.palette.menuAccentColor
            }
            Text {
                text: root.workspaceCalendarName
                color: root.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
            }
        }

        Text {
            width: parent.width
            visible: (root.workspace.eventDetails?.location ?? "") !== ""
            text: "⌖  " + (root.workspace.eventDetails?.location ?? "")
            color: root.palette.menuAltColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium * 0.78
            wrapMode: Text.Wrap
        }

        Text {
            width: parent.width
            text: root.workspace.eventDetails ? (root.workspace.eventDetails.description || "No description") : "Loading event details…"
            color: root.palette.menuTextColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium * 0.78
            wrapMode: Text.Wrap
        }

        Item {
            width: 1
            height: root.em * 0.3
        }

        Row {
            width: parent.width
            spacing: root.em * 0.4
            WorkspaceActionButton {
                label: "Edit"
                palette: root.palette
                primary: false
                onClicked: root.workspace.openEditor("edit")
            }
            WorkspaceActionButton {
                label: "Move"
                palette: root.palette
                primary: false
                onClicked: root.workspace.openEditor("move")
            }
        }

        WorkspaceActionButton {
            label: root.confirmDelete ? "Cancel delete" : "Delete event…"
            palette: root.palette
            primary: false
            onClicked: root.confirmDelete = !root.confirmDelete
        }

        Row {
            visible: root.confirmDelete
            width: parent.width
            spacing: root.em * 0.4
            Text {
                width: parent.width - keepButton.width - deleteButton.width - root.em * 0.8
                text: root.workspace.selectedEvent?.recurring ? "Delete series scope: " + root.deleteScope : "Delete this event?"
                color: root.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
                wrapMode: Text.Wrap
                MouseArea {
                    anchors.fill: parent
                    visible: root.workspace.selectedEvent?.recurring ?? false
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.cycleDeleteScope()
                }
            }
            WorkspaceActionButton {
                id: keepButton
                label: "Keep"
                palette: root.palette
                primary: false
                onClicked: root.confirmDelete = false
            }
            WorkspaceActionButton {
                id: deleteButton
                label: "Delete"
                palette: root.palette
                primary: true
                onClicked: {
                    root.workspace.deleteEvent(root.workspace.selectedEvent, root.deleteScope);
                    root.confirmDelete = false;
                    root.workspace.panelMode = "agenda";
                    root.workspace.selectedEvent = null;
                }
            }
        }
    }

    readonly property string workspaceCalendarName: root.workspace.calendarFor(root.workspace.selectedEvent?.calendar_id ?? "")?.display_name ?? ""
    readonly property string eventTime: {
        const event = root.workspace.selectedEvent;
        if (!event)
            return "";
        if (event.all_day)
            return "All day · " + Qt.formatDate(new Date(event.local_start + "T12:00:00"), "dddd, MMM d");
        return event.local_start.slice(11, 16) + "–" + event.local_end.slice(11, 16) + " · " + Qt.formatDate(new Date(event.local_start.slice(0, 10) + "T12:00:00"), "dddd, MMM d");
    }
}
