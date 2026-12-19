import QtQuick
import "../../core"

Text {
    id: root

    property string monitorName: ""
    property var style: ({})

    readonly property var glyphs: ({
            spotify: "󰓇",
            firefox: "󰈹",
            chromium: "󰊯",
            mpv: "󰐹"
        })

    function glyphFor(player): string {
        if (!player)
            return "󰝛";

        const key = Player.keyOf(player);
        const match = Object.keys(root.glyphs).find(name => key.includes(name));
        return match ? root.glyphs[match] : "󰝚";
    }

    text: root.glyphFor(Player.player)
    font.family: root.style.family
    font.pixelSize: root.style.pixelSize
    color: root.style.color
    width: Math.max(implicitWidth, 24)
    height: Math.max(implicitHeight, 24)
    verticalAlignment: Text.AlignVCenter

    ClickArea {
        anchors.fill: parent
        moduleName: "current-player"
        accessibleName: Player.player ? `Current player: ${Player.keyOf(Player.player)}` : "No active player"
        rightBuiltIn: () => Player.cycle()
    }
}
