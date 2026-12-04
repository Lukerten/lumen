pragma Singleton

import QtQuick
import Quickshell.Io

QtObject {
    id: root

    property int wakeCount: 0

    readonly property Process monitor: Process {
        running: true
        command: ["dbus-monitor", "--system", "type='signal',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'"]

        stdout: SplitParser {
            onRead: line => {
                if (line.trim() === "boolean false")
                    root.wakeCount += 1;
            }
        }
    }
}
