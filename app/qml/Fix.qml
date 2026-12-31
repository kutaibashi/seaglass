import QtQuick
import Seaglass

/// Says below the prompt what could help after a common mistake. It is put at
/// the prompt, and never run.
Rectangle {
    id: fix

    required property TerminalView view
    /// As it stands on the key in any language.
    readonly property string shortcut: "Tab"

    objectName: "fix"
    visible: view.offersFix
    implicitWidth: row.implicitWidth + 24
    implicitHeight: 36
    radius: Look.control
    color: Look.notice
    border.color: Look.mix(Look.edge, Look.focus, near.share)
    Accessible.role: Accessible.Button
    Accessible.name: title.text + " " + view.offerText
    Accessible.onPressAction: view.takeOffer(true)

    Fade {
        id: near

        to: over.hovered ? 1 : 0
    }
    HoverHandler {
        id: over

        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        onTapped: {
            fix.view.takeOffer(true);
            fix.view.forceActiveFocus();
        }
    }
    Row {
        id: row

        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        anchors.verticalCenter: parent.verticalCenter
        anchors.left: parent.left
        anchors.leftMargin: 12
        spacing: 10

        Text {
            id: title

            objectName: "fixTitle"
            anchors.verticalCenter: parent.verticalCenter
            color: Look.dim
            font.pixelSize: 15
            text: {
                switch (fix.view.offer) {
                case TerminalView.Offer.Meant:
                    return qsTr("Did you mean this?");
                case TerminalView.Offer.Upstream:
                    return qsTr("This branch isn't on the server yet:");
                case TerminalView.Offer.Port:
                    return qsTr("See who uses the port:");
                case TerminalView.Offer.Package:
                    return qsTr("It can be installed:");
                default:
                    return "";
                }
            }
        }
        Text {
            objectName: "fixLine"
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, Math.max(80, fix.parent.width - 60 - title.width - key.width))
            elide: Text.ElideRight
            textFormat: Text.PlainText
            color: Look.text
            font.family: "IBM Plex Mono"
            text: fix.view.offerText
        }
        Rectangle {
            id: key

            anchors.verticalCenter: parent.verticalCenter
            width: name.implicitWidth + 14
            height: 22
            radius: 6
            color: Look.button

            Text {
                id: name

                anchors.centerIn: parent
                color: Look.dim
                font.pixelSize: 14
                text: fix.shortcut
            }
        }
    }
}
