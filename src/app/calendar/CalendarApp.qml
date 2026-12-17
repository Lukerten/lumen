pragma Singleton

import QtQuick
import Quickshell
import "../../core"

QtObject {
    readonly property string command: "lumen-calendar"
    readonly property bool available: Config.serviceEnable("calendar")

    function isValidDate(date: string): bool {
        return date === "" || /^\d{4}-\d{2}-\d{2}$/.test(date);
    }

    function open(date: string): bool {
        return launch(date, []);
    }

    function newEvent(date: string): bool {
        return launch(date, ["--new"]);
    }

    function launch(date: string, extraArgs: var): bool {
        if (!available) {
            console.warn("CalendarApp: calendar service disabled, not launching", command);
            return false;
        }
        if (!isValidDate(date)) {
            console.warn("CalendarApp: invalid date", date);
            return false;
        }
        const dateArgs = date === "" ? [] : ["--date", date];
        Quickshell.execDetached([command, ...dateArgs, ...extraArgs]);
        return true;
    }
}
