import QtQuick
import "../../core"
import ".."

Item {
    id: root

    required property var palette
    required property var workspace
    readonly property real em: Config.fontSizeMedium
    property string scope: "all"
    property string calendarId: ""
    property bool allDay: false
    property bool crossesDays: false
    property bool calendarPickerOpen: false
    readonly property real calendarPickerHeight: Math.min(root.workspace.calendars.length * root.em * 2.6 + root.em, Math.max(root.em * 3, root.height * 0.65))
    readonly property point calendarPickerAnchor: calendarSelector.mapToItem(root, 0, calendarSelector.height + root.em * 0.25)

    function initialize() {
        const event = root.workspace.selectedEvent;
        titleField.text = event ? event.title : "";
        dateField.text = event ? event.local_start.slice(0, 10) : root.workspace.selectedKey;
        startField.text = event && !event.all_day ? event.local_start.slice(11, 16) : "09:00";
        endField.text = event && !event.all_day ? event.local_end.slice(11, 16) : "10:00";
        endDateField.text = event ? event.local_end.slice(0, 10) : dateField.text;
        descriptionField.text = event ? root.workspace.eventDetails?.description ?? "" : "";
        locationField.text = event ? root.workspace.eventDetails?.location ?? "" : "";
        root.allDay = event ? event.all_day : false;
        root.crossesDays = event ? event.local_end.slice(0, 10) !== event.local_start.slice(0, 10) : false;
        root.calendarId = event ? event.calendar_id : (root.workspace.calendars[0]?.id ?? "");
        root.scope = "all";
    }

    function cycleCalendar() {
        if (!root.workspace.calendars.length)
            return;
        let index = root.workspace.calendars.findIndex(calendar => calendar.id === root.calendarId);
        index = (index + 1) % root.workspace.calendars.length;
        root.calendarId = root.workspace.calendars[index].id;
    }

    function selectCalendar(id) {
        root.calendarId = id;
        root.calendarPickerOpen = false;
    }

    function cycleScope() {
        const scopes = ["all", "upcoming", "instance"];
        root.scope = scopes[(scopes.indexOf(root.scope) + 1) % scopes.length];
    }

    function save() {
        const event = root.workspace.selectedEvent;
        const title = titleField.text.trim();
        if (!title || !dateField.text || !root.calendarId) {
            root.workspace.status = "Enter a title, date, and calendar";
            return;
        }
        const date = dateField.text;
        const endDate = root.allDay ? (endDateField.text || Qt.formatDate(new Date(new Date(date + "T12:00:00").getTime() + 86400000), "yyyy-MM-dd")) : date;
        const values = {
            title: title,
            calendarId: root.calendarId,
            allDay: root.allDay,
            start: root.allDay ? date : date + "T" + startField.text,
            end: root.allDay ? (endDate > date ? endDate : Qt.formatDate(new Date(new Date(date + "T12:00:00").getTime() + 86400000), "yyyy-MM-dd")) : (root.crossesDays ? endDateField.text : date) + "T" + endField.text,
            description: descriptionField.text,
            location: locationField.text
        };
        if (!event)
            root.workspace.createEvent(values);
        else if (root.workspace.editorAction === "move")
            root.workspace.moveEvent(event, values.calendarId, values.start, values.end, root.scope);
        else
            root.workspace.editEvent(event, values, root.scope);
        root.workspace.panelMode = event ? "detail" : "agenda";
    }

    onVisibleChanged: if (visible)
        Qt.callLater(root.initialize)
    Connections {
        target: root.workspace
        function onEditorActionChanged() {
            if (root.visible)
                root.initialize();
        }
        function onSelectedEventChanged() {
            if (root.visible)
                root.initialize();
        }
        function onEventDetailsChanged() {
            if (root.visible && root.workspace.panelMode === "edit")
                root.initialize();
        }
    }

    Column {
        anchors.fill: parent
        spacing: root.em * 0.7

        Row {
            width: parent.width
            height: root.em * 2.2
            Text {
                text: "‹  " + (root.workspace.selectedEvent ? "Event details" : "Agenda")
                color: root.palette.menuAccentColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
                verticalAlignment: Text.AlignVCenter
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.workspace.panelMode = root.workspace.selectedEvent ? "detail" : "agenda"
                }
            }
            Item {
                width: Math.max(0, parent.width - title.implicitWidth)
                height: 1
            }
            Text {
                id: title
                text: root.workspace.editorAction === "new" ? "New event" : root.workspace.editorAction === "move" ? "Move event" : "Edit event"
                color: root.palette.menuTextColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium
                font.weight: Font.DemiBold
                horizontalAlignment: Text.AlignRight
            }
        }

        WorkspaceTextField {
            id: titleField
            width: parent.width
            label: "Title"
            palette: root.palette
        }

        Row {
            width: parent.width
            spacing: root.em * 0.5
            WorkspaceTextField {
                id: dateField
                width: (parent.width - root.em * 0.5) / 2
                label: "Date"
                palette: root.palette
            }
            Rectangle {
                id: calendarSelector
                width: parent.width - dateField.width - root.em * 0.5
                height: root.em * 2.5
                anchors.bottom: parent.bottom
                radius: Config.barRounding * 0.5
                color: root.calendarPickerOpen ? root.palette.menuAltSurfaceColor : Qt.alpha(root.palette.menuAltSurfaceColor, 0.72)
                border.color: root.calendarPickerOpen ? root.palette.menuAccentColor : root.palette.menuAltSurfaceColor
                Text {
                    anchors.left: parent.left
                    anchors.leftMargin: root.em * 0.6
                    anchors.right: disclosure.left
                    anchors.rightMargin: root.em * 0.35
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.calendarId ? (root.workspace.calendarFor(root.calendarId)?.display_name ?? root.calendarId) : "Select calendar"
                    color: root.palette.menuTextColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium * 0.78
                    elide: Text.ElideRight
                }
                Text {
                    id: disclosure
                    anchors.right: parent.right
                    anchors.rightMargin: root.em * 0.6
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.calendarPickerOpen ? "⌃" : "⌄"
                    color: root.palette.menuAltColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.calendarPickerOpen = !root.calendarPickerOpen
                }
            }
        }

        Row {
            width: parent.width
            spacing: root.em * 0.5
            WorkspaceTextField {
                id: startField
                width: (parent.width - root.em * 0.5) / 2
                label: root.allDay ? "Starts on" : "Starts"
                palette: root.palette
                visible: !root.allDay
            }
            WorkspaceTextField {
                id: endField
                width: (parent.width - root.em * 0.5) / 2
                label: "Ends"
                palette: root.palette
                visible: !root.allDay
            }
            WorkspaceTextField {
                id: endDateField
                width: parent.width
                label: root.allDay ? "Ends on (exclusive)" : "Ends date"
                palette: root.palette
                visible: root.allDay || root.crossesDays
            }
        }

        Row {
            width: parent.width
            height: root.em * 2
            Text {
                text: root.allDay ? "☑  All day" : "□  All day"
                color: root.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
                verticalAlignment: Text.AlignVCenter
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.allDay = !root.allDay
                }
            }
            Item {
                width: Math.max(0, parent.width - scopeLabel.implicitWidth - root.em * 5)
                height: 1
            }
            Text {
                id: scopeLabel
                visible: root.workspace.selectedEvent?.recurring ?? false
                text: "Repeat: " + root.scope + "  ↻"
                color: root.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
                verticalAlignment: Text.AlignVCenter
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.cycleScope()
                }
            }
        }

        WorkspaceTextField {
            id: locationField
            width: parent.width
            label: "Location"
            palette: root.palette
        }
        WorkspaceTextField {
            id: descriptionField
            width: parent.width
            label: "Description"
            palette: root.palette
        }

        Row {
            width: parent.width
            spacing: root.em * 0.5
            WorkspaceActionButton {
                label: "Cancel"
                palette: root.palette
                primary: false
                onClicked: root.workspace.panelMode = root.workspace.selectedEvent ? "detail" : "agenda"
            }
            WorkspaceActionButton {
                label: root.workspace.editorAction === "move" ? "Move event" : "Save event"
                palette: root.palette
                primary: true
                onClicked: root.save()
            }
        }
    }

    MouseArea {
        anchors.fill: parent
        z: 4
        visible: root.calendarPickerOpen
        onClicked: root.calendarPickerOpen = false
    }

    Rectangle {
        x: Math.max(0, Math.min(root.calendarPickerAnchor.x, root.width - width))
        y: Math.max(0, Math.min(root.calendarPickerAnchor.y, root.height - height))
        width: calendarSelector.width
        height: root.calendarPickerHeight
        visible: root.calendarPickerOpen && root.workspace.calendars.length > 0
        z: 5
        radius: Config.barRounding * 0.55
        color: root.palette.menuSurfaceColor
        border.color: root.palette.menuAltSurfaceColor

        ListView {
            id: calendarList
            anchors.fill: parent
            anchors.margins: root.em * 0.35
            clip: true
            spacing: root.em * 0.15
            model: root.workspace.calendars
            delegate: Rectangle {
                required property var modelData
                width: ListView.view.width
                height: root.em * 2.35
                radius: Config.barRounding * 0.35
                color: modelData.id === root.calendarId ? root.palette.menuAltSurfaceColor : itemMouse.containsMouse ? root.palette.menuAltSurfaceColor : "transparent"

                Row {
                    anchors.fill: parent
                    anchors.leftMargin: root.em * 0.55
                    anchors.rightMargin: root.em * 0.45
                    spacing: root.em * 0.45
                    Rectangle {
                        width: root.em * 0.48
                        height: width
                        anchors.verticalCenter: parent.verticalCenter
                        radius: width / 2
                        color: Theme.palette[modelData.color] ?? root.palette.menuAccentColor
                    }
                    Text {
                        width: parent.width - root.em
                        height: parent.height
                        text: modelData.display_name
                        color: root.palette.menuTextColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeMedium * 0.78
                        elide: Text.ElideRight
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                MouseArea {
                    id: itemMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.selectCalendar(modelData.id)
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
}
