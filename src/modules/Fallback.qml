import QtQuick

Text {
    id: root

    required property var style
    property string monitorName: ""

    font.family: style.family
    font.pixelSize: style.pixelSize
    color: style.color
    elide: Text.ElideRight
    width: Math.min(metrics.advanceWidth, style.maxWidth)

    TextMetrics {
        id: metrics

        font: root.font
        text: root.text
    }
}
