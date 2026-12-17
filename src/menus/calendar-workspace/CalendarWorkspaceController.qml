import QtQuick
import Quickshell.Io
import ".."

Item {
    id: root

    required property bool opened
    property date selectedDate: new Date()
    property date currentMonth: new Date(new Date().getFullYear(), new Date().getMonth(), 1)
    property string viewMode: "month"
    property string panelMode: "agenda"
    property string editorAction: "new"
    property var calendars: []
    property var events: []
    property var selectedEvent: null
    property var eventDetails: null
    property string status: ""
    property bool loading: false
    property var writeQueue: []
    property bool eventsPending: false
    property bool preserveDateOnOpen: false
    property string draggingCalendarId: ""
    property int calendarDropIndex: -1

    CalendarEventQuery {
        id: eventQuery
        events: root.events
        calendars: root.calendars
    }

    readonly property var monthNames: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
    readonly property string selectedKey: Qt.formatDate(root.selectedDate, "yyyy-MM-dd")
    readonly property int firstOffset: ((root.viewMode === "month" ? root.currentMonth : root.selectedDate).getDay() + 6) % 7
    readonly property date firstGridDate: root.viewMode === "month" ? new Date(root.currentMonth.getFullYear(), root.currentMonth.getMonth(), 1 - root.firstOffset) : new Date(root.selectedDate.getFullYear(), root.selectedDate.getMonth(), root.selectedDate.getDate() - root.firstOffset)
    readonly property int calendarRows: root.viewMode === "month" ? 6 : 1
    readonly property int calendarCellCount: root.calendarRows * 7
    readonly property string fromDate: Qt.formatDate(root.firstGridDate, "yyyy-MM-dd")
    readonly property string toDate: Qt.formatDate(new Date(root.firstGridDate.getFullYear(), root.firstGridDate.getMonth(), root.firstGridDate.getDate() + root.calendarCellCount - 1), "yyyy-MM-dd")
    readonly property var selectedEvents: root.eventsForDate(root.selectedKey)

    function eventsForDate(key) {
        return eventQuery.eventsOnDate(key);
    }

    function allDayEventsOverlappingRange(startKey, endKey) {
        return eventQuery.allDayEventsOverlappingRange(startKey, endKey);
    }

    function calendarFor(id) {
        return root.calendars.find(calendar => calendar.id === id) ?? null;
    }

    function colorFor(event) {
        const calendar = root.calendarFor(event.calendar_id);
        const fallback = ["base08", "base09", "base0A", "base0B", "base0C", "base0D", "base0E", "base0F"];
        const index = root.calendars.findIndex(item => item.id === event.calendar_id);
        return calendar?.color || fallback[Math.max(0, index) % fallback.length];
    }

    function reorderCalendar(fromIndex, toIndex) {
        if (fromIndex < 0 || toIndex < 0 || fromIndex >= root.calendars.length || toIndex >= root.calendars.length || fromIndex === toIndex)
            return;
        const ordered = root.calendars.slice();
        const moved = ordered.splice(fromIndex, 1)[0];
        ordered.splice(toIndex, 0, moved);
        root.calendars = ordered;
        root.enqueue(["calendarctl", "calendars", "reorder", ...ordered.map(calendar => calendar.id)]);
    }

    function beginCalendarReorder(calendarId) {
        root.draggingCalendarId = calendarId;
        root.calendarDropIndex = root.calendars.findIndex(calendar => calendar.id === calendarId);
    }

    function previewCalendarDrop(index) {
        if (root.draggingCalendarId && index >= 0)
            root.calendarDropIndex = Math.min(index, root.calendars.length - 1);
    }

    function finishCalendarReorder() {
        const fromIndex = root.calendars.findIndex(calendar => calendar.id === root.draggingCalendarId);
        const toIndex = root.calendarDropIndex;
        root.draggingCalendarId = "";
        root.calendarDropIndex = -1;
        root.reorderCalendar(fromIndex, toIndex);
    }

    function cancelCalendarReorder() {
        root.draggingCalendarId = "";
        root.calendarDropIndex = -1;
    }

    function setCalendarColor(calendar, color) {
        root.calendars = root.calendars.map(item => item.id === calendar.id ? Object.assign({}, item, {
                color: color
            }) : item);
        root.enqueue(["calendarctl", "calendars", "set", "--calendar", calendar.id, "--color", color]);
    }

    function durationLabel(event) {
        if (event.all_day)
            return "All day";
        const minutes = Math.max(0, Math.round((new Date(event.local_end) - new Date(event.local_start)) / 60000));
        if (minutes >= 60 && minutes % 60 === 0)
            return (minutes / 60) + (minutes === 60 ? " hour" : " hours");
        return minutes + " minutes";
    }

    function selectDate(date) {
        root.selectedDate = new Date(date.getFullYear(), date.getMonth(), date.getDate(), 12);
        root.currentMonth = new Date(date.getFullYear(), date.getMonth(), 1);
        root.selectedEvent = null;
        root.eventDetails = null;
        root.panelMode = "agenda";
    }

    function goToToday() {
        const now = new Date();
        root.selectedDate = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 12);
        root.currentMonth = new Date(now.getFullYear(), now.getMonth(), 1);
        root.panelMode = "agenda";
        root.selectedEvent = null;
        root.eventDetails = null;
    }

    function navigatePeriod(delta) {
        if (root.viewMode === "week") {
            const date = new Date(root.selectedDate);
            date.setDate(date.getDate() + delta * 7);
            root.selectDate(date);
            return;
        }
        const month = new Date(root.currentMonth.getFullYear(), root.currentMonth.getMonth() + delta, 1);
        root.currentMonth = month;
        if (root.selectedDate.getMonth() !== month.getMonth() || root.selectedDate.getFullYear() !== month.getFullYear())
            root.selectDate(month);
    }

    function selectEvent(event) {
        root.selectDate(new Date(event.local_start.slice(0, 10) + "T12:00:00"));
        root.selectedEvent = event;
        root.panelMode = "detail";
        detailsProcess.exec(["calendarctl", "show", event.calendar_id, event.uid]);
    }

    function openEditor(action) {
        if (action === "new") {
            root.selectedEvent = null;
            root.eventDetails = null;
        }
        root.editorAction = action;
        root.panelMode = "edit";
    }

    function toggleCalendar(calendar) {
        root.enqueue(["calendarctl", "calendars", "set", "--calendar", calendar.id, calendar.visible ? "--hidden" : "--visible"]);
    }

    function createEvent(values) {
        const uid = Date.now().toString(16) + "-" + Math.random().toString(16).slice(2) + "@lumen";
        let command = ["calendarctl", "add", values.calendarId, "--uid", uid, "--title", values.title, "--start", values.start, "--end", values.end];
        if (values.allDay)
            command.push("--all-day");
        if (values.description)
            command.push("--description", values.description);
        if (values.location)
            command.push("--location", values.location);
        root.enqueue(command);
    }

    function editEvent(event, values, scope) {
        if (event.recurring && values.calendarId !== event.calendar_id && scope !== "all") {
            root.status = "A recurring series must be moved as a whole to another calendar";
            return;
        }
        const options = root.recurrenceOptions(event, scope);
        const edit = ["calendarctl", "edit", event.calendar_id, event.uid];
        if (values.title !== event.title)
            edit.push("--title", values.title);
        if (values.description !== (root.eventDetails?.description ?? ""))
            edit.push(values.description ? "--description" : "--clear-description", ...(values.description ? [values.description] : []));
        if (values.location !== (root.eventDetails?.location ?? ""))
            edit.push(values.location ? "--location" : "--clear-location", ...(values.location ? [values.location] : []));
        const editChanged = edit.length > 4;
        edit.push(...options);

        const move = ["calendarctl", "move", event.calendar_id, event.uid, "--target-calendar", values.calendarId, "--start", values.start, "--end", values.end, ...options];
        const commands = [];
        if (editChanged)
            commands.push(edit);
        if (values.start !== event.local_start || values.end !== event.local_end || values.calendarId !== event.calendar_id)
            commands.push(move);
        if (commands.length)
            root.enqueue(commands);
    }

    function moveEvent(event, targetCalendarId, start, end, scope) {
        if (event.recurring && targetCalendarId !== event.calendar_id && scope !== "all") {
            root.status = "A recurring series must be moved as a whole to another calendar";
            return;
        }
        root.enqueue(["calendarctl", "move", event.calendar_id, event.uid, "--target-calendar", targetCalendarId, "--start", start, "--end", end, ...root.recurrenceOptions(event, scope)]);
    }

    function deleteEvent(event, scope) {
        root.enqueue(["calendarctl", "delete", event.calendar_id, event.uid, "--yes", ...root.recurrenceOptions(event, scope)]);
    }

    function recurrenceOptions(event, scope) {
        if (!event.recurring)
            return [];
        const options = ["--scope", scope];
        if (scope !== "all" && event.recurrence_id)
            options.push("--recurrence-id", event.recurrence_id);
        return options;
    }

    function enqueue(commands) {
        const nextQueue = root.writeQueue.slice();
        if (Array.isArray(commands[0]))
            commands.forEach(command => nextQueue.push(command));
        else
            nextQueue.push(commands);
        root.writeQueue = nextQueue;
        if (!writer.running)
            root.runNextWrite();
    }

    function runNextWrite() {
        if (!root.writeQueue.length) {
            if (root.selectedEvent) {
                root.selectedEvent = null;
                root.eventDetails = null;
                root.panelMode = "agenda";
            }
            root.refresh();
            return;
        }
        const queue = root.writeQueue.slice();
        const command = queue.shift();
        root.writeQueue = queue;
        writer.exec(command);
    }

    function refresh() {
        root.status = "";
        if (!calendarProcess.running)
            calendarProcess.exec(["calendarctl", "calendars", "list"]);
        root.refreshEvents();
    }

    function refreshEvents() {
        if (!root.opened)
            return;
        if (eventProcess.running) {
            root.eventsPending = true;
            return;
        }
        root.eventsPending = false;
        root.loading = true;
        eventProcess.exec(["calendarctl", "list", "--from", root.fromDate, "--to", root.toDate]);
    }

    onOpenedChanged: if (opened) {
        if (!root.preserveDateOnOpen)
            root.goToToday();
        root.preserveDateOnOpen = false;
        Qt.callLater(root.refresh);
    }
    onFromDateChanged: if (root.opened)
        Qt.callLater(root.refresh)
    onToDateChanged: if (root.opened)
        Qt.callLater(root.refresh)

    Process {
        id: calendarProcess
        stdout: StdioCollector {
            id: calendarOutput
        }
        onExited: (code, processStatus) => {
            if (code !== 0 || processStatus !== 0) {
                root.status = "Could not load calendars";
                return;
            }
            try {
                root.calendars = JSON.parse(calendarOutput.text).calendars ?? [];
            } catch (error) {
                root.status = "Could not read calendars";
            }
        }
    }

    Process {
        id: eventProcess
        stdout: StdioCollector {
            id: eventOutput
        }
        onExited: (code, processStatus) => {
            if (root.eventsPending) {
                Qt.callLater(root.refreshEvents);
                return;
            }
            root.loading = false;
            if (code !== 0 || processStatus !== 0) {
                root.status = "Could not load events";
                return;
            }
            try {
                root.events = JSON.parse(eventOutput.text).events ?? [];
            } catch (error) {
                root.status = "Could not read events";
            }
        }
    }

    Process {
        id: detailsProcess
        stdout: StdioCollector {
            id: detailsOutput
        }
        onExited: (code, processStatus) => {
            if (code !== 0 || processStatus !== 0 || !root.selectedEvent)
                return;
            try {
                root.eventDetails = JSON.parse(detailsOutput.text);
            } catch (error) {
                root.eventDetails = null;
                root.status = "Could not read event details";
            }
        }
    }

    Process {
        id: writer
        onExited: (code, processStatus) => {
            if (code !== 0 || processStatus !== 0) {
                root.writeQueue = [];
                root.refresh();
                root.status = "Calendar change failed";
                return;
            }
            Qt.callLater(root.runNextWrite);
        }
    }
}
