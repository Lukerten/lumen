import QtQuick
import Quickshell
import "app"
import "bar"
import "core"
import "notify"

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

    MenuIpc {}

    CalendarAppIpc {}

    Loader {
        active: Config.notificationsEnable
        sourceComponent: Component {
            NotificationDaemon {
                overrides: dockOverrides
            }
        }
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
