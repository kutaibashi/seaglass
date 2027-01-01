pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// One text of a conversation, written as a page. The keyboard stays with what it
/// stands in.
Item {
    id: view

    required property Workspace workspace
    required property string markdown
    /// Only its first three lines are shown.
    property bool brief: false
    property color code: Look.button
    /// There is more of it than three lines.
    readonly property bool isLong: passage.brief > 0
    readonly property bool holdsSelection: field.selectionStart < field.selectionEnd
    readonly property string pointedAddress: field.hoveredLink ? passage.addressOf(field.hoveredLink) : ""

    signal followed(string address, string text)
    /// The person begins to choose something here.
    signal choosing

    function copy() {
        passage.copy();
    }
    function deselect() {
        field.deselect();
    }

    // The sides of its paragraphs come from their own language.
    LayoutMirroring.enabled: false
    LayoutMirroring.childrenInherit: true
    implicitHeight: shown.height + (cut.visible ? cut.height : 0)

    Passage {
        id: passage

        document: field.textDocument
        markdown: view.markdown
        selectionStart: field.selectionStart
        selectionEnd: field.selectionEnd
        dim: Look.dim
        link: Look.focus
        code: view.code
        textSize: view.workspace.textSize
        naskh: view.workspace.naskh
        onFollowed: (address, text) => view.followed(address, text)
    }
    // The text is laid out anew after its size has changed.
    Timer {
        id: measureSoon

        interval: 0
        onTriggered: passage.measure()
    }
    Item {
        id: shown

        width: parent.width
        // Until it is measured, three lines are a guess.
        height: !view.brief || passage.brief === 0 ? field.implicitHeight : passage.brief > 0 ? passage.brief : Math.min(field.implicitHeight, 3 * metrics.lineSpacing)
        clip: view.brief

        PageMarks {
            bars: passage.bars
            codes: passage.codes
            lines: passage.lines
            signs: passage.signs
            textSize: view.workspace.textSize
        }
        TextEdit {
            id: field

            objectName: "passageText"
            width: parent.width
            readOnly: true
            activeFocusOnPress: false
            textFormat: TextEdit.RichText
            wrapMode: TextEdit.Wrap
            selectByMouse: true
            persistentSelection: true
            color: Look.text
            selectionColor: Look.focus
            selectedTextColor: Look.inkOnFocus
            font: view.workspace.textFont
            tabStopDistance: metrics.advanceWidth("0000")
            onWidthChanged: measureSoon.restart()
            onContentHeightChanged: measureSoon.restart()
            onSelectedTextChanged: if (selectedText !== "")
                view.choosing()
            onLinkActivated: link => passage.follow(link)

            HoverHandler {
                cursorShape: field.hoveredLink ? Qt.PointingHandCursor : Qt.IBeamCursor
            }
            FontMetrics {
                id: metrics

                font.family: "IBM Plex Mono"
                font.pointSize: view.workspace.textSize
            }
        }
        Repeater {
            model: view.brief ? [] : passage.codes
            delegate: IconButton {
                id: copyCode

                required property var modelData
                required property int index
                /// It was pressed a moment ago.
                property bool done: false

                objectName: "copyCode"
                x: modelData.x + modelData.width - width - 6
                y: modelData.y + 6
                sign: done ? "M2 7l4 4l6-8" : "M5 5h7v7h-7zM9 5v-3h-7v7h3"
                text: qsTr("Copy the code")
                onClicked: {
                    passage.copyCode(index);
                    done = true;
                    calm.restart();
                }

                Timer {
                    id: calm

                    interval: 1200
                    onTriggered: copyCode.done = false
                }
            }
        }
    }
    Text {
        id: cut

        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        anchors.top: shown.bottom
        width: parent.width
        topPadding: 8
        visible: passage.cut && !view.brief
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignLeft
        color: Look.dim
        text: qsTr("It goes on, but it is too long for this page.")
    }
}
