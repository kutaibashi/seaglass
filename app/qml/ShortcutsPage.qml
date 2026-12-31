pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// What the keys do, and how one gives them something else to do.
FocusScope {
    id: page

    required property Workspace workspace
    /// It lies over the settings, so it has a name and a way back.
    property bool over: false
    property var shortcuts: []
    /// The one that waits for its new keys, or -1.
    property int waits: -1
    /// Keys that do something else now, until they are pressed again.
    property string taken
    property string said

    signal finished

    function look() {
        shortcuts = names.shortcuts();
    }
    function begin() {
        look();
        waits = -1;
        said = "";
        list.currentIndex = 0;
        list.positionViewAtBeginning();
        list.forceActiveFocus();
    }
    function wait(at: int) {
        list.currentIndex = at;
        waits = at;
        taken = "";
        said = qsTr("Esc leaves it as it is, Delete takes the keys away, and Backspace brings back the usual ones.");
        catcher.forceActiveFocus();
    }
    function end() {
        waits = -1;
        taken = "";
        said = "";
        list.forceActiveFocus();
    }
    /// What an act is called, or empty text.
    function nameOf(act: int): string {
        return shortcuts.find(shortcut => shortcut.act === act)?.text ?? "";
    }
    function give(keys: string, now: int) {
        const act = shortcuts[waits].act;
        if (keys !== "" && now !== Workspace.Act.None && now !== act && taken !== keys) {
            taken = keys;
            said = qsTr("%1 already does this: %2. Press it again to use it here.").arg("\u2068" + keys + "\u2069").arg(nameOf(now));
            return;
        }
        workspace.changeKeys(act, keys);
        look();
        end();
    }

    Library {
        id: names

        workspace: page.workspace
    }

    onVisibleChanged: {
        waits = -1;
        said = "";
        if (visible)
            look();
    }

    Text {
        id: title

        x: 24
        y: 20
        width: parent.width - 48 - back.width
        visible: page.over
        horizontalAlignment: Text.AlignLeft
        color: Look.text
        font.weight: Font.DemiBold
        text: qsTr("Shortcuts")
    }
    Choice {
        id: back

        objectName: "leaveShortcuts"
        anchors.right: parent.right
        anchors.rightMargin: 24
        anchors.verticalCenter: title.verticalCenter
        visible: page.over
        activeFocusOnTab: false
        text: qsTr("Back")
        onClicked: page.finished()
        Keys.onTabPressed: list.forceActiveFocus()
        Keys.onBacktabPressed: list.forceActiveFocus()
        Keys.onEscapePressed: page.finished()
    }
    Text {
        id: hint

        objectName: "shortcutsHint"
        x: 24
        anchors.top: page.over ? title.bottom : parent.top
        anchors.topMargin: 10
        width: parent.width - 48
        horizontalAlignment: Text.AlignLeft
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        color: page.taken !== "" ? Look.text : Look.dim
        font.pixelSize: 15
        text: page.said !== "" ? page.said : qsTr("Choose one, then press its new keys.")
        Accessible.role: Accessible.StaticText
        Accessible.name: text
    }
    KeyCatcher {
        id: catcher

        objectName: "keyCatcher"
        workspace: page.workspace
        onGaveUp: page.end()
        onCleared: page.give("", Workspace.Act.None)
        onUsual: {
            const act = page.shortcuts[page.waits].act;
            const keys = page.workspace.usualKeys(act);
            const holder = page.shortcuts.find(shortcut => shortcut.keys === keys);
            page.give(keys, holder ? holder.act : Workspace.Act.None);
        }
        onCaught: (keys, now) => {
            if (keys === "")
                page.said = qsTr("These are needed for writing. Hold Ctrl, Alt or Meta with a key.");
            else
                page.give(keys, now);
        }
        onActiveFocusChanged: if (!activeFocus && page.waits >= 0)
            page.waits = -1
    }
    ListView {
        id: list

        objectName: "shortcuts"
        focus: true
        anchors.top: hint.bottom
        anchors.topMargin: 10
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 12
        x: 12
        width: parent.width - 24
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        keyNavigationEnabled: false
        highlightMoveDuration: 0
        model: page.shortcuts

        /// Beside the settings, the keyboard goes on to what stands around it.
        function leave(event: var) {
            if (page.over)
                back.forceActiveFocus();
            else
                event.accepted = false;
        }

        Keys.onDownPressed: incrementCurrentIndex()
        Keys.onUpPressed: decrementCurrentIndex()
        Keys.onTabPressed: event => leave(event)
        Keys.onBacktabPressed: event => leave(event)
        Keys.onEscapePressed: page.finished()
        Keys.onReturnPressed: page.wait(currentIndex)
        Keys.onEnterPressed: page.wait(currentIndex)
        Keys.onSpacePressed: page.wait(currentIndex)

        delegate: Ground {
            id: row

            required property int index
            required property var modelData
            readonly property bool waits: index === page.waits
            readonly property bool marked: index === list.currentIndex && (list.activeFocus || waits)

            objectName: "shortcut"
            width: list.width
            height: Math.max(40, words.height + 14)
            over: area.containsMouse
            ink: Look.button
            light: 0.45
            border.width: marked ? 2 : 0
            border.color: Look.focus
            Accessible.role: Accessible.Button
            Accessible.name: words.text + ": " + (waits ? asks.text : cap.keys !== "" ? cap.keys : qsTr("no keys"))
            Accessible.focusable: true
            Accessible.focused: marked
            Accessible.onPressAction: page.wait(index)

            Text {
                id: words

                x: Application.layoutDirection === Qt.RightToLeft ? parent.width - width - 12 : 12
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - end.width - 36
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: Look.text
                text: row.modelData.text
            }
            Item {
                id: end

                x: Application.layoutDirection === Qt.RightToLeft ? 12 : parent.width - width - 12
                anchors.verticalCenter: parent.verticalCenter
                width: row.waits ? asks.implicitWidth : cap.visible ? cap.width : 0
                height: 24

                Text {
                    id: asks

                    anchors.verticalCenter: parent.verticalCenter
                    visible: row.waits
                    color: Look.text
                    font.pixelSize: 15
                    text: qsTr("Press the new keys")
                }
                KeyCap {
                    id: cap

                    visible: keys !== "" && !row.waits
                    keys: row.modelData.keys
                }
            }
            MouseArea {
                id: area

                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: page.wait(row.index)
            }
        }
    }
}
