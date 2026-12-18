import QtQuick

Item {
    id: root

    required property var flickable
    required property color fadeColor
    property real fadeHeight: 24

    readonly property bool hasOverflow: root.flickable && root.flickable.contentHeight > root.flickable.height + 1
    readonly property bool showTopFade: root.hasOverflow && root.flickable.contentY > 1
    readonly property bool showBottomFade: root.hasOverflow && root.flickable.contentY < root.flickable.contentHeight - root.flickable.height - 1

    Rectangle {
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: Math.min(root.fadeHeight, parent.height)
        visible: root.showTopFade
        gradient: Gradient {
            GradientStop {
                position: 0
                color: root.fadeColor
            }
            GradientStop {
                position: 0.72
                color: Qt.alpha(root.fadeColor, 0.65)
            }
            GradientStop {
                position: 1
                color: Qt.alpha(root.fadeColor, 0)
            }
        }
    }

    Rectangle {
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        height: Math.min(root.fadeHeight, parent.height)
        visible: root.showBottomFade
        gradient: Gradient {
            GradientStop {
                position: 0
                color: Qt.alpha(root.fadeColor, 0)
            }
            GradientStop {
                position: 0.28
                color: Qt.alpha(root.fadeColor, 0.65)
            }
            GradientStop {
                position: 1
                color: root.fadeColor
            }
        }
    }
}
