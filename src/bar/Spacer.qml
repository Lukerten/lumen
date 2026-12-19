import QtQuick
import "../core"

Item {
    id: root

    required property bool docked
    property color surfaceColor: Theme.barBackground

    implicitHeight: Config.barHeight
    visible: width > 0

    Behavior on surfaceColor {
        ColorAnimation {
            duration: Motion.colorDuration
            easing.type: Motion.easing
        }
    }

    anchors.top: parent.top
    anchors.bottom: parent.bottom

    BlockBackground {
        anchors.fill: parent
        docked: root.docked
        blockColor: root.surfaceColor
    }
}
