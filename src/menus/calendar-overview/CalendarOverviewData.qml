import QtQuick
import Quickshell.Io

QtObject {
    id: root

    required property bool opened
    property var events: []
    property string status: ""
    property bool loading: true

    property int generation: 0
    property bool inFlight: false
    property bool refreshQueued: false

    // A Process cannot be restarted without its old exit racing the new run,
    // so refreshes requested mid-flight are queued until the current one commits.
    function refresh() {
        if (inFlight) {
            refreshQueued = true;
            return;
        }
        const today = Qt.formatDate(new Date(), "yyyy-MM-dd");
        generation += 1;
        inFlight = true;
        loading = true;
        eventReader.requestGeneration = generation;
        eventReader.exec(["calendarctl", "list", "--from", today, "--to", today]);
    }

    function finish(requestGeneration, succeeded) {
        if (requestGeneration !== generation)
            return;
        inFlight = false;
        if (!succeeded) {
            status = "Calendar refresh failed";
        } else {
            try {
                events = JSON.parse(eventsOutput.text).events ?? [];
                status = "";
            } catch (error) {
                status = "Could not read calendar events";
            }
        }
        loading = false;
        if (!refreshQueued)
            return;
        refreshQueued = false;
        refresh();
    }

    onOpenedChanged: if (opened)
        Qt.callLater(refresh)

    readonly property Process eventReader: Process {
        property int requestGeneration: 0
        stdout: StdioCollector {
            id: eventsOutput
        }
        onExited: (code, processStatus) => root.finish(requestGeneration, code === 0 && processStatus === 0)
    }
}
