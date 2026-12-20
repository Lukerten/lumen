import QtQuick
import "../../core"
import ".."

Column {
    id: root

    required property var panel
    required property var request
    signal cancelled
    signal confirmed

    readonly property int count: request?.items.length ?? 0
    readonly property string notificationCount: count + (count === 1 ? " notification" : " notifications")
    readonly property string appName: request?.name ?? ""

    spacing: panel.em * 0.7
    Accessible.role: Accessible.Dialog
    Accessible.name: heading.text
    Accessible.description: message.text + (appName ? " App: " + appName : "")
    Keys.onEscapePressed: root.cancelled()

    function focusCancel() {
        cancel.forceActiveFocus(Qt.TabFocusReason);
    }

    Text {
        id: heading

        width: parent.width
        text: root.appName ? "Clear group?" : "Clear all?"
        font.family: Config.fontFamily
        font.pixelSize: root.panel.em * 1.3
        font.bold: true
        color: root.panel.menuTextColor
        wrapMode: Text.Wrap
    }

    Text {
        id: message

        width: parent.width
        text: root.notificationCount + " will be cleared."
        font.family: Config.fontFamily
        font.pixelSize: root.panel.em
        color: root.panel.menuTextColor
        wrapMode: Text.Wrap
    }

    Text {
        visible: root.appName !== ""
        width: parent.width
        text: root.appName
        textFormat: Text.PlainText
        font.family: Config.fontFamily
        font.pixelSize: root.panel.em
        color: root.panel.menuTextColor
        wrapMode: Text.Wrap
        maximumLineCount: 2
        elide: Text.ElideRight
    }

    Flow {
        width: parent.width
        spacing: root.spacing

        NotificationButton {
            id: cancel

            panel: root.panel
            text: "Cancel"
            Accessible.description: root.Accessible.description
            KeyNavigation.tab: confirm
            KeyNavigation.backtab: confirm
            onClicked: root.cancelled()
        }

        NotificationButton {
            id: confirm

            panel: root.panel
            text: "Clear " + root.notificationCount
            KeyNavigation.tab: cancel
            KeyNavigation.backtab: cancel
            onClicked: root.confirmed()
        }
    }
}
