import QtQuick
import Quickshell.Io
import ".."

Item {
    id: root

    required property bool opened
    property var events: []
    property var calendars: []
    property string status: ""
    property bool loading: true

    CalendarEventQuery {
        id: eventQuery
        events: root.events
        calendars: root.calendars
    }

    function eventsOnDate(dateKey) {
        return eventQuery.eventsOnDate(dateKey);
    }

    property int generation: 0
    property var pendingResult: null
    property bool refreshQueued: false

    // A Process cannot be restarted without its old exit racing the new run,
    // so refreshes requested mid-flight are queued until the current one commits.
    function refresh() {
        if (pendingResult) {
            refreshQueued = true;
            return;
        }
        const today = Qt.formatDate(new Date(), "yyyy-MM-dd");
        generation += 1;
        pendingResult = {
            generation: generation,
            remaining: 2,
            calendars: null,
            events: null,
            status: ""
        };
        loading = true;
        calendarReader.requestGeneration = generation;
        eventReader.requestGeneration = generation;
        calendarReader.exec(["calendarctl", "calendars", "list"]);
        eventReader.exec(["calendarctl", "list", "--from", today, "--to", today]);
    }

    function parseList(text, key) {
        return JSON.parse(text)[key] ?? [];
    }

    function readerFinished(requestGeneration, apply) {
        const result = pendingResult;
        if (!result || result.generation !== requestGeneration)
            return;
        apply(result);
        result.remaining -= 1;
        if (result.remaining > 0)
            return;
        commit(result);
    }

    function commit(result) {
        pendingResult = null;
        if (result.calendars !== null)
            calendars = result.calendars;
        if (result.events !== null)
            events = result.events;
        status = result.status;
        loading = false;
        if (!refreshQueued)
            return;
        refreshQueued = false;
        refresh();
    }

    function readCalendars(result, succeeded) {
        try {
            if (!succeeded)
                throw new Error("calendarctl failed");
            result.calendars = parseList(calendarsOutput.text, "calendars");
        } catch (error) {
            result.status = result.status || "Could not read calendars";
        }
    }

    function readEvents(result, succeeded) {
        if (!succeeded) {
            result.status = "Calendar refresh failed";
            return;
        }
        try {
            result.events = parseList(eventsOutput.text, "events");
        } catch (error) {
            result.status = "Could not read calendar events";
        }
    }

    onOpenedChanged: if (opened)
        Qt.callLater(refresh)

    Process {
        id: calendarReader
        property int requestGeneration: 0
        stdout: StdioCollector {
            id: calendarsOutput
        }
        onExited: (code, processStatus) => root.readerFinished(requestGeneration, result => root.readCalendars(result, code === 0 && processStatus === 0))
    }

    Process {
        id: eventReader
        property int requestGeneration: 0
        stdout: StdioCollector {
            id: eventsOutput
        }
        onExited: (code, processStatus) => root.readerFinished(requestGeneration, result => root.readEvents(result, code === 0 && processStatus === 0))
    }
}
