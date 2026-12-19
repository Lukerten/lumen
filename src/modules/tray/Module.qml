import QtQuick
import Quickshell.Services.SystemTray
import Quickshell.Widgets
import "../../core"

Row {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property real em: root.style.pixelSize ?? 16
    readonly property int iconSize: Math.round(root.em)
    readonly property int itemSpacing: Math.round(root.em / 2)
    readonly property int itemCount: SystemTray.items.values.length
    readonly property int targetSize: Math.max(root.iconSize, 24)
    readonly property real contentWidth: root.itemCount * root.targetSize + Math.max(0, root.itemCount - 1) * root.itemSpacing

    spacing: root.itemSpacing
    width: root.contentWidth
    height: root.targetSize

    ContextMenu {
        id: trayMenu
    }

    Repeater {
        model: SystemTray.items

        delegate: Item {
            id: entry

            required property var modelData

            width: root.targetSize
            height: root.targetSize

            Accessible.role: Accessible.Button
            Accessible.name: entry.modelData.tooltipTitle || entry.modelData.title || entry.modelData.id

            IconImage {
                anchors.centerIn: parent
                width: root.iconSize
                height: root.iconSize
                source: entry.modelData.icon
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor

                onClicked: mouse => {
                    const item = entry.modelData;
                    const heading = item.tooltipTitle || item.title || item.id;

                    if (mouse.button === Qt.LeftButton) {
                        if (item.hasMenu)
                            trayMenu.toggle(entry, item.menu, heading, item.icon);
                        else
                            item.activate();
                    } else if (mouse.button === Qt.MiddleButton) {
                        trayMenu.close();
                        item.secondaryActivate();
                    } else if (trayMenu.shown) {
                        trayMenu.close();
                    } else if (item.hasMenu) {
                        trayMenu.show(entry, item.menu, heading, item.icon);
                    }
                }

                onWheel: wheel => {
                    const delta = wheel.angleDelta.y || wheel.pixelDelta.y;
                    if (delta !== 0)
                        entry.modelData.scroll(delta, false);
                }
            }
        }
    }
}
