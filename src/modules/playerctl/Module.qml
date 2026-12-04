import QtQuick
import "../../core"

Item {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property int visibleChars: 30
    readonly property bool paused: Player.player !== null && !Player.player.isPlaying
    readonly property string shown: (root.paused ? "󰏤 " : "") + Player.text
    readonly property real fullWidth: metrics.advanceWidth
    readonly property real capWidth: capMetrics.advanceWidth
    readonly property real shownWidth: Math.min(root.fullWidth, root.capWidth, root.style.maxWidth ?? Infinity)
    readonly property real overflow: Math.max(0, root.fullWidth - root.shownWidth)

    visible: Player.text.length > 0
    clip: true
    width: root.visible ? root.shownWidth : 0
    height: label.implicitHeight

    TextMetrics {
        id: metrics

        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        text: root.shown
    }

    // Width of the visible window: the module never shows more than this many characters.
    TextMetrics {
        id: capMetrics

        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        text: "0".repeat(root.visibleChars)
    }

    Text {
        id: label

        text: root.shown
        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        color: root.style.color
    }

    // Slides the title back and forth when it is wider than the window, pausing at both ends.
    SequentialAnimation {
        running: root.overflow > 0 && Player.player?.isPlaying === true
        loops: Animation.Infinite
        onStopped: label.x = 0

        PauseAnimation {
            duration: 1500
        }
        NumberAnimation {
            target: label
            property: "x"
            from: 0
            to: -root.overflow
            duration: root.overflow * 25
            easing.type: Easing.Linear
        }
        PauseAnimation {
            duration: 1500
        }
        NumberAnimation {
            target: label
            property: "x"
            to: 0
            duration: root.overflow * 25
            easing.type: Easing.Linear
        }
    }

    ClickArea {
        anchors.fill: parent
        moduleName: "playerctl"
        leftBuiltIn: () => Player.togglePlaying()
        middleBuiltIn: () => Player.next()
        rightBuiltIn: () => Player.cycle()
    }
}
