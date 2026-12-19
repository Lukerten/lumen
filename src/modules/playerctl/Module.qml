import QtQuick
import "../../core"

Item {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property bool paused: Player.player !== null && !Player.player.isPlaying
    readonly property string shown: (root.paused ? "󰏤 " : "") + Player.text
    readonly property real fullWidth: metrics.advanceWidth
    readonly property real shownWidth: Math.min(root.fullWidth, root.style.maxWidth ?? Infinity)

    visible: Player.text.length > 0
    clip: true
    width: root.visible ? Math.max(root.shownWidth, 24) : 0
    height: Math.max(label.implicitHeight, 24)

    TextMetrics {
        id: metrics

        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        text: root.shown
    }

    Text {
        id: label

        text: root.shown
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(root.shownWidth, parent.width)
        elide: Text.ElideRight
        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        color: root.style.color
    }

    ClickArea {
        anchors.fill: parent
        moduleName: "playerctl"
        accessibleName: `${root.paused ? "Paused: " : "Playing: "}${Player.text}`
        leftBuiltIn: () => Player.togglePlaying()
        middleBuiltIn: () => Player.next()
        rightBuiltIn: () => Player.cycle()
    }
}
