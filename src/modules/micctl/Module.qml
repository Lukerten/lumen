import QtQuick
import "../../core"

Item {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property real em: root.style.pixelSize ?? 16

    width: content.width
    height: content.height

    Row {
        id: content

        spacing: Math.round(root.em / 3)

        Text {
            text: Audio.sourceMuted ? "󰍭" : "󰍬"
            font.family: root.style.family
            font.pixelSize: root.style.pixelSize
            color: Audio.sourceMuted ? Theme.palette.base08 : root.style.color
        }

        Text {
            id: percentText

            width: metrics.advanceWidth
            horizontalAlignment: Text.AlignRight
            text: Audio.sourceAvailable ? `${Audio.sourcePercent}%` : "--"
            font.family: root.style.family
            font.pixelSize: root.style.pixelSize
            color: root.style.color

            TextMetrics {
                id: metrics

                font: percentText.font
                text: "100%"
            }
        }
    }

    ClickArea {
        anchors.fill: parent
        moduleName: "micctl"
    }
}
