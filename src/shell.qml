import QtQuick
import Quickshell
import "bar"

ShellRoot {
    DockOverrides {
        id: dockOverrides
    }

    BarVisibility {
        id: barVisibility
    }

    BarIpc {
        overrides: dockOverrides
        visibility: barVisibility
    }

    Variants {
        model: Quickshell.screens

        Bar {
            required property var modelData

            screen: modelData
            monitorName: modelData.name
            overrides: dockOverrides
            visibilityState: barVisibility
        }
    }
}
