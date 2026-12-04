import QtQuick
import "../core"

Item {
    id: root

    required property bool docked

    implicitHeight: Config.barHeight
    visible: width > 0

    anchors.top: parent.top
    anchors.bottom: parent.bottom

    BlockBackground {
        anchors.fill: parent
        docked: root.docked
        blockColor: Theme.barBackground
    }
}
