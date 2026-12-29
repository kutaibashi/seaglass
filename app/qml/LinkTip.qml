import QtQuick
import Seaglass

/// Where the link under the mouse leads, before anybody clicks it.
Rectangle {
    id: tip

    required property TerminalView view
    readonly property string address: view.pointedAddress

    objectName: "linkTip"
    visible: address !== ""
    width: Math.min(line.implicitWidth, parent.width - 48) + 24
    height: line.implicitHeight + 14
    radius: Look.control
    color: Look.notice
    border.color: Look.rim

    Row {
        id: line

        anchors.left: parent.left
        anchors.leftMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        spacing: 12

        Text {
            objectName: "linkAddress"
            width: Math.min(implicitWidth, tip.parent.width - 72 - (how.visible ? how.width + 12 : 0))
            elide: Text.ElideMiddle
            textFormat: Text.PlainText
            // An address is read from the left, whatever is in it.
            horizontalAlignment: Text.AlignLeft
            color: Look.text
            text: tip.address
        }
        Text {
            id: how

            visible: tip.parent.width > 520
            color: Look.dim
            text: qsTr("Ctrl and a click open it")
        }
    }
}
