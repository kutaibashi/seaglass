import QtQuick
import Seaglass

/// The upper edge of the window. In its middle is the search, or in amber who
/// waits for the person where they do not see it.
Item {
    id: top

    required property Workspace workspace
    readonly property bool waits: workspace.waitingElsewhere > 0
    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
    /// The search stands where the bar was, and over the buttons if it reaches them.
    property bool searching: false
    readonly property alias barX: bar.x
    readonly property alias barWidth: bar.width

    /// The person wants to look for something.
    signal wanted
    signal sidebarWanted
    /// The person wants to go to the session that waits.
    signal led(int session)

    objectName: "topBar"
    height: 52

    Rectangle {
        id: bar

        /// What is left for it, in the middle of the window or beside the buttons.
        readonly property real beside: top.width - ends.width - 3 * Look.gap
        readonly property real centred: top.width - 2 * ends.width - 4 * Look.gap
        readonly property real wish: top.waits ? Math.ceil(words.implicitWidth) + go.width + 32 : 480
        readonly property bool isCentred: centred >= Math.min(wish, 320)

        objectName: "bar"
        width: Math.min(wish, isCentred ? centred : beside)
        height: 36
        x: isCentred ? (parent.width - width) / 2 : top.fromRight ? parent.width - width - Look.gap : Look.gap
        anchors.verticalCenter: parent.verticalCenter
        opacity: top.searching ? 0 : 1
        // Only what speaks to the person is round.
        radius: top.waits ? height / 2 : Look.control
        color: top.waits ? Look.waiting : Look.mark(0.4 + 0.3 * near.share)
        border.color: top.waits ? "transparent" : Look.mix(Look.edge, Look.rim, near.share)
        Accessible.role: Accessible.Button
        Accessible.name: top.waits ? words.text + ". " + go.text : words.text
        Accessible.onPressAction: press()

        function press() {
            if (top.waits)
                top.led(top.workspace.elsewhereSession);
            else
                top.wanted();
        }

        TapHandler {
            onTapped: bar.press()
        }
        Fade {
            id: near

            to: over.hovered ? 1 : 0
        }
        HoverHandler {
            id: over

            cursorShape: Qt.PointingHandCursor
        }
        Text {
            id: words

            objectName: "barText"
            anchors.left: parent.left
            anchors.leftMargin: top.waits ? 18 : 14
            anchors.right: top.waits ? go.left : keys.left
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            horizontalAlignment: Text.AlignLeft
            elide: Text.ElideRight
            // Programs and folders give the names, so nothing in them may act.
            textFormat: Text.PlainText
            color: top.waits ? Look.inkOnWaiting : Look.mix(Look.sideDim, Look.text, near.share)
            font.pixelSize: 16
            font.weight: top.waits ? Font.DemiBold : Font.Normal
            text: top.waits ? top.workspace.elsewhereWords : qsTr("Search or run anything")
        }
        Text {
            id: keys

            anchors.right: parent.right
            anchors.rightMargin: 14
            anchors.verticalCenter: parent.verticalCenter
            visible: !top.waits && bar.width > 380
            color: Look.sideDim
            font.pixelSize: 14
            text: {
                // They are read again when the settings change.
                top.workspace.extras;
                return top.workspace.keysOf(Workspace.Act.Palette);
            }
        }
        Rectangle {
            id: go

            readonly property alias text: goWords.text

            objectName: "goThere"
            anchors.right: parent.right
            anchors.rightMargin: 4
            anchors.verticalCenter: parent.verticalCenter
            width: goWords.implicitWidth + 24
            height: parent.height - 8
            radius: height / 2
            visible: top.waits
            color: Qt.rgba(Look.inkOnWaiting.r, Look.inkOnWaiting.g, Look.inkOnWaiting.b, 0.14 + 0.1 * near.share)

            Text {
                id: goWords

                anchors.centerIn: parent
                color: Look.inkOnWaiting
                font.pixelSize: 16
                font.weight: Font.DemiBold
                text: qsTr("Go there")
            }
        }
    }
    Row {
        id: ends

        anchors.right: parent.right
        anchors.rightMargin: Look.gap
        anchors.verticalCenter: parent.verticalCenter

        component BarButton: IconButton {
            implicitWidth: 38
            implicitHeight: 34
            ink: Look.sideDim
        }
        // The amber bar stands where the search was.
        BarButton {
            objectName: "openSearch"
            visible: top.waits
            sign: "M6 1.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9M9.4 9.4l3.1 3.1"
            text: qsTr("Search or run anything")
            onClicked: top.wanted()
        }
        BarButton {
            objectName: "toggleSidebar"
            sign: top.fromRight ? "M1.5 2.5h11v9h-11zM9 2.5v9" : "M1.5 2.5h11v9h-11zM5 2.5v9"
            text: qsTr("Show or hide the sidebar")
            onClicked: top.sidebarWanted()
        }
        Item {
            width: 14
            height: 1
        }
        BarButton {
            objectName: "minimiseWindow"
            sign: "M2.5 10h9"
            text: qsTr("Minimise")
            onClicked: top.Window.window.showMinimized()
        }
        BarButton {
            readonly property bool whole: top.Window.visibility === Window.Maximized

            objectName: "maximiseWindow"
            sign: whole ? "M2 5h7v7h-7zM5 5V2h7v7h-3" : "M2.5 2.5h9v9h-9z"
            text: whole ? qsTr("Restore") : qsTr("Maximise")
            onClicked: whole ? top.Window.window.showNormal() : top.Window.window.showMaximized()
        }
        BarButton {
            objectName: "closeWindow"
            sign: "M2.5 2.5l9 9M11.5 2.5l-9 9"
            text: qsTr("Close")
            onClicked: top.Window.window.close()
        }
    }
}
