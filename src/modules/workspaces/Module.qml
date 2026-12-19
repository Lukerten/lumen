import QtQuick
import "../../core"

Row {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property var workspaces: Compositor.workspacesOn(root.monitorName)
    readonly property string activeSlot: Config.moduleOption("workspaces", "color-active") ?? ""
    readonly property color activeColor: root.activeSlot === "" ? Theme.palette.base0D : Theme.palette[root.activeSlot]

    readonly property real em: root.style.pixelSize ?? 16
    readonly property int activeWidth: Math.round(root.em * 27 / 16)
    readonly property int idleWidth: Math.round(root.em * 10 / 16)
    readonly property int pillHeight: Math.round(root.em * 10 / 16)

    readonly property real contentWidth: workspaces.reduce((total, workspace) => total + Math.max(24, workspace.active ? root.activeWidth : root.idleWidth), 0) + Math.max(0, workspaces.length - 1) * root.spacing

    spacing: Math.round(root.em * 5 / 16)
    width: root.contentWidth
    height: Math.max(root.pillHeight, 24)

    Behavior on width {
        NumberAnimation {
            duration: Motion.duration
            easing.type: Motion.easing
        }
    }

    Repeater {
        model: root.workspaces

        delegate: Item {
            id: pill

            required property var modelData

            readonly property bool active: pill.modelData.active

            width: Math.max(24, pill.active ? root.activeWidth : root.idleWidth)
            height: Math.max(root.pillHeight, 24)

            Behavior on width {
                NumberAnimation {
                    duration: Motion.duration
                    easing.type: Motion.easing
                }
            }

            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.verticalCenter: parent.verticalCenter
                width: pill.active ? root.activeWidth : root.idleWidth
                height: root.pillHeight
                radius: height / 2
                color: pill.active ? root.activeColor : root.style.color
                opacity: pill.active ? 1 : 0.55
            }

            ClickArea {
                anchors.fill: parent
                moduleName: "workspaces"
                accessibleName: `Workspace ${pill.modelData.name}${pill.active ? ", active" : ""}`
                leftBuiltIn: () => Compositor.activate(pill.modelData)
            }
        }
    }
}
