pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Seaglass

/// What the current row of the search holds: the words of a session, a whole command,
/// the beginning of a file, or a setting that can be changed right there.
Flickable {
    id: seen

    required property Workspace workspace
    required property Library library
    /// Somebody looks for something.
    required property bool searching

    /// Another value was chosen for a setting.
    signal picked(string key, var value)

    readonly property var about: library.preview
    readonly property var setting: about.setting ?? null
    /// What was asked for last.
    property string followed
    readonly property bool isTalk: (about.session ?? 0) > 0 || (about.conversation ?? "") !== ""

    /// Asks for the words of another conversation or session.
    function follow() {
        const key = about.key ?? "";
        if (!visible || key === followed)
            return;
        followed = key;
        contentY = 0;
        later.stop();
        tally.session = 0;
        if ((about.session ?? 0) > 0) {
            recent.look(about.session);
            if (about.claude)
                later.restart();
        } else if (about.conversation) {
            recent.read(about.account, about.conversation);
        } else {
            recent.forget();
        }
    }

    objectName: "preview"
    contentWidth: width
    contentHeight: parts.height + 36
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    acceptedButtons: Qt.NoButton
    onAboutChanged: follow()
    onVisibleChanged: {
        followed = "";
        if (visible)
            follow();
        else
            recent.forget();
    }

    Recent {
        id: recent

        workspace: seen.workspace
    }
    Tally {
        id: tally

        workspace: seen.workspace
        session: 0
        active: seen.searching && session > 0
    }
    // Whoever goes through the list does not want them all counted.
    Timer {
        id: later

        interval: 150
        onTriggered: tally.session = seen.about.session ?? 0
    }
    Column {
        id: parts

        x: 20
        y: 18
        width: parent.width - 40

        Text {
            objectName: "previewTitle"
            width: parent.width
            horizontalAlignment: Text.AlignLeft
            LayoutMirroring.enabled: !seen.about.isCode && Application.layoutDirection === Qt.RightToLeft
            wrapMode: seen.about.isCode ? Text.WrapAnywhere : Text.Wrap
            maximumLineCount: seen.about.isCode ? 8 : 3
            elide: Text.ElideRight
            textFormat: Text.StyledText
            color: Look.text
            font.family: seen.about.isCode ? "IBM Plex Mono" : Application.font.family
            font.pixelSize: seen.about.isCode ? 15 : 18
            font.weight: seen.about.isCode ? Font.Medium : Font.DemiBold
            text: seen.about.title ?? ""
        }
        Item {
            width: 1
            height: at.visible ? 5 : 0
        }
        Row {
            id: at

            width: parent.width
            visible: where.text !== "" || stands.text !== "" || since.text !== ""
            height: 22
            spacing: 8

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: 9
                height: 9
                radius: 5
                visible: (seen.about.colour ?? 0) > 0
                color: Look.ofProject(seen.about.colour ?? 0)
            }
            Text {
                id: where

                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, parts.width * 0.6)
                visible: text !== ""
                elide: Text.ElideRight
                textFormat: Text.PlainText
                color: Look.dim
                font.pixelSize: 15
                text: seen.about.place ?? ""
            }
            Text {
                id: stands

                anchors.verticalCenter: parent.verticalCenter
                visible: text !== ""
                color: seen.about.failed ? Look.failed : Look.ofState(seen.about.state ?? 0, false)
                font.pixelSize: 15
                font.weight: seen.about.state === Workspace.State.NeedsYou ? Font.DemiBold : Font.Normal
                text: seen.about.note ?? ""
            }
            Text {
                id: since

                anchors.verticalCenter: parent.verticalCenter
                visible: text !== ""
                color: Look.dim
                font.pixelSize: 15
                text: seen.about.when ?? ""
            }
        }
        Item {
            width: 1
            height: 14
        }
        // Where the words that were looked for were said.
        Text {
            objectName: "previewLine"
            width: parent.width
            visible: text !== ""
            bottomPadding: 14
            wrapMode: Text.Wrap
            maximumLineCount: 3
            elide: Text.ElideRight
            textFormat: Text.StyledText
            color: Look.text
            font.pixelSize: 15
            text: seen.about.line ?? ""
        }
        Rectangle {
            width: parent.width
            height: visible ? asked.height + 16 : 0
            visible: seen.isTalk && recent.asked !== ""
            radius: Look.control
            color: Look.button

            Text {
                id: asked

                objectName: "previewAsked"
                x: 12
                y: 8
                width: parent.width - 24
                wrapMode: Text.Wrap
                maximumLineCount: 4
                elide: Text.ElideRight
                textFormat: Text.PlainText
                color: Look.text
                font.pixelSize: 15
                text: recent.asked
            }
        }
        Text {
            objectName: "previewSaid"
            width: parent.width
            visible: seen.isTalk && text !== ""
            topPadding: 12
            wrapMode: Text.Wrap
            maximumLineCount: 14
            elide: Text.ElideRight
            textFormat: Text.PlainText
            color: Look.text
            font.pixelSize: 15
            lineHeight: 1.15
            text: recent.said
        }
        Repeater {
            model: seen.isTalk ? recent.lines : []
            delegate: Text {
                required property string modelData

                width: parts.width
                elide: Text.ElideRight
                textFormat: Text.PlainText
                font.family: seen.workspace.latinFont
                font.pixelSize: 14
                color: Look.text
                text: modelData
            }
        }
        Text {
            objectName: "previewSay"
            width: parent.width
            visible: text !== ""
            horizontalAlignment: Text.AlignLeft
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            color: Look.text
            font.pixelSize: 15
            lineHeight: 1.15
            text: seen.about.say ?? ""
        }
        Text {
            objectName: "previewCode"
            width: parent.width
            visible: text !== ""
            LayoutMirroring.enabled: false
            horizontalAlignment: Text.AlignLeft
            wrapMode: Text.WrapAnywhere
            textFormat: Text.StyledText
            font.family: "IBM Plex Mono"
            font.pixelSize: 15
            color: Look.text
            text: seen.about.code ?? ""
        }
        Text {
            objectName: "previewText"
            width: parent.width
            visible: text !== ""
            LayoutMirroring.enabled: false
            horizontalAlignment: Text.AlignLeft
            wrapMode: Text.WrapAnywhere
            maximumLineCount: 60
            textFormat: Text.PlainText
            font.family: "IBM Plex Mono"
            font.pixelSize: 14
            lineHeight: 1.15
            color: Look.text
            text: seen.about.text ?? ""
        }
        // What changes a setting stands here as well.
        Item {
            width: parent.width
            height: visible ? changer.height + 16 : 0
            visible: changer.status === Loader.Ready

            Loader {
                id: changer

                readonly property string type: seen.setting?.type ?? ""

                anchors.left: parent.left
                y: 16
                sourceComponent: type === "switch" ? lever : type === "picker" ? choices : type === "stepper" ? number : null
            }
            Component {
                id: lever

                Switch_ {
                    objectName: "previewSwitch"
                    focusPolicy: Qt.NoFocus
                    text: seen.setting?.text ?? ""
                    on: seen.setting?.on ?? false
                    onClicked: seen.library.act(Library.Deed.Take)
                }
            }
            Component {
                id: choices

                Picker {
                    objectName: "previewPicker"
                    name: seen.setting?.text ?? ""
                    choices: seen.setting?.choices ?? []
                    value: seen.setting?.value
                    onPicked: value => seen.picked(seen.setting.key, value)
                }
            }
            Component {
                id: number

                Stepper {
                    name: seen.setting?.text ?? ""
                    smallest: seen.setting?.smallest ?? 0
                    largest: seen.setting?.largest ?? 0
                    value: seen.setting?.value ?? 0
                    onPicked: value => seen.picked(seen.setting.key, value)
                }
            }
        }
        Item {
            width: 1
            height: known.visible ? 18 : 0
        }
        Rectangle {
            width: parent.width
            height: 1
            visible: known.visible
            color: Look.button
        }
        GridLayout {
            id: known

            readonly property var facts: seen.about.facts ?? []

            width: parent.width
            visible: facts.length > 0
            columns: 2
            columnSpacing: 18
            rowSpacing: 6

            Item {
                Layout.columnSpan: 2
                Layout.preferredHeight: 6
            }
            Text {
                visible: tally.files > 0
                color: Look.dim
                font.pixelSize: 15
                text: qsTr("Changed")
            }
            Row {
                visible: tally.files > 0
                spacing: 10

                Text {
                    id: files

                    color: Look.text
                    font.pixelSize: 15
                    text: qsTr("Files: %1").arg(tally.files)
                }
                Counts {
                    anchors.baseline: files.baseline
                    added: tally.added
                    removed: tally.removed
                }
            }
            Repeater {
                model: known.facts.length * 2
                delegate: Text {
                    required property int index
                    readonly property var fact: known.facts[Math.floor(index / 2)] ?? null
                    readonly property bool isValue: index % 2 === 1

                    objectName: isValue ? "factValue" : "factName"
                    Layout.fillWidth: isValue
                    horizontalAlignment: Text.AlignLeft
                    elide: fact?.isCode ? Text.ElideMiddle : Text.ElideRight
                    textFormat: Text.PlainText
                    color: isValue ? Look.text : Look.dim
                    font.pixelSize: 15
                    text: fact === null ? "" : isValue ? seen.workspace.isolated(fact.value) : fact.name
                }
            }
        }
    }
}
