pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Seaglass

/// Asks before something is stopped for good, and names it.
Item {
    id: question

    /// Both are functions, so that the words follow the language.
    property var text: () => ""
    property var yes: () => ""
    /// What would stop.
    property var names: []
    property var whenYes

    signal closed

    function ask(what: var, which: var, word: var, then: var) {
        text = what;
        names = which;
        yes = word;
        whenYes = then;
        visible = true;
        // Whoever presses Enter without reading loses nothing.
        cancel.forceActiveFocus();
    }
    function close(sure: bool) {
        const then = whenYes;
        visible = false;
        whenYes = undefined;
        closed();
        if (sure && then)
            then();
    }

    objectName: "question"
    visible: false
    // What lies behind waits.
    Veil {}
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onWheel: wheel => wheel.accepted = true
    }
    Keys.onEscapePressed: close(false)
    Keys.onPressed: event => event.accepted = true

    Rectangle {
        objectName: "questionCard"
        anchors.centerIn: parent
        width: Math.min(parent.width - 48, 560)
        height: content.implicitHeight + 40
        radius: Look.page
        color: Look.notice
        border.color: Look.edge

        ColumnLayout {
            id: content

            anchors.fill: parent
            anchors.margins: 20
            spacing: 14

            Text {
                objectName: "questionText"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: Look.text
                font.weight: Font.DemiBold
                text: question.text()
            }
            Repeater {
                model: question.names.slice(0, 6)
                delegate: Text {
                    required property string modelData

                    Layout.fillWidth: true
                    leftPadding: 12
                    rightPadding: 12
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    horizontalAlignment: Text.AlignLeft
                    color: Look.dim
                    font.family: "IBM Plex Mono"
                    text: modelData
                }
            }
            Text {
                visible: question.names.length > 6
                leftPadding: 12
                rightPadding: 12
                color: Look.dim
                text: qsTr("and %1 more").arg(question.names.length - 6)
            }
            GridLayout {
                Layout.alignment: Qt.AlignRight
                // In a small window one stands above the other.
                columns: cancel.implicitWidth + 8 + sure.implicitWidth <= content.width ? 2 : 1
                columnSpacing: 8
                rowSpacing: 8

                Choice {
                    id: cancel

                    Layout.alignment: Qt.AlignRight
                    objectName: "keepOpen"
                    text: qsTr("Cancel")
                    KeyNavigation.tab: sure
                    KeyNavigation.right: sure
                    KeyNavigation.left: sure
                    onClicked: question.close(false)
                }
                Choice {
                    id: sure

                    Layout.alignment: Qt.AlignRight
                    objectName: "sure"
                    text: question.yes()
                    KeyNavigation.tab: cancel
                    KeyNavigation.right: cancel
                    KeyNavigation.left: cancel
                    onClicked: question.close(true)
                }
            }
        }
    }
}
