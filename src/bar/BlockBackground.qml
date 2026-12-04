import QtQuick
import "../core"

Rectangle {
    required property bool docked
    required property color blockColor

    color: blockColor
    radius: docked ? 0 : Math.min(Config.barRounding, height / 2)

    Behavior on radius {
        NumberAnimation {
            duration: Motion.duration
            easing.type: Motion.easing
        }
    }
}
