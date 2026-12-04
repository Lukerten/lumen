import QtQuick
import "../../core"

Row {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property var workspaces: Compositor.workspacesOn(root.monitorName)
    readonly property string activeSlot: Config.moduleOption("workspaces", "color-active") ?? ""
    readonly property color activeColor: root.activeSlot === "" ? Theme.palette.base0F : Theme.palette[root.activeSlot]

    // Sizes are ratios of the font size (em), matching the previous fixed
    // values at the default 16px font.
    readonly property real em: root.style.pixelSize ?? 16
    readonly property int activeWidth: Math.round(root.em * 27 / 16)
    readonly property int idleWidth: Math.round(root.em * 10 / 16)
    readonly property int pillHeight: Math.round(root.em * 10 / 16)

    readonly property real contentWidth: workspaces.reduce((total, workspace) => total + (workspace.active ? root.activeWidth : root.idleWidth), 0) + Math.max(0, workspaces.length - 1) * root.spacing

    spacing: Math.round(root.em * 5 / 16)
    width: root.contentWidth
    height: root.pillHeight

    Behavior on width {
        NumberAnimation {
            duration: 180
            easing.type: Easing.OutCubic
        }
    }

    Repeater {
        model: root.workspaces

        delegate: Item {
            id: pill

            required property var modelData

            readonly property bool active: pill.modelData.active

            width: pill.active ? root.activeWidth : root.idleWidth
            height: root.pillHeight

            Behavior on width {
                NumberAnimation {
                    duration: 180
                    easing.type: Easing.OutCubic
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: height / 2
                color: pill.active ? root.activeColor : root.style.color
                opacity: pill.active ? 1 : 0.55
            }

            ClickArea {
                anchors.fill: parent
                moduleName: "workspaces"
                leftBuiltIn: () => Compositor.activate(pill.modelData)
            }
        }
    }
}
