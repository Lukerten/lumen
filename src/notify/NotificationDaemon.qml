import QtQuick
import Quickshell
import Quickshell.Services.Notifications
import "../core"

Item {
    id: root

    visible: false
    width: 0
    height: 0

    required property var overrides
    property string lastMissingMonitorWarning: ""

    readonly property var targetScreen: resolveTargetScreen()
    readonly property bool targetBarDocked: targetScreen ? overrides.isDocked(targetScreen.name, Compositor.autoDocks(Compositor.monitorFor(targetScreen))) : true

    function resolveTargetScreen() {
        const screens = Quickshell.screens;
        const configuredName = Config.notificationsMonitor;

        if (configuredName.length > 0) {
            const configuredScreen = screens.find(screen => screen.name === configuredName);
            if (configuredScreen)
                return configuredScreen;
        }

        // Hyprland has no separately designated primary output; its currently
        // focused monitor is the live default output for notifications.
        const focusedName = Compositor.focusedMonitorName;
        return screens.find(screen => screen.name === focusedName) ?? screens[0] ?? null;
    }

    function warnIfConfiguredMonitorUnavailable() {
        const configuredName = Config.notificationsMonitor;
        const isAvailable = configuredName.length === 0 || Quickshell.screens.some(screen => screen.name === configuredName);

        if (isAvailable) {
            root.lastMissingMonitorWarning = "";
        } else if (root.lastMissingMonitorWarning !== configuredName) {
            console.warn("lumen: notification monitor '" + configuredName + "' is unavailable; using Hyprland's focused monitor");
            root.lastMissingMonitorWarning = configuredName;
        }
    }

    function makeRoom() {
        const notifications = server.trackedNotifications.values;
        if (notifications.length < Config.notificationsMaxVisible)
            return;

        const candidate = notifications.find(notification => notification.urgency !== NotificationUrgency.Critical) ?? notifications[0];
        candidate?.dismiss();
    }

    function dismissAll() {
        server.trackedNotifications.values.slice().forEach(notification => notification.dismiss());
    }

    Component.onCompleted: warnIfConfiguredMonitorUnavailable()

    Connections {
        target: Quickshell

        function onScreensChanged() {
            root.warnIfConfiguredMonitorUnavailable();
        }
    }

    NotificationServer {
        id: server

        actionsSupported: true

        onNotification: function (notification) {
            root.makeRoom();
            notification.tracked = true;
        }
    }

    PanelWindow {
        id: popupWindow

        screen: root.targetScreen
        visible: root.targetScreen !== null && server.trackedNotifications.values.length > 0
        focusable: false
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore

        readonly property bool onTop: Config.notificationsPosition.startsWith("top-")
        readonly property bool onLeft: Config.notificationsPosition.endsWith("left")
        readonly property int topCornerSideMargin: Math.max(0, Config.notificationsMargin - Config.barHeight)

        anchors {
            top: popupWindow.onTop
            bottom: !popupWindow.onTop
            left: popupWindow.onLeft
            right: !popupWindow.onLeft
        }

        margins {
            top: popupWindow.onTop ? Config.notificationsMargin + (root.targetBarDocked ? 0 : Config.barGap) : 0
            left: popupWindow.onLeft ? (popupWindow.onTop ? popupWindow.topCornerSideMargin : Config.notificationsMargin) : 0
            right: popupWindow.onLeft ? 0 : (popupWindow.onTop ? popupWindow.topCornerSideMargin : Config.notificationsMargin)
            bottom: popupWindow.onTop ? 0 : Config.notificationsMargin
        }

        implicitWidth: Config.notificationsWidth
        implicitHeight: stack.implicitHeight

        Column {
            id: stack

            width: parent.width
            spacing: Config.notificationsSpacing

            Repeater {
                model: server.trackedNotifications

                delegate: NotificationCard {
                    required property var modelData

                    width: stack.width
                    notification: modelData
                }
            }

            Rectangle {
                visible: server.trackedNotifications.values.length >= 2
                width: stack.width
                height: 42
                radius: Config.notificationsRounding
                color: Theme.notificationsBackground
                border.color: Qt.darker(Theme.notificationsColor, 1.7)

                Text {
                    anchors.centerIn: parent
                    text: "Dismiss all"
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium
                    font.weight: Font.DemiBold
                    color: Theme.notificationsColor
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.dismissAll()
                }
            }
        }
    }
}
