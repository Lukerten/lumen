import QtQuick
import "../core"
import "../core/Blocks.js" as Blocks

Item {
    id: root

    required property var names
    required property bool docked
    required property real moduleMaxWidth
    required property real maxWidth
    required property string monitorName

    readonly property var blocks: Blocks.normalizeAll(root.names, Theme.palette)
    readonly property bool hasContent: blocks.length > 0
    readonly property bool rtl: Qt.application.layoutDirection === Qt.RightToLeft

    implicitWidth: contentRow.implicitWidth
    implicitHeight: contentRow.implicitHeight
    width: Math.min(root.implicitWidth, root.maxWidth)
    height: root.implicitHeight

    function scrollBy(direction) {
        const distance = Math.max(80, root.width * 0.6) * direction;
        const movement = root.rtl ? -distance : distance;
        viewport.contentX = Math.max(0, Math.min(viewport.contentWidth - viewport.width, viewport.contentX + movement));
    }

    Flickable {
        id: viewport

        anchors.fill: parent
        contentWidth: contentRow.implicitWidth
        contentHeight: height
        interactive: contentWidth > width
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        LayoutMirroring.enabled: root.rtl
        LayoutMirroring.childrenInherit: true

        Row {
            id: contentRow

            spacing: Config.barSpacing

            Repeater {
                model: root.blocks

                delegate: Block {
                    required property var modelData

                    block: modelData
                    docked: root.docked
                    moduleMaxWidth: root.moduleMaxWidth
                    monitorName: root.monitorName
                }
            }
        }
    }

    SectionScrollButton {
        visible: viewport.interactive && viewport.contentX > 0
        atStart: true
        rtl: root.rtl
        accessibleName: "Scroll bar section toward its start"
        onClicked: root.scrollBy(-1)
    }

    SectionScrollButton {
        visible: viewport.interactive && viewport.contentX + viewport.width < viewport.contentWidth
        atStart: false
        rtl: root.rtl
        accessibleName: "Scroll bar section toward its end"
        onClicked: root.scrollBy(1)
    }
}
