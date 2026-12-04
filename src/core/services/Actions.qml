pragma Singleton

import QtQuick
import Quickshell.Io

QtObject {
    id: root

    readonly property Component process: Component {
        Process {
            property string script: ""

            command: ["bash", "-c", script]
            running: true
            onExited: destroy()
        }
    }

    function run(action) {
        if (action === null || action === undefined)
            return;
        root.process.createObject(root, {
            script: action
        });
    }

    function runOr(action, builtIn) {
        if (action !== null && action !== undefined)
            run(action);
        else if (builtIn)
            builtIn();
    }
}
