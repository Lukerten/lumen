import QtQuick
import "../../core"

Text {
    id: root

    property string monitorName: ""
    property var style: ({})

    // Glyphs per application, matched against the player's desktop entry or identity.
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

    ClickArea {
        anchors.fill: parent
        moduleName: "current-player"
        rightBuiltIn: () => Player.cycle()
    }
}
