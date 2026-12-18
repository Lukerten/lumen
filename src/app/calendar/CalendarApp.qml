pragma Singleton

import QtQuick
import Quickshell
import "../../core"

QtObject {
    readonly property string command: "calendar"
    readonly property bool available: Config.serviceEnable("calendar")

    function isValidDate(date: string): bool {
        return date === "" || /^\d{4}-\d{2}-\d{2}$/.test(date);
    }

    function open(date: string): string {
        return launch(date, []);
    }

    function newEvent(date: string): string {
        return launch(date, ["--new"]);
    }

    function launch(date: string, extraArgs: var): string {
        if (!available) {
            console.warn("CalendarApp: calendar service disabled, not launching", command);
            return "calendar service disabled";
        }
        if (!isValidDate(date)) {
            console.warn("CalendarApp: invalid date", date);
            return "invalid date, expected yyyy-MM-dd or empty";
        }
        const dateArgs = date === "" ? [] : ["--date", date];
        Quickshell.execDetached([command, ...dateArgs, ...extraArgs]);
        return "launched";
    }
}
