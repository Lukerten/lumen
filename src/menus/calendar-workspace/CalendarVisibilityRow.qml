import QtQuick
import QtQuick.Controls
import "../../core"

Rectangle {
    id: root

    required property var calendar
    required property var palette
    required property var workspace
    required property var listView
    required property int rowIndex
    readonly property real em: Config.fontSizeMedium
    height: root.em * 2.2
    radius: Config.barRounding * 0.45
    color: rowMouse.containsMouse ? Qt.alpha(root.palette.menuAltSurfaceColor, 0.7) : "transparent"
    border.width: root.workspace.draggingCalendarId === root.calendar.id ? 1 : 0
    border.color: Qt.alpha(root.palette.menuAccentColor, 0.7)

    Rectangle {
        x: root.em * 1.5
        y: 0
        width: Math.max(0, parent.width - x)
        height: Math.max(1, root.em * 0.08)
        z: 3
        visible: root.workspace.draggingCalendarId !== "" && root.workspace.calendarDropIndex === root.rowIndex && root.workspace.draggingCalendarId !== root.calendar.id
        color: root.palette.menuAccentColor
    }

    Row {
        anchors.fill: parent
        anchors.leftMargin: root.em * 0.25
        anchors.rightMargin: root.em * 0.25
        spacing: root.em * 0.2

        Item {
            id: grip
            width: root.em * 1.5
            height: parent.height
            Accessible.name: "Reorder " + root.calendar.display_name
            Accessible.role: Accessible.Button
            Text {
                anchors.centerIn: parent
                text: "⠿"
                color: root.palette.menuAltColor
                font.pixelSize: root.em
            }
            MouseArea {
                id: dragArea
                anchors.fill: parent
                preventStealing: true
                cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                property real pressX: 0
                property real pressY: 0
                property bool reorderStarted: false

                onPressed: {
                    pressX = mouseX;
                    pressY = mouseY;
                    reorderStarted = false;
                }
                onPositionChanged: {
                    if (!pressed)
                        return;
                    if (!reorderStarted) {
                        const dx = mouseX - pressX;
                        const dy = mouseY - pressY;
                        if (Math.sqrt(dx * dx + dy * dy) < root.em * 0.4)
                            return;
                        reorderStarted = true;
                        root.workspace.beginCalendarReorder(root.calendar.id);
                    }
                    const point = mapToItem(root.listView.contentItem, mouseX, mouseY);
                    const targetIndex = point.y < 0 ? 0 : point.y >= root.listView.contentHeight ? root.listView.count - 1 : root.listView.indexAt(point.x, point.y);
                    if (targetIndex >= 0)
                        root.workspace.previewCalendarDrop(targetIndex);
                }
                onReleased: if (reorderStarted)
                    root.workspace.finishCalendarReorder()
                onCanceled: if (reorderStarted)
                    root.workspace.cancelCalendarReorder()
                onClicked: if (!reorderStarted)
                    grip.forceActiveFocus()
            }
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Up || event.key === Qt.Key_Down) {
                    root.workspace.reorderCalendar(root.rowIndex, root.rowIndex + (event.key === Qt.Key_Up ? -1 : 1));
                    event.accepted = true;
                }
            }
            focus: true
        }

        Rectangle {
            width: root.em * 1.8
            height: root.em * 1.05
            anchors.verticalCenter: parent.verticalCenter
            radius: height / 2
            color: root.calendar.visible ? root.palette.menuAccentColor : root.palette.menuAltSurfaceColor
            border.width: root.calendar.visible ? 0 : 1
            border.color: root.palette.menuAltColor
            Rectangle {
                width: root.em * 0.72
                height: width
                x: root.calendar.visible ? parent.width - width - root.em * 0.15 : root.em * 0.15
                anchors.verticalCenter: parent.verticalCenter
                radius: width / 2
                color: Theme.palette.base00
            }
        }

        Text {
            id: calendarName
            width: Math.max(0, parent.width - root.em * 5.2)
            height: parent.height
            text: root.calendar.display_name
            color: root.calendar.visible ? root.palette.menuTextColor : root.palette.menuAltColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium * 0.78
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
        }

        Rectangle {
            id: colorButton
            width: root.em * 1.25
            height: width
            anchors.verticalCenter: parent.verticalCenter
            radius: width / 2
            color: Theme.palette[root.calendar.color || root.workspace.colorFor({
                    calendar_id: root.calendar.id
                })] ?? root.palette.menuAccentColor
            Accessible.name: "Color for " + root.calendar.display_name
            Accessible.role: Accessible.Button
            MouseArea {
                anchors.fill: parent
                onClicked: colorPicker.open()
            }
            Popup {
                id: colorPicker
                x: -root.em * 8
                y: parent.height
                padding: root.em * 0.4
                background: Rectangle {
                    color: root.palette.menuSurfaceColor
                    border.color: root.palette.menuAltSurfaceColor
                    radius: Config.barRounding
                }
                contentItem: Grid {
                    columns: 4
                    spacing: root.em * 0.25
                    Repeater {
                        model: ["base08", "base09", "base0A", "base0B", "base0C", "base0D", "base0E", "base0F"]
                        delegate: Item {
                            required property string modelData
                            width: root.em * 1.7
                            height: width
                            Rectangle {
                                anchors.centerIn: parent
                                width: root.em * 1.15
                                height: width
                                radius: width / 2
                                color: Theme.palette[modelData]
                                border.width: root.calendar.color === modelData ? 2 : 0
                                border.color: root.palette.menuTextColor
                                Text {
                                    anchors.centerIn: parent
                                    visible: root.calendar.color === modelData
                                    text: "✓"
                                    color: Theme.palette.base00
                                    font.pixelSize: root.em * 0.7
                                }
                            }
                            Accessible.name: modelData
                            Accessible.role: Accessible.Button
                            MouseArea {
                                anchors.fill: parent
                                onClicked: {
                                    root.workspace.setCalendarColor(root.calendar, modelData);
                                    colorPicker.close();
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    MouseArea {
        id: rowMouse
        anchors.fill: parent
        z: -1
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.workspace.toggleCalendar(root.calendar)
    }
}
