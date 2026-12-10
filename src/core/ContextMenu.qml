import QtQuick
import Quickshell
import Quickshell.Widgets

Item {
    id: root

    property Item anchorItem: null
    property var menu: null
    property string title: ""
    property string titleIcon: ""
    property bool shown: false

    readonly property real em: Config.fontSizeMedium
    readonly property real pad: Math.round(root.em * 0.6)
    readonly property real rowHeight: Math.round(root.em * 2.25)
    readonly property real indent: Math.round(root.em * 1.25)
    readonly property real menuWidth: Math.round(root.em * 18)

    visible: false
    width: 0
    height: 0

    function show(item, handle, heading, icon) {
        root.anchorItem = item;
        root.menu = handle;
        root.title = heading;
        root.titleIcon = icon;
        PopupCoordinator.claim(root);
        ContextMenus.claim(root);
        root.shown = true;
    }

    function close() {
        root.shown = false;
        ContextMenus.release(root);
        PopupCoordinator.release(root);
    }

    function toggle(item, handle, heading, icon) {
        if (root.shown && root.anchorItem === item)
            root.close();
        else
            root.show(item, handle, heading, icon);
    }

    PopupWindow {
        id: popup

        visible: root.shown && root.anchorItem !== null
        // The anchor sits centred in the bar, so the bar's bottom edge is half the bar height
        // below its centre. Anchoring there opens the popup under the bar, not inside it.
        anchor.item: root.anchorItem
        anchor.rect: Qt.rect(0, (Config.barHeight + (root.anchorItem ? root.anchorItem.height : 0)) / 2, 0, 0)
        anchor.edges: Edges.Top | Edges.Left
        anchor.gravity: Edges.Bottom | Edges.Right
        anchor.adjustment: PopupAdjustment.SlideX
        grabFocus: true
        color: "transparent"
        implicitWidth: root.menuWidth
        implicitHeight: panel.implicitHeight

        // Any hide that Quickshell makes (outside click, compositor dismissal) also closes the state.
        onVisibleChanged: {
            if (visible)
                entrance.restart();
            else
                root.close();
        }

        NumberAnimation {
            id: entrance

            target: panel
            property: "opacity"
            from: 0
            to: 1
            duration: Motion.duration
            easing.type: Motion.easing
        }

        Rectangle {
            id: panel

            width: popup.implicitWidth
            implicitHeight: content.implicitHeight + root.pad * 2
            radius: Config.barRounding
            color: Qt.alpha(Theme.palette.base00, 0.96)
            focus: true

            Keys.onEscapePressed: root.close()

            Column {
                id: content

                x: root.pad
                y: root.pad
                width: panel.width - root.pad * 2

                Row {
                    width: content.width
                    height: root.rowHeight
                    spacing: root.pad

                    Item {
                        width: root.em
                        height: root.rowHeight
                        visible: root.titleIcon !== ""

                        IconImage {
                            anchors.centerIn: parent
                            width: root.em
                            height: root.em
                            source: root.titleIcon
                            asynchronous: true
                        }
                    }

                    Text {
                        width: content.width - root.em - root.pad
                        height: root.rowHeight
                        verticalAlignment: Text.AlignVCenter
                        text: root.title
                        elide: Text.ElideRight
                        color: Theme.palette.base05
                        font.family: Config.fontFamily
                        font.pixelSize: root.em
                    }
                }

                Loader {
                    width: content.width
                    active: root.shown
                    sourceComponent: entriesComponent

                    onLoaded: item.handle = Qt.binding(() => root.menu)
                }
            }
        }
    }

    // One level of menu. A folder's children are rendered by the same component one level deeper.
    Component {
        id: entriesComponent

        Column {
            id: entries

            property var handle: null
            property int depth: 0

            width: parent.width

            QsMenuOpener {
                id: opener

                menu: entries.handle
            }

            Repeater {
                model: opener.children

                delegate: Column {
                    id: entry

                    required property var modelData
                    property bool expanded: false

                    width: entries.width

                    Rectangle {
                        visible: entry.modelData.isSeparator
                        x: root.pad
                        width: entry.width - root.pad * 2
                        height: visible ? 1 : 0
                        color: Theme.palette.base02
                    }

                    Rectangle {
                        id: line

                        visible: !entry.modelData.isSeparator
                        width: entry.width
                        height: visible ? root.rowHeight : 0
                        radius: root.pad
                        color: hover.containsMouse && entry.modelData.enabled ? Theme.palette.base02 : "transparent"

                        Item {
                            id: iconSlot

                            x: root.pad
                            width: root.em
                            height: root.rowHeight

                            IconImage {
                                anchors.centerIn: parent
                                width: root.em
                                height: root.em
                                source: entry.modelData.icon
                                asynchronous: true
                            }
                        }

                        Text {
                            x: iconSlot.x + root.em + root.pad
                            width: line.width - x - root.pad * 3
                            height: root.rowHeight
                            verticalAlignment: Text.AlignVCenter
                            text: entry.modelData.text
                            elide: Text.ElideRight
                            color: entry.modelData.enabled ? Theme.palette.base05 : Theme.palette.base03
                            font.family: Config.fontFamily
                            font.pixelSize: root.em
                        }

                        Text {
                            visible: entry.modelData.hasChildren
                            anchors.right: parent.right
                            anchors.rightMargin: root.pad
                            height: root.rowHeight
                            verticalAlignment: Text.AlignVCenter
                            text: entry.expanded ? "󰅀" : "󰅂"
                            color: Theme.palette.base04
                            font.family: Config.fontFamily
                            font.pixelSize: root.em
                        }

                        MouseArea {
                            id: hover

                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: entry.modelData.enabled
                            cursorShape: Qt.PointingHandCursor

                            onClicked: {
                                if (entry.modelData.hasChildren) {
                                    entry.expanded = !entry.expanded;
                                } else {
                                    entry.modelData.triggered();
                                    root.close();
                                }
                            }
                        }
                    }

                    // Children stay loaded so their height can be measured; the clipped folder
                    // animates between none and all of it. Its guide runs under the parent's icon.
                    Item {
                        id: folder

                        width: entry.width
                        height: entry.expanded ? sub.implicitHeight : 0
                        clip: true

                        Behavior on height {
                            NumberAnimation {
                                duration: Math.round(Motion.duration * 0.6)
                                easing.type: Motion.easing
                            }
                        }

                        Rectangle {
                            x: root.pad + root.em / 2
                            width: 1
                            height: folder.height
                            color: Theme.palette.base03
                        }

                        Loader {
                            id: sub

                            x: root.indent
                            width: folder.width - root.indent
                            active: entry.modelData.hasChildren
                            sourceComponent: entriesComponent

                            onLoaded: {
                                item.handle = Qt.binding(() => entry.modelData);
                                item.depth = entries.depth + 1;
                            }
                        }
                    }
                }
            }
        }
    }
}
