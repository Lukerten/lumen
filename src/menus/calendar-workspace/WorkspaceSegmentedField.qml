import QtQuick
import "../../core"

Column {
    id: root

    required property var palette
    property string kind: "date"
    property string label
    property int focusedIndex: -1
    property var parts: root.segments.map(() => "")
    readonly property real em: Config.fontSizeMedium
    readonly property bool isTime: root.kind === "time"
    readonly property bool hasFocus: root.focusedIndex >= 0
    readonly property string separator: root.isTime ? ":" : "."
    readonly property var segments: root.isTime ? [
        {
            size: 2,
            placeholder: "hh",
            min: 0,
            max: 23,
            step: 1
        },
        {
            size: 2,
            placeholder: "mm",
            min: 0,
            max: 59,
            step: 5
        }
    ] : [
        {
            size: 2,
            placeholder: "dd",
            min: 1,
            max: 31,
            step: 1
        },
        {
            size: 2,
            placeholder: "mm",
            min: 1,
            max: 12,
            step: 1
        },
        {
            size: 4,
            placeholder: "yyyy",
            min: 1900,
            max: 2199,
            step: 1
        }
    ]
    readonly property bool complete: root.parts.every((part, index) => part.length === root.segments[index]?.size)
    readonly property string value: root.complete ? root.isoOf(root.parts) : ""
    readonly property bool invalid: root.complete ? root.value === "" : !root.hasFocus && root.parts.some(part => part.length > 0)
    readonly property string weekday: !root.isTime && root.value ? Qt.formatDate(new Date(root.value + "T12:00:00"), "ddd") : ""

    signal edited

    spacing: root.em * 0.25

    function isoOf(parts) {
        const n = parts.map(Number);
        if (root.isTime)
            return n[0] <= 23 && n[1] <= 59 ? parts[0] + ":" + parts[1] : "";
        const date = new Date(n[2], n[1] - 1, n[0], 12);
        const real = date.getFullYear() === n[2] && date.getMonth() === n[1] - 1 && date.getDate() === n[0];
        return real ? parts[2] + "-" + parts[1] + "-" + parts[0] : "";
    }

    function inputAt(index) {
        return segmentRepeater.itemAt(index)?.input ?? null;
    }

    function setPart(index, text) {
        const parts = root.parts.slice();
        parts[index] = text;
        root.parts = parts;
    }

    function setValue(iso) {
        let parts = root.segments.map(() => "");
        if (root.isTime && /^\d{2}:\d{2}$/.test(iso ?? ""))
            parts = [iso.slice(0, 2), iso.slice(3, 5)];
        else if (!root.isTime && /^\d{4}-\d{2}-\d{2}$/.test(iso ?? ""))
            parts = [iso.slice(8, 10), iso.slice(5, 7), iso.slice(0, 4)];
        parts.forEach((part, index) => {
            const input = root.inputAt(index);
            if (input)
                input.text = part;
        });
    }

    function focusSegment(index, mode) {
        const input = root.inputAt(index);
        if (!input)
            return;
        input.forceActiveFocus();
        if (mode !== "select")
            input.cursorPosition = mode === "start" ? 0 : input.text.length;
    }

    function focusFirstOpen() {
        for (let i = 0; i < root.segments.length; i++) {
            if ((root.inputAt(i)?.text.length ?? 0) < root.segments[i].size) {
                root.focusSegment(i, "end");
                return;
            }
        }
        root.focusSegment(0, "select");
    }

    function advance(index) {
        if (index < root.segments.length - 1) {
            root.focusSegment(index + 1, "select");
            return;
        }
        const next = root.inputAt(index)?.nextItemInFocusChain(true);
        if (next)
            next.forceActiveFocus();
    }

    function normalize(index) {
        const input = root.inputAt(index);
        const segment = root.segments[index];
        if (!input || !input.text)
            return false;
        if (segment.size === 2 && input.text.length === 1)
            input.text = "0" + input.text;
        else if (segment.size === 4 && input.text.length === 2)
            input.text = "20" + input.text;
        else
            return false;
        return true;
    }

    function step(index, direction) {
        const input = root.inputAt(index);
        const segment = root.segments[index];
        if (!input)
            return;
        let n;
        if (input.text === "") {
            const now = new Date();
            n = root.isTime ? [now.getHours(), 0][index] : [now.getDate(), now.getMonth() + 1, now.getFullYear()][index];
        } else {
            n = Number(input.text);
            n = direction > 0 ? Math.floor(n / segment.step) * segment.step + segment.step : Math.ceil(n / segment.step) * segment.step - segment.step;
        }
        if (segment.size === 4) {
            n = Math.max(segment.min, Math.min(segment.max, n));
        } else {
            const range = segment.max - segment.min + 1;
            n = ((n - segment.min) % range + range) % range + segment.min;
        }
        input.text = String(n).padStart(segment.size, "0");
        input.selectAll();
        root.edited();
    }

    TextMetrics {
        id: digitMetrics
        font.family: Config.fontFamily
        font.pixelSize: root.em * 0.78
        text: "0"
    }

    Text {
        text: root.label
        color: root.palette.menuAltColor
        font.family: Config.fontFamily
        font.pixelSize: root.em * 0.78
    }

    Rectangle {
        width: root.width
        height: root.em * 2.5
        radius: Config.barRounding * 0.5
        color: root.palette.menuSurfaceColor
        border.color: root.invalid ? Theme.palette.base08 : root.hasFocus ? root.palette.menuAccentColor : root.palette.menuAltSurfaceColor
        Behavior on border.color {
            ColorAnimation {
                duration: 120
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.IBeamCursor
            onClicked: root.focusFirstOpen()
        }

        Row {
            id: segmentRow
            anchors.left: parent.left
            anchors.leftMargin: root.em * 0.6
            anchors.verticalCenter: parent.verticalCenter

            Repeater {
                id: segmentRepeater
                model: root.segments

                delegate: Row {
                    id: segment

                    required property var modelData
                    required property int index
                    property alias input: segmentInput

                    Text {
                        visible: segment.index > 0
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.separator
                        color: root.palette.menuAltColor
                        font.family: Config.fontFamily
                        font.pixelSize: root.em * 0.78
                        leftPadding: root.em * 0.08
                        rightPadding: root.em * 0.08
                    }

                    Item {
                        width: Math.max(digitMetrics.advanceWidth * segment.modelData.size, placeholderText.implicitWidth) + root.em * 0.1
                        height: root.em * 1.5

                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: -root.em * 0.05
                            radius: Config.barRounding * 0.25
                            color: Qt.alpha(root.palette.menuAccentColor, 0.14)
                            visible: segmentInput.activeFocus
                        }

                        Text {
                            id: placeholderText
                            anchors.centerIn: parent
                            visible: segmentInput.text === ""
                            text: segment.modelData.placeholder
                            color: Qt.alpha(root.palette.menuAltColor, 0.6)
                            font.family: Config.fontFamily
                            font.pixelSize: root.em * 0.78
                        }

                        TextInput {
                            id: segmentInput
                            anchors.fill: parent
                            horizontalAlignment: TextInput.AlignHCenter
                            verticalAlignment: TextInput.AlignVCenter
                            color: root.palette.menuTextColor
                            selectionColor: Qt.alpha(root.palette.menuAccentColor, 0.35)
                            selectedTextColor: root.palette.menuTextColor
                            font.family: Config.fontFamily
                            font.pixelSize: root.em * 0.78
                            maximumLength: segment.modelData.size
                            inputMethodHints: Qt.ImhDigitsOnly
                            activeFocusOnTab: true
                            validator: RegularExpressionValidator {
                                regularExpression: /[0-9]*/
                            }

                            onTextChanged: root.setPart(segment.index, segmentInput.text)

                            onTextEdited: {
                                const size = segment.modelData.size;
                                const leadDigitOnly = size === 2 && segmentInput.text.length === 1 && Number(segmentInput.text) * 10 > segment.modelData.max;
                                if (leadDigitOnly)
                                    segmentInput.text = "0" + segmentInput.text;
                                if (segmentInput.text.length === size)
                                    root.advance(segment.index);
                                root.edited();
                            }

                            onActiveFocusChanged: {
                                if (segmentInput.activeFocus) {
                                    root.focusedIndex = segment.index;
                                    segmentInput.selectAll();
                                    return;
                                }
                                if (root.focusedIndex === segment.index)
                                    root.focusedIndex = -1;
                                if (root.normalize(segment.index))
                                    root.edited();
                            }

                            Keys.onPressed: event => {
                                const last = root.segments.length - 1;
                                const atStart = segmentInput.cursorPosition === 0 && segmentInput.selectedText === "";
                                const atEnd = segmentInput.cursorPosition === segmentInput.text.length;
                                if (event.key === Qt.Key_Backspace && atStart && segment.index > 0) {
                                    const previous = root.inputAt(segment.index - 1);
                                    previous.text = previous.text.slice(0, -1);
                                    root.focusSegment(segment.index - 1, "end");
                                    root.edited();
                                    event.accepted = true;
                                } else if (event.key === Qt.Key_Left && atStart && segment.index > 0) {
                                    root.focusSegment(segment.index - 1, "end");
                                    event.accepted = true;
                                } else if (event.key === Qt.Key_Right && atEnd && segment.index < last) {
                                    root.focusSegment(segment.index + 1, "start");
                                    event.accepted = true;
                                } else if (event.key === Qt.Key_Up || event.key === Qt.Key_Down) {
                                    root.step(segment.index, event.key === Qt.Key_Up ? 1 : -1);
                                    event.accepted = true;
                                } else if ([".", ":", "/", "-", ",", " "].includes(event.text)) {
                                    if (segmentInput.text !== "") {
                                        root.normalize(segment.index);
                                        root.advance(segment.index);
                                    }
                                    event.accepted = true;
                                }
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.IBeamCursor
                            onPressed: segmentInput.forceActiveFocus()
                            onWheel: wheel => {
                                if (!segmentInput.activeFocus) {
                                    wheel.accepted = false;
                                    return;
                                }
                                root.step(segment.index, wheel.angleDelta.y > 0 ? 1 : -1);
                            }
                        }
                    }
                }
            }
        }

        Text {
            anchors.right: parent.right
            anchors.rightMargin: root.em * 0.6
            anchors.verticalCenter: parent.verticalCenter
            visible: root.weekday !== "" && x > segmentRow.x + segmentRow.width + root.em * 0.4
            text: root.weekday
            color: root.palette.menuAltColor
            font.family: Config.fontFamily
            font.pixelSize: root.em * 0.72
        }
    }
}
