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
            picked(choices[next].value);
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
            model: picker.choices
            delegate: Rectangle {
                id: choice

                required property int index
                required property var modelData
                readonly property bool isPicked: index === picker.at

                objectName: "choice"
                width: label.implicitWidth + 24
                height: 28
                radius: Look.control - 2
                color: isPicked ? Look.focus : area.containsMouse ? Look.buttonHovered : "transparent"
                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.text
                Accessible.checkable: true
                Accessible.checked: isPicked
                Accessible.onPressAction: picker.picked(modelData.value)

                Text {
                    id: label

                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    color: choice.isPicked ? Look.inkOnFocus : Look.text
                    font.family: choice.modelData.family ?? Application.font.family
                    font.pixelSize: 15
                    text: choice.modelData.text
                }
                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        picker.forceActiveFocus();
                        if (!choice.isPicked)
                            picker.picked(choice.modelData.value);
                    }
                }
            }
        }
    }
}
