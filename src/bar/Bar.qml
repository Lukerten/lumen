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

    readonly property var monitor: Compositor.monitorFor(root.screen)
    readonly property bool autoDocked: Compositor.autoDocks(root.monitor)
    readonly property bool docked: overrides.isDocked(root.screen.name, autoDocked)
    readonly property real moduleMaxWidth: root.width / 4
    readonly property var menuAnchorItem: body

    readonly property var sides: ({
            bodyWidth: body.width,
            spacing: Config.barSpacing,
            margin: Config.barMargin,
            left: {
                width: leftSection.implicitWidth,
                hasContent: leftSection.hasContent
            },
            center: {
                width: centerSection.implicitWidth,
                hasContent: centerSection.hasContent
            },
            right: {
                width: rightSection.implicitWidth,
                hasContent: rightSection.hasContent
            }
        })
    readonly property bool hasCenter: Layout.isCenterShown(root.sides)
    readonly property var leftSpan: Layout.leftSpacerSpan(root.sides, root.hasCenter)
    readonly property var rightSpan: Layout.rightSpacerSpan(root.sides, root.hasCenter)

    anchors {
        top: true
        left: true
        right: true
    }
    visible: Config.barEnable && !root.visibilityState.isHidden(root.monitorName)
    implicitHeight: Config.barHeight + Config.barGap
    exclusiveZone: Config.barHeight + (root.docked ? 0 : Config.barGap)
    color: "transparent"
    mask: Region {
        item: body
    }

    Component.onCompleted: MenuPlacement.registerBar(root)
    Component.onDestruction: MenuPlacement.unregisterBar(root)

    // Each bar attaches its own inhibitor, so the bar window is what the compositor sees.
    IdleInhibitor {
        window: root
        enabled: IdleInhibit.inhibited
    }

    Rectangle {
        id: body

        anchors.left: parent.left
        anchors.right: parent.right
        y: root.docked ? 0 : Config.barGap
        height: Config.barHeight
        color: root.docked ? Theme.barBackground : "transparent"

        Behavior on y {
            NumberAnimation {
                duration: Motion.duration
                easing.type: Motion.easing
            }
        }

        Behavior on color {
            ColorAnimation {
                duration: Motion.duration
                easing.type: Motion.easing
            }
        }

        Section {
            id: leftSection

            anchors.left: parent.left
            anchors.leftMargin: Config.barMargin
            anchors.verticalCenter: parent.verticalCenter
            names: Config.barLeft
            docked: root.docked
            moduleMaxWidth: root.moduleMaxWidth
            monitorName: root.monitorName
        }

        Section {
            id: centerSection

            visible: root.hasCenter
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
            names: Config.barRight
            docked: root.docked
            moduleMaxWidth: root.moduleMaxWidth
            monitorName: root.monitorName
        }

        Spacer {
            x: root.leftSpan.x
            width: root.leftSpan.width
            docked: root.docked
        }

        Spacer {
            x: root.rightSpan.x
            width: root.rightSpan.width
            docked: root.docked
        }
    }
}
