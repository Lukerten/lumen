pragma Singleton

import QtQuick
import Quickshell.Services.Mpris

QtObject {
    id: root

    // Which player the user picked by cycling; empty means "let the service choose".
    property string selectedKey: ""

    readonly property var players: root.uniquePlayers(root.realPlayers(Mpris.players.values))
    readonly property var player: root.players.find(player => root.keyOf(player) === root.selectedKey) ?? root.pick(root.players)
    readonly property string text: root.formatPlayer(root.player)

    function keyOf(player): string {
        return String(player.desktopEntry || player.identity || player.dbusName).toLowerCase();
    }

    // playerctld re-publishes the players it controls; the real ones are listed already.
    function realPlayers(players): var {
        return players.filter(player => !String(player.dbusName).includes("playerctld"));
    }

    function uniquePlayers(players): var {
        const unique = [];
        const indexes = ({});

        for (const player of players) {
            const key = root.keyOf(player);
            const index = indexes[key];

            if (index === undefined) {
                indexes[key] = unique.length;
                unique.push(player);
            } else if (player.isPlaying && !unique[index].isPlaying) {
                unique[index] = player;
            }
        }

        return unique;
    }

    function pick(players): var {
        return players.find(player => player.isPlaying) ?? players[0] ?? null;
    }

    function togglePlaying(): void {
        root.player?.togglePlaying();
    }

    function next(): void {
        root.player?.next();
    }

    function cycle(): void {
        const list = root.players;
        if (list.length < 2)
            return;

        const index = list.indexOf(root.player);
        root.selectedKey = root.keyOf(list[(index + 1) % list.length]);
    }

    function formatPlayer(player): string {
        if (!player || !player.trackTitle)
            return "";

        return player.trackArtist ? `${player.trackTitle} · ${player.trackArtist}` : player.trackTitle;
    }
}
