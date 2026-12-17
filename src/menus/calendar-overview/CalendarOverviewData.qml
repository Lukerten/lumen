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

    function refresh() {
        const today = Qt.formatDate(new Date(), "yyyy-MM-dd");
        loading = true;
        status = "";
        calendarReader.exec(["calendarctl", "calendars", "list"]);
        eventReader.exec(["calendarctl", "list", "--from", today, "--to", today]);
    }

    onOpenedChanged: if (opened)
        Qt.callLater(refresh)

    Process {
        id: calendarReader
        stdout: StdioCollector {
            id: calendarsOutput
        }
        onExited: (code, processStatus) => {
            if (code !== 0 || processStatus !== 0) {
                root.status = "Could not read calendars";
                return;
            }
            try {
                root.calendars = JSON.parse(calendarsOutput.text).calendars ?? [];
            } catch (error) {
                root.status = "Could not read calendars";
            }
        }
    }

    Process {
        id: eventReader
        stdout: StdioCollector {
            id: eventsOutput
        }
        onExited: (code, processStatus) => {
            root.loading = false;
            if (code !== 0 || processStatus !== 0) {
                root.status = "Calendar refresh failed";
                return;
            }
            try {
                root.events = JSON.parse(eventsOutput.text).events ?? [];
            } catch (error) {
                root.status = "Could not read calendar events";
            }
        }
    }
}
