import QtQuick
import Seaglass

/// Says quietly, in the sidebar, that there is a newer version, that this one is
/// new, or that the window still runs an older one. One thing at a time.
Rectangle {
    id: card

    enum Kind {
        None,
        Installed,
        Fresh,
        Newer
    }

    required property Updates updates
    /// Sessions go on while the window begins again.
    required property bool goesOn
    readonly property int kind: updates.replaced ? NewsCard.Kind.Installed : updates.fresh ? NewsCard.Kind.Fresh : updates.offers ? NewsCard.Kind.Newer : NewsCard.Kind.None

    signal restartAsked
    signal newsAsked
    signal versionAsked

    objectName: "news"
    height: words.height + buttons.height + 32
    radius: Look.control
    color: Look.mark(0.8)
    border.color: Look.edge

    component Does: Choice {
        around: 20
        implicitHeight: 32
        focusPolicy: Qt.NoFocus
    }

    Text {
        id: words

        objectName: "newsText"
        x: 12
        y: 12
        width: parent.width - 24
        horizontalAlignment: Text.AlignLeft
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        color: Look.text
        font.pixelSize: 15
        Accessible.role: Accessible.AlertMessage
        Accessible.name: text
        text: {
            switch (card.kind) {
            case NewsCard.Kind.Installed:
                return (card.updates.installed === "" ? qsTr("Another Seaglass was installed. It opens with a restart.") : qsTr("Seaglass %1 was installed. It opens with a restart.").arg(card.updates.installed)) + (card.goesOn ? " " + qsTr("Your sessions go on.") : "");
            case NewsCard.Kind.Fresh:
                return qsTr("This is Seaglass %1 now.").arg(card.updates.version);
            case NewsCard.Kind.Newer:
                return qsTr("Seaglass %1 is out.").arg(card.updates.newest);
            default:
                return "";
            }
        }
    }
    Flow {
        id: buttons

        x: 12
        anchors.top: words.bottom
        anchors.topMargin: 10
        width: parent.width - 24
        spacing: 6

        Does {
            objectName: "restart"
            visible: card.kind === NewsCard.Kind.Installed
            strong: true
            text: qsTr("Restart")
            onClicked: card.restartAsked()
        }
        Does {
            objectName: "getVersion"
            visible: card.kind === NewsCard.Kind.Newer
            strong: true
            text: qsTr("Get it")
            onClicked: card.versionAsked()
        }
        Does {
            objectName: "whatIsNew"
            visible: card.kind === NewsCard.Kind.Fresh || card.kind === NewsCard.Kind.Newer
            text: qsTr("What's new")
            onClicked: card.newsAsked()
        }
        Does {
            objectName: "skipVersion"
            visible: card.kind === NewsCard.Kind.Newer
            text: qsTr("Skip")
            Accessible.name: qsTr("Skip this version")
            onClicked: card.updates.skip()
        }
        Does {
            objectName: "newsSeen"
            visible: card.kind === NewsCard.Kind.Installed || card.kind === NewsCard.Kind.Fresh
            text: card.kind === NewsCard.Kind.Fresh ? qsTr("Close") : qsTr("Later")
            onClicked: {
                if (card.kind === NewsCard.Kind.Fresh)
                    card.updates.seen();
                else
                    card.updates.later();
            }
        }
    }
}
