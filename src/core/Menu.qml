import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland

PanelWindow {
    id: root

    default property alias content: contentItem.data

    required property string menuName
    property string screenName: Compositor.focusedMonitorName
    property bool opened: false
    property real contentPadding: 18
    property real contentRightPadding: contentPadding
    property real emptyWidth: 360
    property real emptyHeight: 240
    property real screenInset: 24
    property int openingDuration: Motion.duration
    property real openingScale: 0.94
    property bool entering: false
    property bool centered: false

    readonly property var barWindow: MenuPlacement.barForScreen(root.screenName)
    readonly property Item anchorItem: root.barWindow?.menuAnchorItem ?? null
    readonly property bool barDocked: root.barWindow?.docked ?? true
    readonly property string menuColorSlot: Config.menuOption(root.menuName, "color")
    readonly property string menuColorAccentSlot: Config.menuOption(root.menuName, "color-accent")
    readonly property string menuColorAltSlot: Config.menuOption(root.menuName, "color-alt")
    readonly property string menuBackgroundSlot: Config.menuOption(root.menuName, "background")
    readonly property string menuBackgroundAccentSlot: Config.menuOption(root.menuName, "background-accent")
    readonly property string menuBackgroundAltSlot: Config.menuOption(root.menuName, "background-alt")
    readonly property color menuTextColor: Theme.palette[root.menuColorSlot]
    readonly property color menuAccentColor: Theme.palette[root.menuColorAccentSlot]
    readonly property color menuAltColor: Theme.palette[root.menuColorAltSlot]
    readonly property color menuSurfaceColor: Theme.palette[root.menuBackgroundSlot]
    readonly property color menuAccentSurfaceColor: Theme.palette[root.menuBackgroundAccentSlot]
    readonly property color menuAltSurfaceColor: Theme.palette[root.menuBackgroundAltSlot]
    readonly property real availableWidth: Math.max(1, (root.barWindow?.screen?.width ?? root.screen?.width ?? 0) - root.screenInset * 2)
    readonly property real availableHeight: Math.max(1, (root.barWindow?.screen?.height ?? root.screen?.height ?? 0) - root.screenInset * 2)
    readonly property real requestedWidth: contentItem.children.length > 0 ? contentItem.children[0].implicitWidth + root.contentPadding + root.contentRightPadding : root.emptyWidth
    readonly property real requestedHeight: contentItem.children.length > 0 ? contentItem.children[0].implicitHeight + root.contentPadding * 2 : root.emptyHeight

    implicitWidth: Math.min(root.requestedWidth, root.availableWidth)
    implicitHeight: Math.min(root.requestedHeight, root.availableHeight)
    screen: root.barWindow?.screen ?? null
    visible: root.opened
    focusable: true
    aboveWindows: true
    exclusiveZone: 0
    WlrLayershell.namespace: "lumen-menu"
    color: "transparent"

    anchors {
        top: true
        left: true
    }

    margins {
        top: root.centered && root.screen ? Math.max(root.screenInset, (root.screen.height - root.height) / 2) : root.anchorItem?.y ?? 0
        left: root.barWindow ? Math.max(root.screenInset, (root.barWindow.screen.width - root.width) / 2) : 0
    }

    function open() {
        if (root.barWindow === null)
            return;
        PopupCoordinator.claim(root);
        root.opened = true;
        root.entering = true;
    }

    function close() {
        root.opened = false;
        root.entering = false;
        PopupCoordinator.release(root);
    }

    function toggle() {
        if (root.opened)
            root.close();
        else
            root.open();
    }

    function updateRegistration() {
        if (registeredMenuName !== "")
            MenuPlacement.unregisterMenu(registeredMenuName, registeredScreenName, root);

        registeredMenuName = root.menuName;
        registeredScreenName = root.screenName;
        MenuPlacement.registerMenu(root.menuName, root.screenName, root);
    }

    property string registeredMenuName: ""
    property string registeredScreenName: ""

    onMenuNameChanged: root.updateRegistration()
    onScreenNameChanged: root.updateRegistration()
    Component.onCompleted: root.updateRegistration()
    Component.onDestruction: {
        if (root.registeredMenuName !== "")
            MenuPlacement.unregisterMenu(root.registeredMenuName, root.registeredScreenName, root);
    }

    onBarWindowChanged: {
        if (root.opened && root.barWindow === null)
            root.close();
    }

    HyprlandFocusGrab {
        active: root.opened
        windows: [root]

        onCleared: root.close()
    }

    Rectangle {
        id: surface

        anchors.fill: parent
        radius: Config.barRounding
        color: root.menuSurfaceColor
        focus: true
        opacity: root.entering ? 1 : 0

        transform: Scale {
            origin.x: surface.width / 2
            origin.y: root.centered ? surface.height / 2 : 0
            yScale: root.entering ? 1 : root.openingScale

            Behavior on yScale {
                NumberAnimation {
                    duration: root.openingDuration
                    easing.type: Motion.easing
                }
            }
        }

        Behavior on opacity {
            NumberAnimation {
                duration: root.openingDuration
                easing.type: Motion.easing
            }
        }

        Keys.onEscapePressed: root.close()

        Item {
            id: contentItem

            x: root.contentPadding
            y: root.contentPadding
            width: Math.max(0, root.width - root.contentPadding - root.contentRightPadding)
            height: Math.max(0, root.height - root.contentPadding * 2)
        }

        Rectangle {
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            height: root.barDocked && !root.centered ? Math.min(Config.barRounding, parent.height) : 0
            color: parent.color
        }
    }
}
