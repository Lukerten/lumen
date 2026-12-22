import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "layout.js" as Layout

PanelWindow {
    id: root

    required property DockOverrides overrides
    required property BarVisibility visibilityState
    required property string monitorName

    property bool integratedMenuOpen: false
    property color integratedMenuSurface: Theme.barBackground
    property var activeMenu: null

    readonly property var monitor: Compositor.monitorFor(root.screen)
    readonly property bool autoDocked: Compositor.autoDocks(root.monitor)
    readonly property bool docked: overrides.isDocked(root.screen.name, autoDocked)
    readonly property real moduleMaxWidth: root.width / 4
    readonly property bool rtl: Qt.application.layoutDirection === Qt.RightToLeft
    readonly property real sectionScale: Layout.sectionScale(body.width, Config.barMargin, Config.barSpacing, leftSection.implicitWidth, centerSection.implicitWidth, rightSection.implicitWidth)
    readonly property color barSurfaceColor: root.docked && root.integratedMenuOpen ? root.integratedMenuSurface : Theme.barBackground
    readonly property var menuAnchorItem: body
    readonly property Item menuHostItem: menuHost
    readonly property real activeMenuHeight: {
        if (!root.activeMenu)
            return 0;
        const surfaceHeight = root.activeMenu.menuSurfaceItem.height;
        if (!root.activeMenu.dockedMode || Config.reduceMotion)
            return root.activeMenu.opened || root.activeMenu.closing ? surfaceHeight : 0;
        return surfaceHeight * root.activeMenu.transitionProgress;
    }
    readonly property real menuReserveHeight: MenuPlacement.maxMenuBottomForScreen(root.monitorName)

    readonly property var sides: ({
            bodyWidth: body.width,
            spacing: Config.barSpacing,
            margin: Config.barMargin,
            left: {
                width: leftSection.width,
                naturalWidth: leftSection.implicitWidth,
                hasContent: leftSection.hasContent
            },
            center: {
                width: centerSection.width,
                naturalWidth: centerSection.implicitWidth,
                hasContent: centerSection.hasContent
            },
            right: {
                width: rightSection.width,
                naturalWidth: rightSection.implicitWidth,
                hasContent: rightSection.hasContent
            },
            rtl: root.rtl
        })
    readonly property bool hasCenter: centerSection.hasContent && centerSection.width > 0
    readonly property var leftSpan: Layout.leftSpacerSpan(root.sides, root.hasCenter)
    readonly property var rightSpan: Layout.rightSpacerSpan(root.sides, root.hasCenter)

    anchors {
        top: true
        left: true
        right: true
    }
    visible: Config.barEnable && !root.visibilityState.isHidden(root.monitorName)
    implicitHeight: Math.max(Config.barHeight + Config.barGap, root.menuReserveHeight)
    exclusiveZone: Config.barHeight + (root.docked ? 0 : Config.barGap)
    focusable: root.activeMenu !== null
    color: "transparent"
    mask: Region {
        Region {
            item: body
        }

        Region {
            x: root.activeMenu ? root.activeMenu.menuSurfaceItem.x : 0
            y: menuHost.y
            width: root.activeMenu ? root.activeMenu.menuSurfaceItem.width : 0
            height: menuHost.height
            radius: Config.barRounding
            topLeftRadius: root.activeMenu?.dockedMode || (root.activeMenu?.alignment === "left" && root.activeMenu?.docked) ? 0 : Config.barRounding
            bottomLeftRadius: root.activeMenu?.alignment === "left" && root.activeMenu?.docked ? 0 : Config.barRounding
            topRightRadius: root.activeMenu?.dockedMode || (root.activeMenu?.alignment === "right" && root.activeMenu?.docked) ? 0 : Config.barRounding
            bottomRightRadius: root.activeMenu?.alignment === "right" && root.activeMenu?.docked ? 0 : Config.barRounding
        }
    }

    Component.onCompleted: MenuPlacement.registerBar(root)
    Component.onDestruction: MenuPlacement.unregisterBar(root)

    IdleInhibitor {
        window: root
        enabled: IdleInhibit.inhibited
    }

    Rectangle {
        id: body

        anchors.left: parent.left
        anchors.right: parent.right
        LayoutMirroring.enabled: root.rtl
        LayoutMirroring.childrenInherit: true
        y: root.docked ? 0 : Config.barGap
        height: Config.barHeight
        color: root.docked ? root.barSurfaceColor : "transparent"

        Behavior on y {
            NumberAnimation {
                duration: Motion.duration
                easing.type: Motion.easing
            }
        }

        Behavior on color {
            ColorAnimation {
                duration: Motion.colorDuration
                easing.type: Motion.easing
            }
        }

        Section {
            id: leftSection

            anchors.left: parent.left
            anchors.leftMargin: Config.barMargin
            anchors.verticalCenter: parent.verticalCenter
            maxWidth: leftSection.implicitWidth * root.sectionScale
            names: Config.barLeft
            docked: root.docked
            moduleMaxWidth: root.moduleMaxWidth
            monitorName: root.monitorName
        }

        Section {
            id: centerSection

            visible: root.hasCenter
            maxWidth: centerSection.implicitWidth * root.sectionScale
            anchors.centerIn: parent
            names: Config.barCenter
            docked: root.docked
            moduleMaxWidth: root.moduleMaxWidth
            monitorName: root.monitorName
        }

        Section {
            id: rightSection

            anchors.right: parent.right
            anchors.rightMargin: Config.barMargin
            anchors.verticalCenter: parent.verticalCenter
            maxWidth: rightSection.implicitWidth * root.sectionScale
            names: Config.barRight
            docked: root.docked
            moduleMaxWidth: root.moduleMaxWidth
            monitorName: root.monitorName
        }

        Spacer {
            x: root.leftSpan.x
            width: root.leftSpan.width
            docked: root.docked
            surfaceColor: root.barSurfaceColor
        }

        Spacer {
            x: root.rightSpan.x
            width: root.rightSpan.width
            docked: root.docked
            surfaceColor: root.barSurfaceColor
        }
    }

    Item {
        id: menuHost

        x: 0
        y: root.activeMenu ? root.activeMenu.surfaceY : body.y + body.height
        width: body.width
        height: root.activeMenuHeight
        clip: true

        Behavior on y {
            enabled: root.activeMenu !== null

            NumberAnimation {
                duration: root.activeMenu?.transitionProgress >= 1 ? Motion.duration : 0
                easing.type: Motion.easing
            }
        }
    }
}
