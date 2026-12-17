pragma ComponentBehavior: Bound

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
    property string validationError: ""
    readonly property var scopeOptions: [
        {
            value: "all",
            label: "All events"
        },
        {
            value: "upcoming",
            label: "This & future"
        },
        {
            value: "instance",
            label: "This only"
        }
    ]
    readonly property real calendarPickerHeight: Math.min(root.workspace.calendars.length * root.em * 2.6 + root.em, Math.max(root.em * 3, root.height * 0.65))
    readonly property point calendarPickerAnchor: calendarSelector.mapToItem(root, 0, calendarSelector.height + root.em * 0.25)
    property int durationMinutes: 60
    readonly property bool timesInvalid: !root.allDay && !root.crossesDays && startField.value !== "" && endField.value !== "" && endField.value <= startField.value

    readonly property string durationHint: {
        if (root.allDay || root.crossesDays || !startField.value || !endField.value)
            return "";
        const minutes = root.minutesOf(endField.value) - root.minutesOf(startField.value);
        if (!isFinite(minutes) || minutes <= 0)
            return "";
        const hours = Math.floor(minutes / 60);
        const rest = minutes % 60;
        if (hours && rest)
            return hours + " h " + rest + " m";
        if (hours === 1)
            return "1 hour";
        if (hours > 1)
            return hours + " hours";
        return rest + " min";
    }

    function minutesOf(value) {
        return parseInt(value.slice(0, 2), 10) * 60 + parseInt(value.slice(3, 5), 10);
    }

    function timeOf(minutes) {
        const clamped = Math.max(0, Math.min(23 * 60 + 59, minutes));
        return String(Math.floor(clamped / 60)).padStart(2, "0") + ":" + String(clamped % 60).padStart(2, "0");
    }

    function followStart() {
        if (!startField.value || root.crossesDays)
            return;
        endField.setValue(root.timeOf(root.minutesOf(startField.value) + root.durationMinutes));
    }

    function rememberDuration() {
        if (!startField.value || !endField.value || root.crossesDays)
            return;
        const minutes = root.minutesOf(endField.value) - root.minutesOf(startField.value);
        if (minutes > 0)
            root.durationMinutes = minutes;
    }

    function initialize() {
        const event = root.workspace.selectedEvent;
        const startDate = event ? event.local_start.slice(0, 10) : root.workspace.selectedKey;
        titleField.text = event ? event.title : "";
        dateField.setValue(startDate);
        startField.setValue(event && !event.all_day ? event.local_start.slice(11, 16) : "09:00");
        endField.setValue(event && !event.all_day ? event.local_end.slice(11, 16) : "10:00");
        endDateField.setValue(event ? event.local_end.slice(0, 10) : startDate);
        root.durationMinutes = 60;
        root.rememberDuration();
        descriptionField.text = event ? root.workspace.eventDetails?.description ?? "" : "";
        locationField.text = event ? root.workspace.eventDetails?.location ?? "" : "";
        root.allDay = event ? event.all_day : false;
        root.crossesDays = event ? event.local_end.slice(0, 10) !== event.local_start.slice(0, 10) : false;
        root.calendarId = event ? event.calendar_id : (root.workspace.calendars[0]?.id ?? "");
        root.scope = "all";
        root.validationError = "";
        root.calendarPickerOpen = false;
    }

    function selectCalendar(id) {
        root.calendarId = id;
        root.calendarPickerOpen = false;
    }

    function validationProblem() {
        const event = root.workspace.selectedEvent;
        const spansDates = root.allDay || root.crossesDays;
        if (!titleField.text.trim())
            return "Add a title";
        if (!root.calendarId)
            return "Choose a calendar";
        if (!dateField.value)
            return "Enter a valid date, for example 12.02.2026";
        if (!root.allDay && (!startField.value || !endField.value))
            return "Enter start and end times, for example 09:30";
        if (root.timesInvalid)
            return "The end time must be after the start time";
        if (root.crossesDays && !root.allDay && !endDateField.value)
            return "Enter a valid end date";
        if (spansDates && endDateField.value && endDateField.value < dateField.value)
            return "The end date is before the start date";
        if (event && event.recurring && root.calendarId !== event.calendar_id && root.scope !== "all")
            return "A recurring series changes calendars only as a whole — set Applies to: All events";
        return "";
    }

    function eventRange() {
        const date = dateField.value;
        if (root.allDay) {
            const nextDay = Qt.formatDate(new Date(new Date(date + "T12:00:00").getTime() + 86400000), "yyyy-MM-dd");
            return {
                start: date,
                end: endDateField.value > date ? endDateField.value : nextDay
            };
        }
        const endDate = root.crossesDays ? endDateField.value : date;
        return {
            start: date + "T" + startField.value,
            end: endDate + "T" + endField.value
        };
    }

    function save() {
        root.validationError = root.validationProblem();
        if (root.validationError)
            return;
        const event = root.workspace.selectedEvent;
        const range = root.eventRange();
        const values = {
            title: titleField.text.trim(),
            calendarId: root.calendarId,
            allDay: root.allDay,
            start: range.start,
            end: range.end,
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

    Flickable {
        id: formScroll
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: formColumn.height + root.em * 0.4
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: formColumn
            width: formScroll.width
            spacing: root.em * 0.8

            Item {
                width: parent.width
                height: backLink.implicitHeight

                Text {
                    id: backLink
                    text: "‹  " + (root.workspace.selectedEvent ? "Event details" : "Agenda")
                    color: root.palette.menuAccentColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium * 0.78

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.workspace.panelMode = root.workspace.selectedEvent ? "detail" : "agenda"
                    }
                }
            }

            Text {
                width: parent.width
                text: root.workspace.editorAction === "new" ? "New event" : root.workspace.editorAction === "move" ? "Move event" : "Edit event"
                color: root.palette.menuTextColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeLarge
                font.weight: Font.DemiBold
            }

            Item {
                width: parent.width
                height: root.em * 2.7

                TextInput {
                    id: titleField
                    activeFocusOnTab: true
                    anchors.fill: parent
                    anchors.bottomMargin: root.em * 0.5
                    color: root.palette.menuTextColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeLarge * 0.85
                    font.weight: Font.DemiBold
                    verticalAlignment: TextInput.AlignVCenter
                    selectByMouse: true
                }

                Text {
                    anchors.fill: titleField
                    visible: titleField.text === ""
                    text: "Add title"
                    color: root.palette.menuAltColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeLarge * 0.85
                    font.weight: Font.DemiBold
                    verticalAlignment: Text.AlignVCenter
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 1
                    color: titleField.activeFocus ? root.palette.menuAccentColor : Qt.alpha(root.palette.menuAltColor, 0.25)
                    Behavior on color {
                        ColorAnimation {
                            duration: 140
                        }
                    }
                }
            }

            Rectangle {
                id: calendarSelector
                width: parent.width
                height: root.em * 2.5
                radius: Config.barRounding * 0.5
                color: root.calendarPickerOpen ? root.palette.menuAltSurfaceColor : Qt.alpha(root.palette.menuAltSurfaceColor, 0.72)
                border.color: root.calendarPickerOpen ? root.palette.menuAccentColor : root.palette.menuAltSurfaceColor

                Row {
                    anchors.fill: parent
                    anchors.leftMargin: root.em * 0.6
                    anchors.rightMargin: root.em * 0.6
                    spacing: root.em * 0.45

                    Rectangle {
                        id: calendarDot
                        width: root.em * 0.5
                        height: width
                        radius: width / 2
                        anchors.verticalCenter: parent.verticalCenter
                        color: Theme.palette[root.workspace.calendarFor(root.calendarId)?.color ?? ""] ?? root.palette.menuAccentColor
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - calendarDot.width - disclosure.implicitWidth - root.em * 0.9
                        text: root.calendarId ? (root.workspace.calendarFor(root.calendarId)?.display_name ?? root.calendarId) : "Select calendar"
                        color: root.palette.menuTextColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeMedium * 0.78
                        elide: Text.ElideRight
                    }

                    Text {
                        id: disclosure
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.calendarPickerOpen ? "⌃" : "⌄"
                        color: root.palette.menuAltColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeMedium
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.calendarPickerOpen = !root.calendarPickerOpen
                }
            }

            Item {
                width: parent.width
                height: root.em * 2.1

                Text {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    text: "All day"
                    color: root.palette.menuTextColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium * 0.78
                }

                Rectangle {
                    id: allDayTrack
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: root.em * 2.3
                    height: root.em * 1.25
                    radius: height / 2
                    color: root.allDay ? root.palette.menuAccentColor : Qt.alpha(root.palette.menuAltColor, 0.3)
                    Behavior on color {
                        ColorAnimation {
                            duration: 150
                        }
                    }

                    Rectangle {
                        width: root.em
                        height: width
                        radius: width / 2
                        anchors.verticalCenter: parent.verticalCenter
                        x: root.allDay ? parent.width - width - root.em * 0.125 : root.em * 0.125
                        color: root.allDay ? Theme.palette.base00 : root.palette.menuSurfaceColor
                        Behavior on x {
                            NumberAnimation {
                                duration: 150
                                easing.type: Easing.OutCubic
                            }
                        }
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.allDay = !root.allDay
                }
            }

            WorkspaceSegmentedField {
                id: dateField
                width: parent.width
                kind: "date"
                label: root.allDay ? "Starts on" : "Date"
                palette: root.palette
                onEdited: {
                    if (dateField.value && endDateField.value && endDateField.value < dateField.value)
                        endDateField.setValue(dateField.value);
                }
            }

            Row {
                width: parent.width
                visible: !root.allDay
                spacing: root.em * 0.5

                WorkspaceSegmentedField {
                    id: startField
                    width: (parent.width - root.em * 0.5) / 2
                    kind: "time"
                    label: "Starts"
                    palette: root.palette
                    onEdited: root.followStart()
                }

                WorkspaceSegmentedField {
                    id: endField
                    width: (parent.width - root.em * 0.5) / 2
                    kind: "time"
                    label: "Ends"
                    palette: root.palette
                    onEdited: root.rememberDuration()
                }
            }

            Rectangle {
                visible: !root.allDay
                width: chipLabel.implicitWidth + root.em * 1.2
                height: root.em * 1.9
                radius: Config.barRounding * 0.45
                color: root.crossesDays ? Qt.alpha(root.palette.menuAccentColor, 0.16) : "transparent"
                border.color: root.crossesDays ? root.palette.menuAccentColor : root.palette.menuAltSurfaceColor

                Text {
                    id: chipLabel
                    anchors.centerIn: parent
                    text: root.crossesDays ? "Multi-day" : "+ Multi-day"
                    color: root.crossesDays ? root.palette.menuAccentColor : root.palette.menuAltColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium * 0.72
                    font.weight: root.crossesDays ? Font.DemiBold : Font.Normal
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.crossesDays = !root.crossesDays;
                        endDateField.setValue(dateField.value);
                    }
                }
            }

            WorkspaceSegmentedField {
                id: endDateField
                width: parent.width
                kind: "date"
                visible: root.allDay || root.crossesDays
                label: root.allDay ? "Ends on (exclusive)" : "Ends on"
                palette: root.palette
            }

            Text {
                width: parent.width
                visible: !root.allDay && (root.timesInvalid || root.durationHint !== "")
                text: root.timesInvalid ? "The end time is before the start time" : root.durationHint
                color: root.timesInvalid ? Theme.palette.base08 : root.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.72
            }

            Column {
                width: parent.width
                visible: root.workspace.selectedEvent?.recurring ?? false
                spacing: root.em * 0.25

                Text {
                    text: "Applies to"
                    color: root.palette.menuAltColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium * 0.78
                }

                Row {
                    width: parent.width
                    spacing: root.em * 0.3

                    Repeater {
                        model: root.scopeOptions
                        delegate: Rectangle {
                            id: scopeSegment
                            required property var modelData
                            readonly property bool active: root.scope === scopeSegment.modelData.value
                            width: (parent.width - root.em * 0.6) / 3
                            height: root.em * 2.1
                            radius: Config.barRounding * 0.45
                            color: scopeSegment.active ? Qt.alpha(root.palette.menuAccentColor, 0.16) : "transparent"
                            border.color: scopeSegment.active ? root.palette.menuAccentColor : root.palette.menuAltSurfaceColor

                            Text {
                                anchors.centerIn: parent
                                text: scopeSegment.modelData.label
                                color: scopeSegment.active ? root.palette.menuAccentColor : root.palette.menuAltColor
                                font.family: Config.fontFamily
                                font.pixelSize: Config.fontSizeMedium * 0.72
                                font.weight: scopeSegment.active ? Font.DemiBold : Font.Normal
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.scope = scopeSegment.modelData.value
                            }
                        }
                    }
                }
            }

            WorkspaceTextField {
                id: locationField
                width: parent.width
                label: "Location"
                palette: root.palette
            }

            Column {
                width: parent.width
                spacing: root.em * 0.25

                Text {
                    text: "Description"
                    color: root.palette.menuAltColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium * 0.78
                }

                Rectangle {
                    width: parent.width
                    height: root.em * 5
                    radius: Config.barRounding * 0.5
                    color: root.palette.menuSurfaceColor
                    border.color: descriptionField.activeFocus ? root.palette.menuAccentColor : root.palette.menuAltSurfaceColor

                    TextEdit {
                        id: descriptionField
                        activeFocusOnTab: true
                        anchors.fill: parent
                        anchors.margins: root.em * 0.6
                        color: root.palette.menuTextColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeMedium * 0.78
                        wrapMode: TextEdit.Wrap
                        textFormat: TextEdit.PlainText
                        selectByMouse: true
                    }
                }
            }

            Text {
                width: parent.width
                visible: root.validationError !== ""
                text: root.validationError
                color: Theme.palette.base08
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.78
                wrapMode: Text.Wrap
            }

            Row {
                width: parent.width
                spacing: root.em * 0.5

                WorkspaceActionButton {
                    id: cancelButton
                    label: "Cancel"
                    palette: root.palette
                    primary: false
                    onClicked: {
                        root.calendarPickerOpen = false;
                        root.workspace.panelMode = root.workspace.selectedEvent ? "detail" : "agenda";
                    }
                }

                WorkspaceActionButton {
                    width: parent.width - cancelButton.width - root.em * 0.5
                    label: root.workspace.editorAction === "move" ? "Move event" : "Save event"
                    palette: root.palette
                    primary: true
                    onClicked: root.save()
                }
            }

            Item {
                width: 1
                height: root.em * 0.3
            }
        }
    }

    VerticalScrollFades {
        anchors.fill: parent
        z: 3
        flickable: formScroll
        fadeColor: root.palette.menuSurfaceColor
        fadeHeight: root.em * 1.1
    }

    MouseArea {
        anchors.fill: parent
        z: 4
        visible: root.calendarPickerOpen
        onClicked: root.calendarPickerOpen = false
    }

    WorkspaceCalendarPicker {
        x: Math.max(0, Math.min(root.calendarPickerAnchor.x, root.width - width))
        y: Math.max(0, Math.min(root.calendarPickerAnchor.y, root.height - height))
        width: calendarSelector.width
        height: root.calendarPickerHeight
        visible: root.calendarPickerOpen && root.workspace.calendars.length > 0
        z: 5
        palette: root.palette
        calendars: root.workspace.calendars
        selectedId: root.calendarId
        onPicked: calendarId => root.selectCalendar(calendarId)
    }
}
