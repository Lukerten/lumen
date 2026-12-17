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
            id: controller
            width: 0
            height: 0
            visible: false
            opened: root.opened
        }

        Loader {
            anchors.fill: parent
            active: root.opened

            sourceComponent: CalendarWorkspaceContent {
                palette: root
                workspace: controller
            }
        }
    }

    function openOnDate(date) {
        controller.selectDate(new Date(date + "T12:00:00"));
        if (!root.opened) {
            controller.preserveDateOnOpen = true;
            root.open();
        } else {
            Qt.callLater(controller.refresh);
        }
    }
}
