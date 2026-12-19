import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"

PanelWindow {
    id: root

    required property var runtime
    required property var overrides
    property string lastMissingMonitorWarning: ""

    readonly property var targetScreen: {
        const screens = Quickshell.screens;
        const configured = Config.notificationsMonitor;
        if (configured !== "") {
            const selected = screens.find(screen => screen.name === configured);
            if (selected)
                return selected;
        }
        const focused = Compositor.focusedMonitorName;
        return screens.find(screen => screen.name === focused) ?? screens[0] ?? null;
    }
    readonly property bool onTop: Config.notificationsPosition.startsWith("top-")
    readonly property bool onLeft: Config.notificationsPosition.endsWith("left")
    readonly property bool targetBarDocked: root.targetScreen ? root.overrides.isDocked(root.targetScreen.name, Compositor.autoDocks(Compositor.monitorFor(root.targetScreen))) : true
    readonly property int topCornerSideMargin: Math.max(0, Config.notificationsMargin - Config.barHeight)

    Component.onCompleted: warnIfConfiguredMonitorUnavailable()
    onTargetScreenChanged: warnIfConfiguredMonitorUnavailable()

    function warnIfConfiguredMonitorUnavailable() {
        const configured = Config.notificationsMonitor;
        const available = configured === "" || Quickshell.screens.some(screen => screen.name === configured);
        if (available) {
            root.lastMissingMonitorWarning = "";
        } else if (root.lastMissingMonitorWarning !== configured) {
            console.warn(`lumen: notification monitor "${configured}" is unavailable; using the focused monitor`);
            root.lastMissingMonitorWarning = configured;
        }
    }

    screen: root.targetScreen
    visible: root.targetScreen !== null && runtime.notifications.count > 0
    focusable: true
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand

    Connections {
        target: Quickshell

        function onScreensChanged() {
            root.warnIfConfiguredMonitorUnavailable();
        }
    }

    anchors {
        top: root.onTop
        bottom: !root.onTop
        left: root.onLeft
        right: !root.onLeft
    }

    margins {
        top: root.onTop ? Config.notificationsMargin + (root.targetBarDocked ? 0 : Config.barGap) : 0
        left: root.onLeft ? (root.onTop ? root.topCornerSideMargin : Config.notificationsMargin) : 0
        right: root.onLeft ? 0 : (root.onTop ? root.topCornerSideMargin : Config.notificationsMargin)
        bottom: root.onTop ? 0 : Config.notificationsMargin
    }

    implicitWidth: Config.notificationsWidth
    implicitHeight: stack.implicitHeight

    Column {
        id: stack

        width: parent.width
        spacing: Config.notificationsSpacing

        Repeater {
            model: root.runtime.notifications

            delegate: NotificationCard {
                required property int index
                required property int notificationId
                required property string snapshotJson

                width: stack.width
                visible: index < Config.notificationsMaxVisible
                notification: JSON.parse(snapshotJson)
                runtime: root.runtime
            }
        }
    }
}
