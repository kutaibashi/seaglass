pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Seaglass

/// The messages to Claude that were saved to use again, above the box where
/// they go. Nothing is sent.
T.Popup {
    id: list

    required property Workspace workspace
    required property int session
    /// What stands in the box now.
    required property string written
    property var messages: []
    readonly property string project: workspace.projectOf(session)

    signal chosen(string text)

    function read() {
        messages = workspace.savedTexts(session).filter(text => !text.isCommand);
        rows.currentIndex = Math.min(Math.max(0, rows.currentIndex), messages.length - 1);
    }
    function choose(at: int) {
        const text = messages[at]?.text;
        close();
        if (text)
            chosen(text);
    }
    function forget(at: int) {
        if (messages[at])
            workspace.forgetText(messages[at].id);
    }

    objectName: "savedMessages"
    padding: 8
    margins: 8
    focus: true
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent
    implicitWidth: 440
    implicitHeight: contentItem.implicitHeight + 16
    onAboutToShow: {
        read();
        rows.currentIndex = 0;
    }
    onOpened: rows.forceActiveFocus()

    Connections {
        target: list.workspace
        enabled: list.visible

        function onTextsChanged() {
            list.read();
        }
    }
    background: Rectangle {
        radius: Look.page
        color: Look.notice
        border.color: Look.rim
    }
    contentItem: ColumnLayout {
        spacing: 6
        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true

        ListView {
            id: rows

            objectName: "savedRows"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(contentHeight, 5 * 56)
            focus: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            keyNavigationWraps: true
            model: list.messages
            Keys.onReturnPressed: list.choose(currentIndex)
            Keys.onEnterPressed: list.choose(currentIndex)
            Keys.onDeletePressed: list.forget(currentIndex)
            delegate: Ground {
                id: row

                required property var modelData
                required property int index
                readonly property bool isCurrent: ListView.isCurrentItem

                objectName: "savedMessage"
                width: ListView.view.width
                height: words.implicitHeight + 18
                radius: Look.control
                over: under.hovered
                rest: isCurrent ? 1 : 0
                ink: isCurrent ? Look.buttonHovered : Look.button
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.text

                Hand {
                    id: under
                }
                TapHandler {
                    onTapped: list.choose(row.index)
                }
                Text {
                    id: words

                    anchors.left: parent.left
                    anchors.leftMargin: 12
                    anchors.right: from.visible ? from.left : remove.left
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    maximumLineCount: 2
                    wrapMode: Text.Wrap
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    color: Look.text
                    text: row.modelData.text.replace(/\s+/g, " ")
                }
                Text {
                    id: from

                    anchors.right: remove.left
                    anchors.rightMargin: 4
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, 110)
                    visible: text !== ""
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    color: Look.dim
                    font.pixelSize: 14
                    text: row.modelData.project
                }
                IconButton {
                    id: remove

                    objectName: "forgetMessage"
                    anchors.right: parent.right
                    anchors.rightMargin: 6
                    anchors.verticalCenter: parent.verticalCenter
                    implicitWidth: 28
                    implicitHeight: 28
                    sign: "M4 4l6 6M10 4l-6 6"
                    text: qsTr("Delete this saved message")
                    onClicked: list.forget(row.index)
                }
            }
        }
        Text {
            objectName: "noMessages"
            Layout.fillWidth: true
            Layout.margins: 10
            visible: list.messages.length === 0
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignLeft
            color: Look.dim
            text: qsTr("No message was saved yet. Write one, then save it here.")
        }
        Flow {
            Layout.fillWidth: true
            Layout.margins: 4
            visible: list.written.trim() !== ""
            spacing: 6

            Choice {
                objectName: "keepForAll"
                text: qsTr("Save what is written")
                onClicked: list.workspace.keepText(list.written, false, 0)
            }
            Choice {
                objectName: "keepForProject"
                visible: list.project !== ""
                text: qsTr("Only for %1").arg(list.workspace.isolated(list.project))
                onClicked: list.workspace.keepText(list.written, false, list.session)
            }
        }
    }
}
