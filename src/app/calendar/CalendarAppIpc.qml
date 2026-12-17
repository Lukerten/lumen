import QtQuick
import Quickshell.Io
import ".."

Item {
    id: root

    function statusOf(date: string, launched: bool): string {
        if (launched)
            return "launched";
        if (!CalendarApp.available)
            return "calendar service disabled";
        return "invalid date, expected yyyy-MM-dd or empty";
    }

    IpcHandler {
        target: "calendar"

        function open(date: string): string {
            return root.statusOf(date, CalendarApp.open(date));
        }

        function newEvent(date: string): string {
            return root.statusOf(date, CalendarApp.newEvent(date));
        }
    }
}
