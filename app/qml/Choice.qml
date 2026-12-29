import QtQuick
import QtQuick.Templates as T
import Seaglass

/// A button with a word on it, and the keys that do the same.
T.Button {
    id: choice

    property bool strong: false
    property string keys

    implicitWidth: words.implicitWidth + leftPadding + rightPadding + 32
    implicitHeight: 36
    Accessible.name: text
    Accessible.description: keys
    Keys.onReturnPressed: click()
    Keys.onEnterPressed: click()
    background: Rectangle {
        radius: Look.control
        color: choice.strong ? Look.focus : choice.hovered ? Look.buttonHovered : Look.button
        border.width: choice.visualFocus || choice.activeFocus ? 2 : 0
        border.color: choice.strong ? Look.text : Look.focus
    }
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
