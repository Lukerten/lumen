import QtQuick
import "../core"
import "../modules"

Item {
    id: root

    required property var block
    required property bool docked
    required property real moduleMaxWidth
    required property string monitorName

    readonly property bool swapColors: root.docked && root.block.reverseColors
    property color backgroundColor: root.swapColors ? slotColor(root.block.color, Theme.barColor) : slotColor(root.block.background, Theme.barBackground)
    property color textColor: root.swapColors ? slotColor(root.block.background, Theme.barBackground) : slotColor(root.block.color, Theme.barColor)

    // Animating the block's colours animates the modules too: their style is bound to textColor.
    Behavior on backgroundColor {
        ColorAnimation {
            duration: Motion.duration
            easing.type: Motion.easing
        }
    }

    Behavior on textColor {
        ColorAnimation {
            duration: Motion.duration
            easing.type: Motion.easing
        }
    }
    readonly property var textStyle: ({
            family: root.valueOr(root.block.fontFamily, Config.fontFamily),
            pixelSize: root.sizeOf(root.block.fontSize),
            color: root.textColor,
            maxWidth: root.moduleMaxWidth
        })

    readonly property real innerPadding: root.valueOr(root.block.innerPadding, Config.barInnerPadding)
    readonly property real outerPadding: root.valueOr(root.block.outerPadding, Config.barOuterPadding)

    implicitWidth: cells.implicitWidth + 2 * root.outerPadding
    implicitHeight: Config.barHeight

    function valueOr(value, fallback) {
        return value === null ? fallback : value;
    }

    function sizeOf(size) {
        if (size === null || size === "medium")
            return Config.fontSizeMedium;
        if (size === "small")
            return Config.fontSizeSmall;
        if (size === "large")
            return Config.fontSizeLarge;
        return size;
    }

    function slotColor(slot, fallback) {
        return slot === null ? fallback : Theme.palette[slot];
    }

    BlockBackground {
        anchors.fill: parent
        docked: root.docked
        blockColor: root.backgroundColor
    }

    Row {
        id: cells

        x: root.outerPadding

        Repeater {
            id: moduleRepeater

            model: root.block.modules

            delegate: Item {
                id: cell

                required property string modelData
                required property int index

                readonly property bool moduleVisible: moduleView.item ? moduleView.item.visible : true
                readonly property bool hasVisibleBefore: {
                    for (let i = 0; i < cell.index; i++) {
                        const previous = moduleRepeater.itemAt(i);
                        if (previous && previous.moduleVisible)
                            return true;
                    }
                    return false;
                }
                readonly property string separatorText: cell.moduleVisible && cell.hasVisibleBefore ? root.block.separator : ""
                readonly property real moduleX: separator.implicitWidth + root.innerPadding

                implicitWidth: cell.moduleVisible ? moduleX + (moduleView.item ? moduleView.item.width : 0) + root.innerPadding : 0
                implicitHeight: Config.barHeight

                Text {
                    id: separator

                    text: cell.separatorText
                    font.family: root.textStyle.family
                    font.pixelSize: root.textStyle.pixelSize
                    color: root.textStyle.color
                    anchors.verticalCenter: parent.verticalCenter
                }

                Module {
                    id: moduleView

                    name: cell.modelData
                    style: root.textStyle
                    monitorName: root.monitorName
                    x: cell.moduleX
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }
    }
}
