import QtQuick
import Quickshell.Io

Item {
    id: root

    required property string firstDay
    required property bool opened
    property var days: ({})
    property string readStatus: ""
    property bool loading: true
    property bool loaded: false
    property string loadedFirstDay: ""
    property string requestFirstDay: ""
    property string syncStatus: ""
    readonly property bool syncing: sync.running
    property bool pending: false

    function refresh(force = false) {
        if (!force && loaded && loadedFirstDay === firstDay)
            return;
        loading = true;
        if (reader.running) {
            pending = true;
            return;
        }
        pending = false;
        requestFirstDay = firstDay;
        readStatus = "";
        reader.exec(["lumen-calendar", "agenda", "--date", firstDay]);
    }

    function syncNow() {
        if (!sync.running) {
            syncStatus = "";
            sync.running = true;
        }
    }

    Component.onCompleted: Qt.callLater(() => refresh(true))
    onOpenedChanged: if (opened)
        Qt.callLater(refresh)
    onFirstDayChanged: {
        if (opened)
            Qt.callLater(refresh);
    }

    Process {
        id: reader
        stdout: StdioCollector {
            id: output
        }
        onExited: (code, status) => {
            if (root.pending) {
                Qt.callLater(() => root.refresh(true));
                return;
            }
            root.loading = false;
            if (code !== 0 || status !== 0) {
                root.readStatus = "Calendar refresh failed";
                return;
            }
            const result = JSON.parse(output.text);
            root.days = result.days;
            root.loaded = true;
            root.loadedFirstDay = root.requestFirstDay;
            root.readStatus = "";
        }
    }

    Process {
        id: sync
        command: ["systemctl", "--user", "start", "vdirsyncer.service"]
        onExited: (code, status) => {
            const ok = code === 0 && status === 0;
            root.syncStatus = ok ? "" : "Sync failed";
            if (ok)
                root.refresh(true);
        }
    }
}
