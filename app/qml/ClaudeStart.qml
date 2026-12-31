pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Seaglass

/// Leads somebody new to their first conversation with Claude Code: install it,
/// choose a folder, start. Each step knows by itself whether it is done.
Item {
    id: start

    required property Workspace workspace
    property bool installed: false
    property bool placed: false
    readonly property int current: !installed ? 0 : !placed ? 1 : 2
    readonly property var steps: [
        {
            title: qsTr("Install Claude Code"),
            note: installed ? qsTr("It is on this computer.") : qsTr("A program by Anthropic. It needs a paid Claude plan; the free one isn't enough."),
            done: installed
        },
        {
            title: qsTr("Choose a folder for your work"),
            note: placed ? qsTr("This session is in %1.").arg(workspace.isolated(workspace.folderNameOf(workspace.focused))) : qsTr("Claude reads and changes files there, so give it a folder of its own."),
            done: placed
        },
        {
            title: qsTr("Start it"),
            note: qsTr("The first time, your browser opens and you sign in. Then say what you want in your own words."),
            done: false
        }
    ]

    signal closed
    signal folderWanted

    function open() {
        look();
        visible = true;
        Qt.callLater(takeFocus);
    }
    function close() {
        visible = false;
        closed();
    }
    function look() {
        installed = workspace.hasClaude();
        placed = !workspace.isAtHome(workspace.focused);
    }
    function takeFocus() {
        const first = [install, choose, begin][current];
        first.forceActiveFocus();
    }

    objectName: "claudeStart"
    visible: false
    onCurrentChanged: if (visible)
        Qt.callLater(takeFocus)
    Keys.onPressed: event => event.accepted = true
    Keys.onEscapePressed: close()

    Timer {
        interval: 500
        repeat: true
        running: start.visible
        onTriggered: start.look()
    }
    Veil {}
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onWheel: wheel => wheel.accepted = true
    }
    /// One step: its number, what it is and why, and what to press for it.
    component Step: RowLayout {
        id: step

        required property int number
        readonly property var about: start.steps[number]
        readonly property bool isNow: start.current === number
        default property alias buttons: row.data

        objectName: "claudeStep"
        Layout.fillWidth: true
        spacing: 16

        Text {
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 18
            horizontalAlignment: Text.AlignLeft
            color: step.isNow ? Look.text : Look.dim
            font.pixelSize: 17
            font.weight: Font.DemiBold
            text: step.number + 1
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 4

            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignLeft
                    wrapMode: Text.Wrap
                    color: step.isNow ? Look.text : Look.dim
                    font.pixelSize: 17
                    font.weight: step.isNow ? Font.DemiBold : Font.Normal
                    text: step.about.title
                }
                Text {
                    visible: step.about.done
                    color: Look.finished
                    font.pixelSize: 15
                    text: qsTr("done")
                }
            }
            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: Look.dim
                font.pixelSize: 15
                text: step.about.note
            }
            Flow {
                id: row

                Layout.fillWidth: true
                Layout.topMargin: 8
                visible: step.isNow
                spacing: 8
            }
        }
    }
    Rectangle {
        objectName: "claudeStartCard"
        anchors.centerIn: parent
        width: Math.min(parent.width - 48, 600)
        height: content.implicitHeight + 48
        radius: Look.page
        color: Look.notice
        border.color: Look.edge

        ColumnLayout {
            id: content

            anchors.fill: parent
            anchors.margins: 24
            spacing: 22

            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: Look.text
                font.pixelSize: 21
                font.weight: Font.DemiBold
                text: qsTr("Your first conversation with Claude Code")
            }
            Step {
                number: 0

                Choice {
                    id: install

                    objectName: "installClaude"
                    strong: true
                    text: qsTr("Put the command at the prompt")
                    onClicked: {
                        // The one from Anthropic's own page.
                        start.workspace.putCommand(Look.onWindows ? "irm https://claude.ai/install.ps1 | iex" : "curl -fsSL https://claude.ai/install.sh | bash");
                        start.close();
                        start.workspace.advise(qsTr("Press Enter to install Claude Code. It takes a minute or two and shows little meanwhile. Then press the button below again."));
                    }
                }
            }
            Step {
                number: 1

                Choice {
                    id: choose

                    objectName: "makeFolder"
                    strong: true
                    text: qsTr("Make one for me")
                    KeyNavigation.tab: other
                    KeyNavigation.right: other
                    KeyNavigation.left: other
                    onClicked: start.workspace.makeFolder(qsTr("My first project"))
                }
                Choice {
                    id: other

                    objectName: "chooseFolder"
                    text: qsTr("Choose one")
                    KeyNavigation.tab: choose
                    KeyNavigation.right: choose
                    KeyNavigation.left: choose
                    onClicked: start.folderWanted()
                }
            }
            Step {
                number: 2

                Choice {
                    id: begin

                    objectName: "startClaude"
                    strong: true
                    text: qsTr("Start Claude Code")
                    onClicked: {
                        start.workspace.runLine(start.workspace.focused, "claude");
                        start.close();
                    }
                }
            }
            Choice {
                Layout.alignment: Qt.AlignRight
                objectName: "claudeLater"
                text: qsTr("Later")
                onClicked: start.close()
            }
        }
    }
}
