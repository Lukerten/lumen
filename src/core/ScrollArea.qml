import QtQuick

Item {
    id: root

    default property alias content: contentItem.data

    readonly property real contentHeight: {
        let height = Math.max(contentItem.implicitHeight, contentItem.childrenRect.height);
        for (let i = 0; i < contentItem.children.length; i++) {
            const child = contentItem.children[i];
            height = Math.max(height, child.y + Math.max(child.height, child.implicitHeight, child.childrenRect.height));
        }
        return height;
    }
    readonly property bool scrolling: root.contentHeight > root.height

    // Width belongs to the parent viewport; content never drives the menu wider.
    implicitWidth: 0
    implicitHeight: root.contentHeight
    clip: true

    Flickable {
        id: flickable

        anchors.fill: parent
        contentWidth: width
        contentHeight: root.contentHeight
        flickableDirection: Flickable.VerticalFlick
        boundsBehavior: Flickable.StopAtBounds
        interactive: root.scrolling
        clip: true

        Item {
            id: contentItem

            width: flickable.width
            height: root.contentHeight
        }
    }
}
