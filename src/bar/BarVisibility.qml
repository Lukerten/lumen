import QtQuick

QtObject {
    property var hiddenNames: ({})

    function isHidden(monitorName) {
        return hiddenNames[monitorName] === true;
    }

    function setHidden(monitorName, hidden) {
        hiddenNames = Object.assign({}, hiddenNames, {
            [monitorName]: hidden
        });
    }
}
