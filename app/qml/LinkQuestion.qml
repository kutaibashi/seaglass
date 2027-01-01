import QtQuick
import QtQuick.Layouts
import Seaglass

/// Asks before a link opens that leads to another address than the one it shows.
Rectangle {
    id: question

    /// The address, or empty while there is nothing to ask.
    required property string address

    signal answered(bool opens)

    function takeFocus() {
        cancel.forceActiveFocus();
    }

    LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
    LayoutMirroring.childrenInherit: true
    objectName: "linkQuestion"
    visible: address !== ""
    anchors.bottom: parent.bottom
    anchors.bottomMargin: 24
    anchors.horizontalCenter: parent.horizontalCenter
    width: parent.width - 48
    height: asked.implicitHeight + 32
    radius: Look.page
    color: Look.notice
    border.color: Look.edge
    Keys.onEscapePressed: answered(false)

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
    }
    ColumnLayout {
        id: asked

        anchors.fill: parent
        anchors.margins: 16
        spacing: 12

        Text {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignLeft
            color: Look.text
            font.weight: Font.DemiBold
            text: qsTr("This link leads to another address than the one it shows.")
        }
        Text {
            LayoutMirroring.enabled: false
            objectName: "linkAsked"
            Layout.fillWidth: true
            wrapMode: Text.WrapAnywhere
            maximumLineCount: 8
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignLeft
            textFormat: Text.PlainText
            color: Look.dim
            font.family: "IBM Plex Mono"
            text: question.address
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: 8

            Choice {
                id: cancel

                text: qsTr("Cancel")
                onClicked: question.answered(false)
            }
            Choice {
                objectName: "openLink"
                text: qsTr("Open")
                onClicked: question.answered(true)
            }
        }
    }
}
