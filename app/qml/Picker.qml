pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// One of a few. The keyboard reaches it as one thing, and Left and Right choose.
Rectangle {
    id: picker

    required property string name
    /// What there is: `value`, `text` and perhaps `family`, the font of the word.
    required property var choices
    required property var value

    readonly property int at: choices.findIndex(choice => choice.value === value)
    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft

    signal picked(var value)

    function step(places: int) {
        const next = Math.max(0, Math.min(choices.length - 1, at + places));
        if (next !== at)
            pick(choices[next].value);
    }
    /// The mark goes over only when somebody chose, and not when the window changes.
    function pick(value: var) {
        goes.restart();
        picked(value);
    }

    Timer {
        id: goes

        interval: 250
    }
    Rectangle {
        id: mark

        readonly property Item chosen: buttons.count > 0 ? buttons.itemAt(picker.at) : null

        // The row is made anew in another language.
        x: row.x + (chosen?.x ?? 0)
        y: row.y
        width: chosen?.width ?? 0
        height: 28
        visible: chosen !== null
        radius: Look.control - 2
        color: Look.focus

        Behavior on x {
            enabled: Look.moves && goes.running

            NumberAnimation {
                duration: 170
                easing.type: Easing.OutCubic
            }
        }
        Behavior on width {
            enabled: Look.moves && goes.running

            NumberAnimation {
                duration: 170
                easing.type: Easing.OutCubic
            }
        }
    }

    implicitWidth: row.implicitWidth + 6
    implicitHeight: 34
    radius: Look.control
    color: Look.button
    border.width: activeFocus ? 2 : 0
    border.color: Look.focus
    Accessible.role: Accessible.ComboBox
    Accessible.name: name + ": " + (at >= 0 ? choices[at].text : "")
    Accessible.focusable: true
    Accessible.focused: activeFocus
    Accessible.onIncreaseAction: step(1)
    Accessible.onDecreaseAction: step(-1)
    Keys.onLeftPressed: step(fromRight ? 1 : -1)
    Keys.onRightPressed: step(fromRight ? -1 : 1)

    Row {
        id: row

        anchors.centerIn: parent

        Repeater {
            id: buttons

            model: picker.choices
            delegate: Ground {
                id: choice

                required property int index
                required property var modelData
                readonly property bool isPicked: index === picker.at

                objectName: "choice"
                width: label.implicitWidth + 24
                height: 28
                radius: Look.control - 2
                over: area.containsMouse && !isPicked
                ink: Look.buttonHovered
                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.text
                Accessible.checkable: true
                Accessible.checked: isPicked
                Accessible.onPressAction: picker.pick(modelData.value)

                Text {
                    id: label

                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    color: choice.isPicked ? Look.inkOnFocus : Look.text
                    font.family: choice.modelData.family ?? Application.font.family
                    font.pixelSize: 15
                    text: choice.modelData.text

                    Behavior on color {
                        enabled: Look.moves && goes.running

                        ColorAnimation {
                            duration: 170
                        }
                    }
                }
                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        picker.forceActiveFocus();
                        if (!choice.isPicked)
                            picker.pick(choice.modelData.value);
                    }
                }
            }
        }
    }
}
