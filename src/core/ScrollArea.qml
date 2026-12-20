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

    implicitWidth: 0
    implicitHeight: root.contentHeight
    clip: true

    function scrollTo(position) {
        flickable.cancelFlick();
        flickable.contentY = Math.max(0, Math.min(position, root.contentHeight - flickable.height));
    }

    function scrollBy(distance) {
        root.scrollTo(flickable.contentY + distance);
    }

    function reveal(item) {
        const top = item.mapToItem(contentItem, 0, 0).y;
        const bottom = top + item.height;
        if (top < flickable.contentY || item.height > flickable.height)
            root.scrollTo(top);
        else if (bottom > flickable.contentY + flickable.height)
            root.scrollTo(bottom - flickable.height);
    }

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
