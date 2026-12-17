import QtQuick
import "../../core"
import ".."

Row {
    id: root

    required property var palette
    required property var workspace
    spacing: 0

    CalendarWorkspaceMonthGrid {
        width: parent.width - root.sidebarWidth
        height: parent.height
        palette: root.palette
        workspace: root.workspace
    }

    CalendarWorkspaceSidebar {
        width: root.sidebarWidth
        height: parent.height
        palette: root.palette
        workspace: root.workspace
    }

    readonly property real sidebarWidth: Math.min(root.em * 21, parent.width * 0.32)
    readonly property real em: Config.fontSizeMedium
}
