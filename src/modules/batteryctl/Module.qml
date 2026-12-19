import QtQuick
import Quickshell.Services.UPower
import "../../core"

Item {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property real em: root.style.pixelSize ?? 16

    readonly property var device: UPower.displayDevice
    readonly property bool available: !!root.device?.ready && !!root.device?.isLaptopBattery && typeof root.device.percentage === "number" && isFinite(root.device.percentage)
    readonly property int percentage: root.available ? Math.max(0, Math.min(100, Math.round(root.device.percentage * 100))) : 0
    readonly property bool charging: root.available && root.device.state === UPowerDeviceState.Charging
    readonly property bool full: root.available && !UPower.onBattery && root.percentage >= 99
    readonly property color iconColor: {
        if (root.available && UPower.onBattery && root.percentage <= 10)
            return root.slotColor("color-critical");
        if (root.available && UPower.onBattery && root.percentage <= 20)
            return root.slotColor("color-low");
        if (root.charging)
            return root.slotColor("color-charging");
        return root.style.color;
    }

    function slotColor(option): color {
        const slot = Config.moduleOption("batteryctl", option) ?? "";
        return slot === "" ? root.style.color : Theme.palette[slot];
    }
    readonly property string icon: {
        if (root.full)
            return "󰂅";
        if (root.charging)
            return ["󰢜", "󰂆", "󰂇", "󰂈", "󰢝", "󰂉", "󰢞", "󰂊", "󰂋", "󰂅"][Math.min(9, Math.floor(root.percentage / 10))];
        if (!UPower.onBattery)
            return "";
        return ["󰁺", "󰁻", "󰁼", "󰁽", "󰁾", "󰁿", "󰂀", "󰂁", "󰂂", "󰁹"][Math.min(9, Math.floor(root.percentage / 10))];
    }

    width: available ? Math.max(content.width, 24) : 0
    height: Math.max(content.height, 24)
    visible: root.available

    Row {
        id: content

        anchors.centerIn: parent
        spacing: Math.round(root.em / 3)

        Text {
            text: root.icon
            font.family: root.style.family
            font.pixelSize: root.style.pixelSize
            color: root.iconColor
        }

        Text {
            id: percentText

            width: metrics.advanceWidth
            horizontalAlignment: Text.AlignRight
            text: `${root.percentage}%`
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
        moduleName: "batteryctl"
        accessibleName: `Battery ${root.percentage}%${root.charging ? ", charging" : ""}`
    }
}
