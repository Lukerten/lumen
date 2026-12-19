import QtQuick
import Quickshell.Hyprland

Item {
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
    property real reserveHeight: 0
    readonly property int openingDuration: Motion.duration
    readonly property int closingDuration: Math.round(Motion.duration * 0.6)
    property bool closing: false
    property bool centered: false
    property real transitionProgress: 0

    readonly property var barWindow: MenuPlacement.barForScreen(root.screenName)
    readonly property Item anchorItem: root.barWindow?.menuAnchorItem ?? null
    readonly property bool barDocked: root.barWindow?.docked ?? true
    readonly property bool dockedMode: root.barWindow !== null && root.barDocked && !root.centered
    readonly property Item menuSurfaceItem: surface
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
    readonly property real availableWidth: Math.max(1, (root.barWindow?.screen?.width ?? 0) - root.screenInset * 2)
    readonly property real anchorOffset: root.anchorItem ? root.anchorItem.y + root.anchorItem.height + (root.barDocked ? 0 : Config.barSpacing) : 0
    readonly property real availableHeight: Math.max(1, (root.barWindow?.screen?.height ?? 0) - root.screenInset * 2 - (root.centered ? 0 : root.anchorOffset))
    readonly property real requestedWidth: Math.min(contentItem.children.length > 0 ? contentItem.children[0].implicitWidth + root.contentPadding + root.contentRightPadding : root.emptyWidth, root.availableWidth)
    readonly property real requestedHeight: Math.min(contentItem.children.length > 0 ? contentItem.children[0].implicitHeight + root.contentPadding * 2 : root.emptyHeight, root.availableHeight)
    readonly property real panelReserveHeight: Math.min(Math.max(root.requestedHeight, root.reserveHeight), root.availableHeight)
    readonly property real surfaceY: root.centered && root.barWindow ? Math.max(root.screenInset, (root.barWindow.screen.height - root.requestedHeight) / 2) : root.anchorOffset
    readonly property real panelBottom: root.surfaceY + root.panelReserveHeight

    width: 0
    height: 0
    visible: false

    NumberAnimation {
        id: openAnimation

        target: root
        property: "transitionProgress"
        to: 1
        duration: root.openingDuration
        easing.type: Easing.OutCubic
    }

    NumberAnimation {
        id: closeAnimation

        target: root
        property: "transitionProgress"
        to: 0
        duration: root.closingDuration
        easing.type: Easing.OutCubic

        onFinished: {
            root.closing = false;
            root.updateBarIntegration();
        }
    }

    function open() {
        if (root.barWindow === null || root.opened)
            return;

        closeAnimation.stop();
        PopupCoordinator.claim(root);
        root.opened = true;
        root.closing = false;
        openAnimation.start();
    }

    function close() {
        if (!root.opened)
            return;

        root.closing = true;
        root.opened = false;
        PopupCoordinator.release(root);
        openAnimation.stop();
        closeAnimation.start();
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
    property var integratedBar: null

    function updateBarIntegration() {
        const nextBar = (root.opened || root.closing) ? root.barWindow : null;
        if (root.integratedBar && root.integratedBar !== nextBar) {
            if (root.integratedBar.activeMenu === root)
                root.integratedBar.activeMenu = null;
            root.integratedBar.integratedMenuOpen = false;
        }

        root.integratedBar = nextBar;
        if (nextBar) {
            nextBar.activeMenu = root;
            nextBar.integratedMenuSurface = root.menuSurfaceColor;
            nextBar.integratedMenuOpen = root.dockedMode;
        }
    }

    onMenuNameChanged: root.updateRegistration()
    onScreenNameChanged: root.updateRegistration()
    onOpenedChanged: root.updateBarIntegration()
    onClosingChanged: root.updateBarIntegration()
    onBarDockedChanged: root.updateBarIntegration()
    onDockedModeChanged: root.updateBarIntegration()
    onMenuSurfaceColorChanged: if (root.opened || root.closing)
        root.updateBarIntegration()
    Component.onCompleted: root.updateRegistration()
    Component.onDestruction: {
        if (root.registeredMenuName !== "")
            MenuPlacement.unregisterMenu(root.registeredMenuName, root.registeredScreenName, root);
        if (root.integratedBar?.activeMenu === root) {
            root.integratedBar.activeMenu = null;
            root.integratedBar.integratedMenuOpen = false;
        }
    }

    onBarWindowChanged: {
        root.updateBarIntegration();
        if (root.opened && root.barWindow === null)
            root.close();
    }

    HyprlandFocusGrab {
        active: root.opened
        windows: root.barWindow ? [root.barWindow] : []

        onCleared: root.close()
    }

    Item {
        id: orphanHost

        visible: false
    }

    Rectangle {
        id: surface

        parent: root.barWindow ? root.barWindow.menuHostItem : orphanHost
        x: (parent.width - width) / 2
        y: 0
        width: root.requestedWidth
        height: root.requestedHeight
        visible: root.barWindow?.activeMenu === root
        z: root.opened ? 2 : 1
        clip: true
        radius: Config.barRounding
        color: root.menuSurfaceColor
        focus: true
        opacity: root.dockedMode && !Config.reduceMotion ? 1 : root.transitionProgress
        scale: root.dockedMode || Config.reduceMotion ? 1 : 0.96 + 0.04 * root.transitionProgress
        transformOrigin: root.centered ? Item.Center : Item.Top

        transform: Translate {
            y: root.dockedMode || Config.reduceMotion ? 0 : root.closing ? -12 * (1 - root.transitionProgress) : 8 * (1 - root.transitionProgress)
        }

        Keys.onEscapePressed: root.close()

        Item {
            id: contentItem

            x: root.contentPadding
            y: root.contentPadding
            width: Math.max(0, surface.width - root.contentPadding - root.contentRightPadding)
            height: Math.max(0, surface.height - root.contentPadding * 2)
        }

        Rectangle {
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            height: root.dockedMode ? Math.min(Config.barRounding, parent.height) : 0
            color: parent.color
        }
    }
}
