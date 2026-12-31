import QtQuick
import QtQuick.Layouts
import Seaglass

/// Offers what ran in a session before the terminal was closed. Typing puts it away.
Rectangle {
    id: offer

    required property TerminalView view
    readonly property bool talks: view.offer === TerminalView.Offer.Conversation

    objectName: "offer"
    visible: view.offer !== TerminalView.Offer.Nothing && !view.offersFix
    width: Math.min(parent.width - 48, 640)
    implicitHeight: content.implicitHeight + 24
    radius: Look.page
    color: Look.notice
    border.color: Look.edge

    HoverHandler {
        cursorShape: Qt.ArrowCursor
    }
    GridLayout {
        id: content

        anchors.fill: parent
        anchors.margins: 12
        anchors.leftMargin: 18
        anchors.rightMargin: 18
        // Beside another session the buttons stand below the words.
        columns: offer.width < 560 ? 1 : 2
        columnSpacing: 12
        rowSpacing: 10

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            Text {
                objectName: "offerTitle"
                Layout.fillWidth: true
                color: Look.text
                font.weight: Font.DemiBold
                elide: Text.ElideRight
                text: offer.talks ? qsTr("Resume this conversation") : qsTr("Run this again")
            }
            Text {
                objectName: "offerText"
                Layout.fillWidth: true
                visible: text !== ""
                color: Look.dim
                font.family: offer.talks ? Application.font.family : "IBM Plex Mono"
                // All of it, because Enter runs all of it.
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                // A command reads from the left in any language.
                horizontalAlignment: offer.talks ? undefined : Text.AlignLeft
                text: offer.view.offerText
            }
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: 12

            Choice {
                objectName: "dismissOffer"
                focusPolicy: Qt.NoFocus
                text: qsTr("No")
                keys: "Esc"
                onClicked: offer.view.takeOffer(false)
            }
            Choice {
                objectName: "acceptOffer"
                focusPolicy: Qt.NoFocus
                strong: true
                text: offer.talks ? qsTr("Resume") : qsTr("Run")
                keys: "Enter"
                onClicked: offer.view.takeOffer(true)
            }
        }
    }
}
