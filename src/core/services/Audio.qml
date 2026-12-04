pragma Singleton

import QtQuick
import Quickshell.Services.Pipewire

QtObject {
    id: root

    readonly property var sink: Pipewire.defaultAudioSink
    readonly property var source: Pipewire.defaultAudioSource
    readonly property bool sinkAvailable: !!root.sink?.ready && !!root.sink?.audio
    readonly property bool sourceAvailable: !!root.source?.ready && !!root.source?.audio
    readonly property bool sinkMuted: root.sinkAvailable && root.sink.audio.muted
    readonly property bool sourceMuted: root.sourceAvailable && root.source.audio.muted
    readonly property int sinkPercent: root.sinkMuted ? 0 : root.percent(root.sink?.audio?.volume)
    readonly property int sourcePercent: root.sourceMuted ? 0 : root.percent(root.source?.audio?.volume)

    function percent(volume): int {
        if (typeof volume !== "number" || !isFinite(volume))
            return 0;

        return Math.max(0, Math.round(volume * 100));
    }

    // Default devices can temporarily disappear while PipeWire switches routes.
    // PipeWire nodes expose audio state only while a tracker keeps them bound.
    readonly property var deviceTracker: PwObjectTracker {
        objects: [root.sink, root.source].filter(node => node !== null && node !== undefined)
    }
}
