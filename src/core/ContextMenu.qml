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
    readonly property real maxHeight: Math.max(root.rowHeight + root.pad * 3, (popup.screen ? popup.screen.height : 800) - Config.barHeight - root.pad * 2)
    readonly property real maxEntriesHeight: root.maxHeight - root.rowHeight - root.pad * 3

    visible: false
    width: 0
    height: 0

    function show(item, handle, heading, icon) {
        if (!PopupCoordinator.claim(root, () => root.show(item, handle, heading, icon)))
            return;

        root.anchorItem = item;
        root.menu = handle;
        root.title = heading;
        root.titleIcon = icon;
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
        anchor.item: root.anchorItem
        anchor.rect: Qt.rect(0, (Config.barHeight + (root.anchorItem ? root.anchorItem.height : 0)) / 2, 0, 0)
        anchor.edges: Edges.Top | Edges.Left
        anchor.gravity: Edges.Bottom | Edges.Right
        anchor.adjustment: PopupAdjustment.SlideX
        grabFocus: true
        color: "transparent"
        implicitWidth: root.menuWidth
        implicitHeight: panel.implicitHeight

        onVisibleChanged: {
            if (!visible)
                root.close();
        }

        Rectangle {
            id: panel

            width: popup.implicitWidth
            implicitHeight: Math.min(titleRow.height + Math.min(entriesLoader.implicitHeight, root.maxEntriesHeight) + root.pad * 3, root.maxHeight)
            height: implicitHeight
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
                    id: titleRow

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

                Flickable {
                    id: menuViewport

                    y: titleRow.height
                    width: content.width
                    height: Math.max(0, panel.height - titleRow.height - root.pad * 3)
                    contentWidth: width
                    contentHeight: entriesLoader.item ? entriesLoader.item.implicitHeight : 0
                    clip: true
                    interactive: contentHeight > height
                    boundsBehavior: Flickable.StopAtBounds

                    Loader {
                        id: entriesLoader

                        width: menuViewport.width
                        active: root.shown
                        sourceComponent: entriesComponent

                        onLoaded: item.handle = Qt.binding(() => root.menu)
                    }
                }
            }
        }
    }

    Component {
        id: entriesComponent

        Column {
            id: entries

            property var handle: null
            property bool isOpen: true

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
                        color: hoverHandler.hovered && entry.modelData.enabled ? Theme.palette.base02 : "transparent"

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

                        HoverHandler {
                            id: hoverHandler

                            acceptedDevices: PointerDevice.Mouse | PointerDevice.Stylus
                        }

                        MouseArea {
                            anchors.fill: parent
                            enabled: entry.modelData.enabled && entries.isOpen
                            cursorShape: Qt.PointingHandCursor

                            Accessible.role: Accessible.Button
                            Accessible.name: entry.modelData.hasChildren ? `${entry.modelData.text}, ${entry.expanded ? "expanded" : "collapsed"}` : entry.modelData.text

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
                                item.isOpen = Qt.binding(() => entry.expanded && entries.isOpen);
                            }
                        }
                    }
                }
            }
        }
    }
}
