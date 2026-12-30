pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// Says to beginners what is going on, at the foot of a session. It keeps its
/// place while it has nothing to say, so the text above never jumps.
Item {
    id: guide

    required property TerminalView view
    required property bool wanted
    readonly property bool typing: view.guide === TerminalView.Guide.Typing
    /// Words and the commands they are about, one above the other.
    readonly property bool both: view.guideWords !== "" && view.guideParts.length > 0
    /// All of it, for a screen reader.
    readonly property string all: [view.guideWords, view.guideParts.map(part => part.text + ": " + part.words).join(", ")].filter(words => words !== "").join(" ")

    signal claudeWanted
    signal practiceWanted

    objectName: "guide"
    visible: wanted
    height: wanted ? 58 : 0
    LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
    LayoutMirroring.childrenInherit: true
    Accessible.role: Accessible.StaticText
    Accessible.name: all
    // What is being typed changes with every letter, and is there to be read.
    onAllChanged: if (wanted && !typing && all !== "")
        Accessible.announce(all)

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 1
        color: Look.edge
    }
    Choice {
        id: way

        objectName: "guideWay"
        anchors.right: parent.right
        anchors.rightMargin: 14
        anchors.verticalCenter: parent.verticalCenter
        visible: guide.view.guideWay !== TerminalView.Way.Nowhere
        focusPolicy: Qt.NoFocus
        text: guide.view.guideWay === TerminalView.Way.ToClaude ? qsTr("Start with Claude Code") : qsTr("Practise")
        onClicked: {
            if (guide.view.guideWay === TerminalView.Way.ToClaude)
                guide.claudeWanted();
            else
                guide.practiceWanted();
        }
    }
    Item {
        anchors.left: parent.left
        anchors.right: way.visible ? way.left : parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.topMargin: 1
        anchors.leftMargin: 22
        anchors.rightMargin: way.visible ? 14 : 22
        clip: true

        Text {
            objectName: "guideWords"
            y: guide.both ? 7 : (parent.height - height) / 2
            width: parent.width
            visible: !guide.typing
            wrapMode: Text.Wrap
            maximumLineCount: guide.both ? 1 : 2
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignLeft
            textFormat: Text.PlainText
            lineHeight: 1.15
            font.pixelSize: 15
            color: {
                switch (guide.view.guide) {
                case TerminalView.Guide.AsksGrave:
                    return Look.failed;
                case TerminalView.Guide.Done:
                    return Look.finished;
                case TerminalView.Guide.Idle:
                    return Look.dim;
                default:
                    return Look.text;
                }
            }
            text: guide.view.guideWords
        }
        Flow {
            id: parts

            // Of a long command, the end is what is being typed.
            y: guide.both ? 31 : height > parent.height ? parent.height - height - 5 : (parent.height - height) / 2
            width: parent.width
            visible: guide.view.guideParts.length > 0
            spacing: guide.both ? 20 : 4

            Repeater {
                model: guide.view.guideParts
                delegate: Row {
                    id: part

                    required property var modelData

                    objectName: "guidePart"
                    // No line is cut in half.
                    opacity: y + parts.y >= 0 ? 1 : 0
                    rightPadding: 18
                    spacing: 8

                    Text {
                        id: written

                        // A long value says nothing here.
                        width: Math.min(implicitWidth, 220)
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        color: Look.text
                        font.family: "IBM Plex Mono"
                        font.pixelSize: 15
                        text: part.modelData.text
                    }
                    Text {
                        anchors.baseline: written.baseline
                        width: Math.min(implicitWidth, Math.max(80, parts.width - written.width - 30))
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        color: Look.dim
                        font.pixelSize: 15
                        text: part.modelData.words
                    }
                }
            }
        }
    }
}
