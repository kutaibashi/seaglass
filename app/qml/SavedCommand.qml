pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Seaglass

/// Saves a command to use again, or asks for what goes into its blanks. It is
/// put at the prompt then, and never run.
Item {
    id: form

    required property Workspace workspace
    /// The command with its blanks. Empty while a new one is written.
    property string command
    property int session: 0
    readonly property bool fills: names.length > 0
    property var names: []
    property string project

    signal closed

    /// Asks for a command to save.
    function keep(line: string) {
        command = "";
        names = [];
        session = workspace.focused;
        project = workspace.projectOf(session);
        show();
        const field = fields.itemAt(0).field;
        field.text = line;
        field.selectAll();
        field.forceActiveFocus();
    }
    /// Asks for what goes into the blanks.
    function fill(line: string) {
        command = line;
        names = workspace.blanks(line);
        show();
        for (let at = 0; at < fields.count; ++at)
            fields.itemAt(at).field.text = "";
        fields.itemAt(0).field.forceActiveFocus();
    }
    function show() {
        visible = true;
    }
    function close() {
        visible = false;
        closed();
    }
    function values(): var {
        const all = [];
        for (let at = 0; at < fields.count; ++at)
            all.push(fields.itemAt(at)?.field.text ?? "");
        return all;
    }
    /// Enter goes to the next blank that is empty, and then it is done.
    function next(from: int) {
        for (let at = from + 1; at < fields.count; ++at) {
            if (fields.itemAt(at).field.text === "")
                return fields.itemAt(at).field.forceActiveFocus();
        }
        if (fills)
            put();
        else
            save(0);
    }
    function put() {
        const line = workspace.filled(command, values());
        close();
        workspace.putCommand(line);
    }
    function save(where: int) {
        const line = values()[0];
        if (line.trim() === "")
            return;
        close();
        workspace.keepText(line, true, where);
    }

    objectName: "savedCommand"
    visible: false
    Veil {}
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onWheel: wheel => wheel.accepted = true
    }
    Keys.onEscapePressed: close()
    Keys.onPressed: event => event.accepted = true

    Rectangle {
        objectName: "savedCommandCard"
        anchors.centerIn: parent
        width: Math.min(parent.width - 48, 620)
        height: content.implicitHeight + 40
        radius: Look.page
        color: Look.notice
        border.color: Look.edge

        ColumnLayout {
            id: content

            anchors.fill: parent
            anchors.margins: 20
            spacing: 12

            Text {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignLeft
                color: Look.text
                font.weight: Font.DemiBold
                text: form.fills ? qsTr("Fill in the command") : qsTr("Save a command to use again")
            }
            Repeater {
                id: fields

                model: form.fills ? form.names : [""]
                delegate: ColumnLayout {
                    id: entry

                    required property string modelData
                    required property int index
                    readonly property alias field: field

                    Layout.fillWidth: true
                    spacing: 4

                    Text {
                        Layout.fillWidth: true
                        visible: entry.modelData !== ""
                        horizontalAlignment: Text.AlignLeft
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        color: Look.dim
                        font.pixelSize: 15
                        text: entry.modelData
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 40
                        radius: Look.control
                        color: Look.button
                        border.width: field.activeFocus ? 2 : 1
                        border.color: field.activeFocus ? Look.focus : Look.edge

                        TextInput {
                            id: field

                            objectName: "commandField"
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            verticalAlignment: TextInput.AlignVCenter
                            // Commands are read from the left.
                            horizontalAlignment: TextInput.AlignLeft
                            LayoutMirroring.enabled: false
                            clip: true
                            selectByMouse: true
                            maximumLength: 4000
                            color: Look.text
                            selectionColor: Look.focus
                            selectedTextColor: Look.inkOnFocus
                            font.family: "IBM Plex Mono"
                            Accessible.name: entry.modelData || qsTr("Command")
                            Keys.onReturnPressed: event => form.next(entry.index)
                            Keys.onEnterPressed: event => form.next(entry.index)
                            KeyNavigation.tab: fields.itemAt(entry.index + 1)?.field ?? last
                        }
                    }
                }
            }
            Text {
                objectName: "commandNote"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignLeft
                textFormat: Text.PlainText
                color: Look.dim
                font.family: form.fills ? "IBM Plex Mono" : Application.font.family
                font.pixelSize: 15
                text: form.fills ? form.workspace.filled(form.command, form.values()) : qsTr("Write %1 where something is filled in each time.").arg(form.workspace.isolated("{{" + qsTr("name") + "}}"))
            }
            Flow {
                Layout.fillWidth: true
                layoutDirection: Application.layoutDirection === Qt.RightToLeft ? Qt.LeftToRight : Qt.RightToLeft
                spacing: 8

                Choice {
                    id: last

                    objectName: "commandDone"
                    strong: true
                    text: form.fills ? qsTr("Put it at the prompt") : qsTr("Save")
                    onClicked: form.fills ? form.put() : form.save(0)
                }
                Choice {
                    objectName: "commandForProject"
                    visible: !form.fills && form.project !== ""
                    text: qsTr("Only for %1").arg(form.workspace.isolated(form.project))
                    onClicked: form.save(form.session)
                }
                Choice {
                    objectName: "commandCancel"
                    text: qsTr("Cancel")
                    onClicked: form.close()
                }
            }
        }
    }
}
