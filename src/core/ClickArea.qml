import QtQuick

MouseArea {
    id: root

    required property string moduleName

    // Built-in behaviour per button, used only when the config sets no action.
    property var leftBuiltIn: null
    property var middleBuiltIn: null
    property var rightBuiltIn: null

    acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton

    onClicked: mouse => {
        if (mouse.button === Qt.LeftButton)
            root.dispatch("left", root.leftBuiltIn);
        else if (mouse.button === Qt.MiddleButton)
            root.dispatch("middle", root.middleBuiltIn);
        else
            root.dispatch("right", root.rightBuiltIn);
    }

    function dispatch(button, builtIn) {
        Actions.runOr(Config.moduleOption(root.moduleName, "click-" + button), builtIn);
    }
}
