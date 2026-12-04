import QtQuick

QtObject {
    readonly property string docked: "docked"
    readonly property string floating: "floating"
    readonly property string automatic: "automatic"

    property var modes: ({})

    function modeOf(monitorName) {
        return modes[monitorName] ?? automatic;
    }

    function isDocked(monitorName, autoDocked) {
        const mode = modeOf(monitorName);
        return mode === docked || (mode === automatic && autoDocked);
    }

    function setMode(monitorName, mode) {
        modes = Object.assign({}, modes, {
            [monitorName]: mode
        });
    }
}
