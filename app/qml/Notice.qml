pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Seaglass

/// Asks the person before something doubtful happens.
Rectangle {
    id: notice

    required property TerminalView view
    /// A command waits here, because it can't be undone.
    readonly property bool stops: view.ask === TerminalView.Ask.CannotUndo
    readonly property bool isQuestion: view.ask !== TerminalView.Ask.Nothing && view.ask !== TerminalView.Ask.HiddenInCopy

    function close(answer) {
        view.forceActiveFocus();
        view.answer(answer);
    }

    objectName: "notice"
    visible: view.ask !== TerminalView.Ask.Nothing
    // What happened already needs no answer, so typing goes on.
    onIsQuestionChanged: if (isQuestion)
        cancel.forceActiveFocus()
    Keys.onEscapePressed: close(TerminalView.Answer.No)
    Keys.onUpPressed: shown.scroll(-1)
    Keys.onDownPressed: shown.scroll(1)

    width: Math.min(parent.width - 48, 640)
    implicitHeight: content.implicitHeight + 32
    radius: Look.page
    color: Look.notice
    border.color: Look.edge

    HoverHandler {
        cursorShape: Qt.ArrowCursor
    }
    ColumnLayout {
        id: content

        anchors.fill: parent
        anchors.margins: 16
        spacing: 12

        Text {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: Look.text
            font.weight: Font.DemiBold
            text: {
                switch (notice.view.ask) {
                case TerminalView.Ask.CannotUndo:
                    return notice.view.askTitle;
                case TerminalView.Ask.SeveralLines:
                    return qsTr("This text has several lines, and the shell would run each one at once.");
                case TerminalView.Ask.HiddenInPaste:
                    return qsTr("This text has hidden signs that change the order of its letters. They are written out here.");
                case TerminalView.Ask.RunsUnseen:
                    return qsTr("This command runs something you can't read here. Paste it only if you trust where it comes from.");
                case TerminalView.Ask.HiddenInCopy:
                    return qsTr("The copied text has hidden signs that change the order of its letters.");
                case TerminalView.Ask.OtherAddress:
                    return qsTr("This link leads to another address than the one it shows.");
                default:
                    return "";
                }
            }
        }
        Text {
            objectName: "askAbout"
            Layout.fillWidth: true
            visible: notice.stops
            wrapMode: Text.Wrap
            color: Look.text
            text: notice.view.askAbout
        }
        ListView {
            id: shown

            readonly property bool overflows: contentHeight > height + 1
            // The line at the lower edge.
            readonly property Item lastShown: itemAt(0, contentY + height - 1)

            function scroll(lines) {
                const lowest = originY + Math.max(0, contentHeight - height);
                contentY = Math.max(originY, Math.min(contentY + lines * metrics.lineSpacing, lowest));
            }

            objectName: "shown"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(Math.max(contentHeight, metrics.lineSpacing), 8 * metrics.lineSpacing)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: notice.view.askText.split("\n")
            delegate: Text {
                required property string modelData

                width: ListView.view.width - 16
                // It comes from elsewhere, so nothing in it may act.
                textFormat: Text.PlainText
                wrapMode: Text.WrapAnywhere
                horizontalAlignment: Text.AlignLeft
                color: Look.dim
                font: metrics.font
                text: modelData
            }
            T.ScrollBar.vertical: T.ScrollBar {
                objectName: "more"
                visible: shown.overflows
                implicitWidth: 6
                minimumSize: 0.1
                contentItem: Rectangle {
                    implicitWidth: 6
                    radius: 3
                    color: Look.dim
                }
            }

            FontMetrics {
                id: metrics

                font.family: "IBM Plex Mono"
            }
        }
        GridLayout {
            id: answers

            /// Side by side as long as there is room, and one above the other in a
            /// narrow window.
            readonly property real side: [cancel, yes, safe].reduce((sum, choice) => choice.visible ? sum + choice.implicitWidth + columnSpacing : sum, -columnSpacing)
            readonly property bool fits: side <= content.width

            Layout.alignment: Qt.AlignRight
            Layout.fillWidth: !fits
            columns: fits ? 3 : 1
            columnSpacing: 8
            rowSpacing: 8

            Choice {
                id: cancel

                Layout.fillWidth: !answers.fits
                objectName: "cancel"
                text: notice.stops ? qsTr("Go back") : notice.isQuestion ? qsTr("Cancel") : qsTr("Keep it")
                onClicked: notice.close(TerminalView.Answer.No)
            }
            Choice {
                id: yes

                Layout.fillWidth: !answers.fits
                objectName: "yes"
                visible: notice.isQuestion
                text: notice.stops ? qsTr("Run it anyway") : notice.view.ask === TerminalView.Ask.OtherAddress ? qsTr("Open") : notice.view.ask === TerminalView.Ask.RunsUnseen ? qsTr("Paste anyway") : qsTr("Paste")
                onClicked: notice.close(TerminalView.Answer.Yes)
            }
            Choice {
                id: safe

                Layout.fillWidth: !answers.fits
                objectName: "safe"
                visible: notice.stops ? notice.view.askHasBin : notice.view.ask === TerminalView.Ask.HiddenInPaste || notice.view.ask === TerminalView.Ask.HiddenInCopy
                strong: true
                text: notice.stops ? qsTr("Move it to the bin instead") : notice.isQuestion ? qsTr("Paste safe copy") : qsTr("Use a safe copy")
                onClicked: notice.close(TerminalView.Answer.Safe)
            }
        }
    }
}
