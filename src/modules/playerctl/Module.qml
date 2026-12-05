import QtQuick
import "../../core"

Item {
    id: root

    property string monitorName: ""
    property var style: ({})

    // The title is cut to this many characters; longer titles end with "...".
    readonly property int visibleChars: 30
    readonly property bool paused: Player.player !== null && !Player.player.isPlaying
    readonly property string title: Player.text.length > root.visibleChars ? Player.text.substring(0, root.visibleChars) + "..." : Player.text
    readonly property string shown: (root.paused ? "󰏤 " : "") + root.title
    readonly property real fullWidth: metrics.advanceWidth
    readonly property real shownWidth: Math.min(root.fullWidth, root.style.maxWidth ?? Infinity)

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

    Text {
        id: label

        text: root.shown
        font.family: root.style.family
        font.pixelSize: root.style.pixelSize
        color: root.style.color
    }

    ClickArea {
        anchors.fill: parent
        moduleName: "playerctl"
        leftBuiltIn: () => Player.togglePlaying()
        middleBuiltIn: () => Player.next()
        rightBuiltIn: () => Player.cycle()
    }
}
