import QtQuick

MouseArea {
    id: root

    required property string moduleName
    property string accessibleName: root.moduleName

    property var leftBuiltIn: null
    property var middleBuiltIn: null
    property var rightBuiltIn: null

    readonly property bool hasAction: root.leftBuiltIn !== null || root.middleBuiltIn !== null || root.rightBuiltIn !== null || ["left", "middle", "right"].some(button => Config.moduleOption(root.moduleName, "click-" + button) !== null)

    acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
    enabled: root.hasAction

    Accessible.role: Accessible.Button
    Accessible.name: root.accessibleName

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
