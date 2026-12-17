import QtQuick
import "../../core"
import ".."

Menu {
    id: root

    menuName: "calendar-workspace"
    contentPadding: root.em
    contentRightPadding: contentPadding
    screenInset: root.em
    openingScale: 0.98
    centered: true

    readonly property real em: Config.fontSizeMedium
    readonly property real preferredContentWidth: Math.max(1, Math.min(root.em * 68, root.availableWidth - root.contentPadding - root.contentRightPadding))
    readonly property real preferredContentHeight: Math.max(1, Math.min(root.em * 46, root.availableHeight - root.contentPadding * 2))

    Item {
        anchors.fill: parent
        implicitWidth: root.preferredContentWidth
        implicitHeight: root.preferredContentHeight

        CalendarWorkspaceController {
            id: workspace
            width: 0
            height: 0
            visible: false
            opened: root.opened
        }

        Column {
            anchors.fill: parent
            spacing: 0

            CalendarWorkspaceContent {
                width: parent.width
                height: parent.height
                palette: root
                workspace: workspace
            }
        }
    }

    function openOnDate(date) {
        workspace.selectDate(new Date(date + "T12:00:00"));
        if (!root.opened) {
            workspace.preserveDateOnOpen = true;
            root.open();
        } else {
            Qt.callLater(workspace.refresh);
        }
    }
}
