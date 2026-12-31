pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Seaglass

/// Asks a model what happened, or for a command. What goes out stands here
/// first, and what comes back is only put at the prompt, never run.
Item {
    id: box

    required property Workspace workspace
    /// Where it asks, and with which key, is being changed.
    property bool changing: false
    property bool keyLost: false
    /// The new address or model could not be saved.
    property bool unsaved: false
    /// The session it was opened from, which gets the command.
    property int session: 0
    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
    readonly property string where: workspace.isolated(workspace.aiAddress.replace(/^https?:\/\//, ""))
    readonly property bool something: question.text.trim() !== "" || attached.text.trim() !== ""

    /// Whatever would be sent is in sight. It goes when it is empty and left.
    readonly property bool attaches: attached.text !== "" || attached.activeFocus

    signal closed

    /// Opens with the last command of a session, unless Claude runs there.
    function begin(view: TerminalView, claude: bool) {
        question.text = "";
        attached.text = "";
        changing = false;
        keyLost = false;
        unsaved = false;
        session = view?.session ?? 0;
        visible = true;
        helper.begin(claude ? null : view);
        question.forceActiveFocus();
    }
    function close() {
        helper.stop();
        key.text = "";
        visible = false;
        closed();
    }
    function send() {
        if (something && !helper.asking)
            helper.ask(question.text, attached.text);
    }
    function change() {
        address.text = workspace.aiAddress;
        model.text = workspace.aiModel;
        key.text = "";
        unsaved = false;
        changing = true;
        (helper.needsKey ? key : address).forceActiveFocus();
    }
    function save() {
        unsaved = false;
        for (const [setting, field] of [["ai_address", address], ["ai_model", model]]) {
            const value = field.text.trim();
            const now = () => workspace[setting === "ai_model" ? "aiModel" : "aiAddress"];
            if (value === "" || value === now())
                continue;
            workspace.changeSetting(setting, JSON.stringify(value));
            // The key would be kept for the old address, and go there.
            if (value !== now()) {
                unsaved = true;
                return;
            }
        }
        if (key.text.trim() !== "")
            helper.keepKey(key.text);
        key.text = "";
        back();
    }
    function back() {
        changing = false;
        unsaved = false;
        question.forceActiveFocus();
    }
    /// Everything the keyboard reaches now, in order.
    function step(places: int) {
        const all = [question, attached, answer, sendButton, stopButton, changeButton, closeButton, address, model, key, saveButton, forgetButton, backButton].filter(item => item.visible && item.enabled);
        const at = all.findIndex(item => item.activeFocus);
        all[(at + places + all.length) % all.length].forceActiveFocus();
    }

    objectName: "helper"
    visible: false
    Keys.onEscapePressed: changing ? back() : close()
    Keys.onTabPressed: step(1)
    Keys.onBacktabPressed: step(-1)
    Keys.onPressed: event => event.accepted = true

    component Label: Text {
        Layout.fillWidth: true
        horizontalAlignment: Text.AlignLeft
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        color: Look.dim
        font.pixelSize: 15
    }
    component Frame_: Rectangle {
        required property Item field

        Layout.fillWidth: true
        radius: Look.control
        color: Look.button
        border.width: field.activeFocus ? 2 : 1
        border.color: field.activeFocus ? Look.focus : Look.edge
    }
    component Line: Frame_ {
        id: line

        property alias text: input.text
        property alias echoMode: input.echoMode
        property alias setting: input.objectName
        property string says

        function forceActiveFocus() {
            input.forceActiveFocus();
        }

        field: input
        implicitHeight: 40

        TextInput {
            id: input

            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            // Addresses and names are read from the left.
            LayoutMirroring.enabled: false
            horizontalAlignment: TextInput.AlignLeft
            verticalAlignment: TextInput.AlignVCenter
            clip: true
            selectByMouse: true
            maximumLength: 200
            color: Look.text
            selectionColor: Look.focus
            selectedTextColor: Look.inkOnFocus
            font.family: "IBM Plex Mono"
            Accessible.name: line.says
            Keys.onReturnPressed: box.save()
            Keys.onEnterPressed: box.save()
        }
    }

    Helper {
        id: helper

        workspace: box.workspace
        document: answer.textDocument
        dim: Look.dim
        link: Look.text
        code: Look.button
        textSize: box.workspace.textSize
        naskh: box.workspace.naskh
        onFound: text => attached.text = text
        onKeyNotKept: box.keyLost = true
        onChanged: if (needsKey && !box.changing)
            box.change()
    }
    Timer {
        id: measureSoon

        interval: 0
        onTriggered: helper.measure()
    }
    Veil {}
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onWheel: wheel => wheel.accepted = true
    }
    Rectangle {
        objectName: "helperCard"
        anchors.centerIn: parent
        width: Math.min(parent.width - 48, 760)
        height: Math.min(parent.height - 48, content.implicitHeight + 40)
        radius: Look.page
        color: Look.notice
        border.color: Look.edge

        ColumnLayout {
            id: content

            anchors.fill: parent
            anchors.margins: 20
            spacing: 12

            Label {
                color: Look.text
                font.pixelSize: Application.font.pixelSize
                font.weight: Font.DemiBold
                text: box.changing ? qsTr("Where the helper asks") : qsTr("Ask the helper")
            }

            // The question.
            Frame_ {
                visible: !box.changing
                field: question
                implicitHeight: Math.min(120, question.implicitHeight + 20)

                Flickable {
                    id: questionPage

                    anchors.fill: parent
                    anchors.margins: 10
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    contentHeight: question.implicitHeight

                    TextEdit {
                        id: question

                        objectName: "helperQuestion"
                        width: questionPage.width
                        wrapMode: TextEdit.Wrap
                        textFormat: TextEdit.PlainText
                        selectByMouse: true
                        color: Look.text
                        selectionColor: Look.focus
                        selectedTextColor: Look.inkOnFocus
                        font: box.workspace.textFont
                        Accessible.name: hint.text
                        onCursorRectangleChanged: questionPage.contentY = Math.max(Math.min(questionPage.contentY, cursorRectangle.y), cursorRectangle.y + cursorRectangle.height - questionPage.height)
                        Keys.onTabPressed: box.step(1)
                        Keys.onBacktabPressed: box.step(-1)
                        Keys.onReturnPressed: event => {
                            if (event.modifiers & Qt.ShiftModifier)
                                event.accepted = false;
                            else
                                box.send();
                        }
                        Keys.onEnterPressed: box.send()
                    }
                }
                Text {
                    id: hint

                    anchors.fill: parent
                    anchors.margins: 10
                    visible: question.text === "" && question.preeditText === ""
                    horizontalAlignment: Text.AlignLeft
                    elide: Text.ElideRight
                    color: Look.dim
                    font: box.workspace.textFont
                    text: attached.text.trim() !== "" ? qsTr("What do you want to do? Leave it empty to have this explained.") : qsTr("What do you want to do?")
                }
            }
            Label {
                visible: !box.changing && box.attaches
                text: qsTr("This is sent, too. Take out what nobody else should read.")
            }
            Frame_ {
                visible: !box.changing && box.attaches
                field: attached
                implicitHeight: Math.min(170, attached.implicitHeight + 20)

                Flickable {
                    id: attachedPage

                    anchors.fill: parent
                    anchors.margins: 10
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    contentHeight: attached.implicitHeight

                    TextEdit {
                        id: attached

                        objectName: "helperAttached"
                        width: attachedPage.width
                        LayoutMirroring.enabled: false
                        horizontalAlignment: TextEdit.AlignLeft
                        wrapMode: TextEdit.WrapAnywhere
                        textFormat: TextEdit.PlainText
                        selectByMouse: true
                        color: Look.text
                        selectionColor: Look.focus
                        selectedTextColor: Look.inkOnFocus
                        font.family: "IBM Plex Mono"
                        font.pixelSize: 14
                        Accessible.name: qsTr("The last command and what it printed")
                        onCursorRectangleChanged: if (activeFocus)
                            attachedPage.contentY = Math.max(Math.min(attachedPage.contentY, cursorRectangle.y), cursorRectangle.y + cursorRectangle.height - attachedPage.height)
                        Keys.onTabPressed: box.step(1)
                        Keys.onBacktabPressed: box.step(-1)
                    }
                }
            }
            Label {
                objectName: "helperWhere"
                visible: !box.changing
                text: qsTr("It goes to %1, model %2, and only when you send it.").arg(box.where).arg(box.workspace.isolated(box.workspace.aiModel))
            }

            // Where it asks.
            Label {
                visible: box.changing
                text: qsTr("Use your own key for the Claude API, which costs money for each question, or a model on this computer. A subscription doesn't work here.")
            }
            Label {
                visible: box.changing
                text: address.says
            }
            Line {
                id: address

                visible: box.changing
                setting: "helperAddress"
                says: qsTr("Address")
            }
            Label {
                visible: box.changing
                text: model.says
            }
            Line {
                id: model

                visible: box.changing
                setting: "helperModel"
                says: qsTr("Model")
            }
            Label {
                visible: box.changing
                text: key.says
            }
            Line {
                id: key

                visible: box.changing
                setting: "helperKey"
                echoMode: TextInput.Password
                says: qsTr("Key. It is kept in the wallet of the desktop, for this address only.")
            }

            // What came back.
            Flickable {
                id: page

                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: 60
                implicitHeight: contentHeight
                visible: !box.changing && helper.answered
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                contentHeight: answer.implicitHeight + 8

                PageMarks {
                    bars: helper.bars
                    codes: helper.codes
                    lines: helper.lines
                    signs: helper.signs
                    textSize: box.workspace.textSize
                }
                TextEdit {
                    id: answer

                    objectName: "helperAnswer"
                    width: page.width
                    readOnly: true
                    textFormat: TextEdit.RichText
                    wrapMode: TextEdit.Wrap
                    selectByMouse: true
                    color: Look.text
                    selectionColor: Look.focus
                    selectedTextColor: Look.inkOnFocus
                    font: box.workspace.textFont
                    Accessible.name: qsTr("Answer")
                    onWidthChanged: measureSoon.restart()
                    onContentHeightChanged: measureSoon.restart()
                    Keys.onTabPressed: box.step(1)
                    Keys.onBacktabPressed: box.step(-1)
                    Keys.onUpPressed: page.contentY = Math.max(0, page.contentY - 60)
                    Keys.onDownPressed: page.contentY = Math.max(0, Math.min(page.contentHeight - page.height, page.contentY + 60))
                }
                Repeater {
                    // By number, so that they stay while more is written.
                    model: helper.codes.length
                    delegate: Row {
                        id: tools

                        required property int index
                        readonly property var area: helper.codes[index] ?? Qt.rect(0, 0, 0, 0)

                        x: area.x + area.width - width - 6
                        y: area.y + 6
                        spacing: 2

                        IconButton {
                            objectName: "putCode"
                            sign: "M2 3l4 4l-4 4M7 11h5"
                            text: qsTr("Put it at the prompt")
                            onClicked: {
                                const line = helper.codeAt(tools.index);
                                box.close();
                                box.workspace.putCommand(line, box.session);
                            }
                        }
                        IconButton {
                            objectName: "copyHelperCode"
                            sign: "M5 5h7v7h-7zM9 5v-3h-7v7h3"
                            text: qsTr("Copy the code")
                            onClicked: helper.copyCode(tools.index)
                        }
                    }
                }
                T.ScrollBar.vertical: T.ScrollBar {
                    visible: page.contentHeight > page.height + 1
                    implicitWidth: 6
                    minimumSize: 0.06
                    contentItem: Rectangle {
                        implicitWidth: 6
                        radius: 3
                        color: Look.dim
                    }
                }
            }
            Label {
                visible: !box.changing && helper.asking && !helper.answered
                text: qsTr("It is thinking…")
            }
            Label {
                objectName: "helperProblem"
                visible: text !== ""
                color: Look.text
                text: box.unsaved ? qsTr("This could not be saved in the settings file.") : helper.problem || (box.keyLost ? qsTr("The wallet stayed shut. The key is forgotten when the terminal closes.") : "")
            }
            Flow {
                Layout.fillWidth: true
                layoutDirection: box.fromRight ? Qt.LeftToRight : Qt.RightToLeft
                spacing: 8

                Choice {
                    id: sendButton

                    objectName: "helperSend"
                    visible: !box.changing && !helper.asking
                    enabled: box.something
                    opacity: enabled ? 1 : 0.5
                    strong: true
                    text: qsTr("Send")
                    onClicked: box.send()
                }
                Choice {
                    id: stopButton

                    objectName: "helperStop"
                    visible: !box.changing && helper.asking
                    strong: true
                    text: qsTr("Stop")
                    onClicked: {
                        helper.stop();
                        question.forceActiveFocus();
                    }
                }
                Choice {
                    id: changeButton

                    objectName: "helperChange"
                    visible: !box.changing && !helper.asking
                    text: qsTr("Change where it asks…")
                    onClicked: box.change()
                }
                Choice {
                    id: closeButton

                    objectName: "helperClose"
                    visible: !box.changing
                    text: qsTr("Close")
                    onClicked: box.close()
                }
                Choice {
                    id: saveButton

                    objectName: "helperSave"
                    visible: box.changing
                    strong: true
                    text: qsTr("Save")
                    onClicked: box.save()
                }
                Choice {
                    id: forgetButton

                    objectName: "helperForget"
                    visible: box.changing
                    text: qsTr("Forget the key")
                    onClicked: {
                        helper.forgetKey();
                        box.back();
                    }
                }
                Choice {
                    id: backButton

                    objectName: "helperBack"
                    visible: box.changing
                    text: qsTr("Cancel")
                    onClicked: box.back()
                }
            }
        }
    }
}
