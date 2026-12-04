import QtQuick
import "../core"
import "../core/Blocks.js" as Blocks

Row {
    id: root

    required property var names
    required property bool docked
    required property real moduleMaxWidth
    required property string monitorName

    readonly property var blocks: Blocks.normalizeAll(root.names, Theme.palette)
    readonly property bool hasContent: blocks.length > 0

    spacing: Config.barSpacing

    Repeater {
        model: root.blocks

        delegate: Block {
            required property var modelData

            block: modelData
            docked: root.docked
            moduleMaxWidth: root.moduleMaxWidth
            monitorName: root.monitorName
        }
    }
}
