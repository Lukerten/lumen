import QtQuick
import Quickshell.Io
import ".."

Item {
    id: root

    IpcHandler {
        target: "calendar"

        function open(date: string): string {
            return CalendarApp.open(date);
        }

        function newEvent(date: string): string {
            return CalendarApp.newEvent(date);
        }
    }
}
