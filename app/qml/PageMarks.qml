import QtQuick
import Seaglass

/// What lies around the text of a page: see `Page::Marks`. It stands where the
/// text begins, and behind it.
Item {
    id: marks

    required property var bars
    required property var codes
    required property var lines
    required property var signs
    required property real textSize

    Repeater {
        model: marks.bars
        delegate: Rectangle {
            required property var modelData

            x: modelData.x
            y: modelData.y
            width: modelData.width
            height: modelData.height
            color: Look.buttonHovered
        }
    }
    Repeater {
        model: marks.codes
        delegate: Rectangle {
            required property var modelData

            x: modelData.x
            y: modelData.y
            width: modelData.width
            height: modelData.height
            radius: Look.control
            color: Look.button
        }
    }
    Repeater {
        model: marks.lines
        delegate: Rectangle {
            required property var modelData

            x: modelData.x
            y: Math.round(modelData.y)
            width: modelData.width
            height: 1
            color: modelData.strong ? Look.dim : Look.buttonHovered
        }
    }
    Repeater {
        model: marks.signs
        delegate: Text {
            required property var modelData

            objectName: "itemSign"
            x: modelData.right ? modelData.x + 8 : modelData.x - 8 - width
            y: modelData.y
            height: modelData.height
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            color: Look.dim
            font.pointSize: marks.textSize
            // Its point stands on the far side of a number.
            text: (modelData.right ? "\u200f" : "") + modelData.text
        }
    }
}
