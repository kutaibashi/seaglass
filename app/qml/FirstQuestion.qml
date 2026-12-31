pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Seaglass

/// Asks a new person how well they know terminals, once. The answer turns on
/// the help that goes with it.
Item {
    id: first

    required property Workspace workspace
    readonly property var answers: [
        {
            answer: "claude",
            text: qsTr("I'm here for Claude Code"),
            note: qsTr("Tell me what is going on, and what Claude asks me.")
        },
        {
            answer: "learn",
            text: qsTr("I want to learn the terminal"),
            note: qsTr("Explain commands, and help me find the one I need.")
        },
        {
            answer: "known",
            text: qsTr("I know my way around"),
            note: qsTr("No explanations.")
        }
    ]

    signal answered(string answer)

    function answer(name: string) {
        workspace.begin(name);
        answered(name);
    }

    objectName: "firstQuestion"
    visible: workspace.first
    onVisibleChanged: if (visible)
        Qt.callLater(() => rows.itemAt(0)?.forceActiveFocus())
    Component.onCompleted: if (visible)
        Qt.callLater(() => rows.itemAt(0)?.forceActiveFocus())
    Keys.onPressed: event => event.accepted = true
    Keys.onEscapePressed: answer("known")

    Veil {}
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onWheel: wheel => wheel.accepted = true
    }
    Rectangle {
        objectName: "firstCard"
        anchors.centerIn: parent
        width: Math.min(parent.width - 48, 560)
        height: content.implicitHeight + 48
        radius: Look.page
        color: Look.notice
        border.color: Look.edge

        ColumnLayout {
            id: content

            anchors.fill: parent
            anchors.margins: 24
            spacing: 0

            Text {
                Layout.fillWidth: true
                Layout.bottomMargin: 14
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: Look.text
                font.pixelSize: 21
                font.weight: Font.DemiBold
                text: qsTr("Have you used a terminal before?")
            }
            Repeater {
                id: rows

                model: first.answers
                delegate: Ground {
                    id: row

                    required property int index
                    required property var modelData

                    function step(places: int) {
                        rows.itemAt((index + places + rows.count) % rows.count).forceActiveFocus();
                    }

                    objectName: "firstAnswer"
                    Layout.fillWidth: true
                    // The words stand below the question.
                    Layout.leftMargin: -12
                    Layout.rightMargin: -12
                    implicitHeight: words.implicitHeight + 20
                    over: under.hovered
                    ink: Look.button
                    border.width: activeFocus ? 2 : 0
                    border.color: Look.focus
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.text + ". " + modelData.note
                    Accessible.focusable: true
                    Accessible.onPressAction: first.answer(modelData.answer)
                    Keys.onUpPressed: step(-1)
                    Keys.onDownPressed: step(1)
                    Keys.onTabPressed: step(1)
                    Keys.onBacktabPressed: step(-1)
                    Keys.onReturnPressed: first.answer(modelData.answer)
                    Keys.onEnterPressed: first.answer(modelData.answer)
                    Keys.onSpacePressed: first.answer(modelData.answer)

                    Column {
                        id: words

                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.margins: 12
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 2

                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignLeft
                            wrapMode: Text.Wrap
                            color: Look.text
                            font.pixelSize: 17
                            text: row.modelData.text
                        }
                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignLeft
                            wrapMode: Text.Wrap
                            color: Look.dim
                            font.pixelSize: 15
                            text: row.modelData.note
                        }
                    }
                    HoverHandler {
                        id: under

                        cursorShape: Qt.PointingHandCursor
                    }
                    TapHandler {
                        onTapped: first.answer(row.modelData.answer)
                    }
                }
            }
            Text {
                Layout.fillWidth: true
                Layout.topMargin: 14
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: Look.dim
                font.pixelSize: 15
                text: qsTr("You can change this at any time in the settings.")
            }
        }
    }
}
