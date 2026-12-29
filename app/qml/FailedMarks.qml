import QtQuick
import Seaglass

/// A sign at the edge beside every command that failed. Resting on it tells the rest.
Item {
    id: marks

    required property TerminalView view
    /// Where the first row is.
    required property real firstRow

    Repeater {
        model: marks.view.failed
        delegate: Item {
            id: mark

            required property var modelData

            objectName: "failedMark"
            width: marks.width
            height: marks.view.cellSize.height
            y: marks.firstRow + (modelData.row - marks.view.rowsAbove) * height
            visible: y > -height / 2 && y + height / 2 < marks.height
            Accessible.role: Accessible.StaticText
            Accessible.name: tip.text

            StateSign {
                anchors.centerIn: parent
                scale: 0.6
                state_: Workspace.State.Failed
                colour: Look.failed
            }
            HoverHandler {
                id: over
            }
            Tip {
                id: tip

                objectName: "failedTip"
                visible: over.hovered
                anchors.left: parent.right
                anchors.leftMargin: 6
                anchors.verticalCenter: parent.verticalCenter
                text: mark.modelData.words
            }
        }
    }
}
