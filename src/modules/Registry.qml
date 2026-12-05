pragma Singleton

import QtQuick

QtObject {
    id: root

    readonly property Component clockComponent: Component {
        Clock {}
    }

    readonly property Component workspacesComponent: Component {
        Workspaces {}
    }

    readonly property Component trayComponent: Component {
        Tray {}
    }

    readonly property Component audioctlComponent: Component {
        Audioctl {}
    }

    readonly property Component micctlComponent: Component {
        Micctl {}
    }

    readonly property Component batteryctlComponent: Component {
        Batteryctl {}
    }

    readonly property Component networkComponent: Component {
        Network {}
    }

    readonly property Component bluetoothComponent: Component {
        Bluetooth {}
    }

    readonly property Component idleInhibitComponent: Component {
        IdleInhibitModule {}
    }

    readonly property Component notificationsComponent: Component {
        Notifications {}
    }

    readonly property Component playerctlComponent: Component {
        Playerctl {}
    }

    readonly property Component currentPlayerComponent: Component {
        CurrentPlayer {}
    }

    // Any layout name with this prefix is a custom block, configured under custom.<name>.
    readonly property string customPrefix: "custom-"

    function isCustom(name): bool {
        return name.startsWith(root.customPrefix);
    }

    readonly property var components: ({
            "clock": root.clockComponent,
            "workspaces": root.workspacesComponent,
            "tray": root.trayComponent,
            "audioctl": root.audioctlComponent,
            "micctl": root.micctlComponent,
            "batteryctl": root.batteryctlComponent,
            "network": root.networkComponent,
            "bluetooth": root.bluetoothComponent,
            "idle-inhibit": root.idleInhibitComponent,
            "notifications": root.notificationsComponent,
            "playerctl": root.playerctlComponent,
            "current-player": root.currentPlayerComponent
        })
}
