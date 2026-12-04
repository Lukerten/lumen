import QtQuick
import Quickshell.Networking
import "../../core"

Text {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property var connected: Networking.devices.values.find(device => device.connected) ?? null
    readonly property bool limited: Networking.connectivity === NetworkConnectivity.Limited || Networking.connectivity === NetworkConnectivity.Portal
    readonly property string state: {
        if (root.connected === null)
            return Networking.wifiEnabled ? "none" : "off";
        if (root.limited)
            return "limited";
        return root.connected.type === DeviceType.Wired ? "ethernet" : "wifi";
    }

    readonly property var glyphs: ({
            wifi: "󰖩",
            ethernet: "󰈀",
            limited: "󰀦",
            none: "󰌙",
            off: "󰖪"
        })

    text: root.glyphs[root.state]
    font.family: root.style.family
    font.pixelSize: root.style.pixelSize
    color: root.style.color

    ClickArea {
        anchors.fill: parent
        moduleName: "network"
    }
}
