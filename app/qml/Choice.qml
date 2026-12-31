import QtQuick
import QtQuick.Templates as T
import Seaglass

/// A button with a word on it, and the keys that do the same.
T.Button {
    id: choice

    property bool strong: false
    property string keys
    /// The room at both sides of the word together.
    property real around: 32

    implicitWidth: words.implicitWidth + leftPadding + rightPadding + around
    implicitHeight: 36
    Accessible.name: text
    Accessible.description: keys
    Keys.onReturnPressed: click()
    Keys.onEnterPressed: click()
    background: Ground {
        over: choice.hovered
        down: choice.pressed
        base: choice.strong ? Look.focus : Look.button
        ink: choice.strong ? Look.inkOnFocus : Look.buttonHovered
        light: choice.strong ? 0.12 : 1
        // Under a press it goes back a little.
        deep: choice.strong ? 0.22 : 0.4
        border.width: choice.visualFocus || choice.activeFocus ? 2 : 0
        border.color: choice.strong ? Look.text : Look.focus
    }

    Hand {}
    contentItem: Item {
        Row {
            id: words

            anchors.centerIn: parent
            spacing: 10

            Text {
                id: label

                text: choice.text
                textFormat: Text.PlainText
                color: choice.strong ? Look.inkOnFocus : Look.text
            }
            Text {
                objectName: "keys"
                anchors.baseline: label.baseline
                visible: text !== ""
                text: choice.keys
                textFormat: Text.PlainText
                color: choice.strong ? Look.inkOnFocus : Look.dim
                font.pixelSize: 14
            }
        }
    }
}
