import QtQuick
import Seaglass

/// Looks for a text in one session.
Rectangle {
    id: bar

    required property Workspace workspace
    required property TerminalView view
    /// Claude Code runs here, whose older messages left the screen.
    required property bool claude
    readonly property bool hasKeyboard: field.activeFocus || asPattern.activeFocus || inAll.activeFocus || places.activeFocus
    /// Where the text begins.
    required property point corner
    /// In the upper corner it would lie over the current place.
    readonly property bool hides: {
        const area = view.currentArea;
        return area.width > 0 && corner.y + area.y < 46 + height && corner.x + area.x < x + width && corner.x + area.x + area.width > x;
    }

    /// The text is a pattern.
    property bool pattern: false
    /// The other sessions are looked through as well.
    property bool all: false
    /// Those of them that have it, or nothing while they are asked.
    property var others: undefined

    /// The person looks for the words everywhere.
    signal everywhereRequested(string words)
    /// The person goes to what was found in another session.
    signal elsewhereRequested(int session, string words, bool pattern)

    function open() {
        visible = true;
        field.forceActiveFocus();
        field.selectAll();
        if (field.text)
            look();
    }
    /// Opens with these words, which were found from another session.
    function openWith(words: string, asPattern: bool) {
        pattern = asPattern;
        all = true;
        field.text = words;
        open();
    }
    function look() {
        view.find(field.text, 0, pattern);
        others = undefined;
        if (all && field.text)
            soon.restart_();
        else
            soon.stop();
    }
    function close() {
        visible = false;
        soon.stop();
        view.endFind();
        view.forceActiveFocus();
    }
    function step(places: int) {
        if (field.text)
            view.find(field.text, places, pattern);
    }

    onPatternChanged: if (visible)
        look()
    onAllChanged: if (visible)
        look()

    /// One way to search, which is on or off.
    component Way: Choice {
        property bool on

        implicitHeight: 30
        strong: on
        focusPolicy: Qt.NoFocus
        Accessible.checkable: true
        Accessible.checked: on
        Keys.onEscapePressed: bar.close()
    }
    /// Asks the others when the person stops typing, and then waits for them.
    Timer {
        id: soon

        property bool asked: false

        function restart_() {
            asked = false;
            restart();
        }

        interval: asked ? 30 : 150
        repeat: true
        onRunningChanged: asked = false
        onTriggered: {
            if (asked) {
                const found = bar.workspace.countedElsewhere();
                if (found === undefined)
                    return;
                bar.others = found;
                stop();
                return;
            }
            bar.workspace.countElsewhere(bar.view.session, field.text, bar.pattern);
            asked = true;
        }
    }

    objectName: "findBar"
    visible: false
    width: Math.min(parent.width - 28, 400)
    height: content.height
    radius: Look.page
    color: Look.notice
    border.color: hasKeyboard ? Look.focus : Look.edge

    // A click beside the field is none on the text below.
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        acceptedButtons: Qt.AllButtons
        onPressed: field.forceActiveFocus()
        onWheel: wheel => wheel.accepted = true
    }
    Column {
        id: content

        width: parent.width

        Item {
            width: parent.width
            height: 44

            TextInput {
                id: field

                objectName: "findText"
                anchors.left: parent.left
                anchors.leftMargin: 16
                anchors.right: count.left
                anchors.rightMargin: 10
                height: parent.height
                verticalAlignment: TextInput.AlignVCenter
                clip: true
                selectByMouse: true
                maximumLength: 300
                color: Look.text
                selectionColor: Look.focus
                selectedTextColor: Look.inkOnFocus
                Accessible.name: hint.text
                onTextChanged: if (bar.visible)
                    bar.look()
                Keys.onTabPressed: asPattern.forceActiveFocus()
                Keys.onBacktabPressed: (places.visible ? places : inAll).forceActiveFocus()
                Keys.onPressed: event => {
                    switch (event.key) {
                    case Qt.Key_Escape:
                        bar.close();
                        break;
                    case Qt.Key_Return:
                    case Qt.Key_Enter:
                        // It begins at the end, so on is up.
                        bar.step(event.modifiers & Qt.ShiftModifier ? 1 : -1);
                        break;
                    case Qt.Key_Up:
                        bar.step(-1);
                        break;
                    case Qt.Key_Down:
                        bar.step(1);
                        break;
                    default:
                        return;
                    }
                    event.accepted = true;
                }
            }
            Text {
                id: hint

                anchors.left: field.left
                anchors.right: field.right
                anchors.verticalCenter: parent.verticalCenter
                visible: field.text === "" && field.preeditText === ""
                elide: Text.ElideRight
                color: Look.dim
                text: qsTr("Find in this session")
            }
            Text {
                id: count

                objectName: "findCount"
                anchors.right: buttons.left
                anchors.rightMargin: 6
                anchors.verticalCenter: parent.verticalCenter
                visible: text !== ""
                color: Look.dim
                text: !field.text || !bar.view.findKnown ? "" : bar.view.findWrong ? qsTr("No pattern yet") : bar.view.findCount === 0 ? qsTr("Not found") : qsTr("%1 of %2").arg(bar.view.findCurrent).arg(bar.view.findCount)
            }
            Row {
                id: buttons

                anchors.right: parent.right
                anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter

                IconButton {
                    objectName: "findUp"
                    sign: "M3 9l4-4 4 4"
                    text: qsTr("The one above")
                    onClicked: bar.step(-1)
                }
                IconButton {
                    objectName: "findDown"
                    sign: "M3 5l4 4 4-4"
                    text: qsTr("The one below")
                    onClicked: bar.step(1)
                }
                IconButton {
                    objectName: "findClose"
                    sign: "M3 3l8 8M11 3l-8 8"
                    text: qsTr("Close the search")
                    onClicked: bar.close()
                }
            }
        }
        Row {
            id: ways

            leftPadding: 8
            bottomPadding: 8
            spacing: 6

            Way {
                id: asPattern

                objectName: "findPattern"
                text: qsTr("Pattern")
                on: bar.pattern
                onClicked: bar.pattern = !bar.pattern
                Keys.onTabPressed: inAll.forceActiveFocus()
                Keys.onBacktabPressed: field.forceActiveFocus()
            }
            Way {
                id: inAll

                objectName: "findAll"
                text: qsTr("All sessions")
                on: bar.all
                onClicked: bar.all = !bar.all
                Keys.onTabPressed: (places.visible ? places : field).forceActiveFocus()
                Keys.onBacktabPressed: asPattern.forceActiveFocus()
            }
        }
        Text {
            objectName: "findNowhere"
            width: parent.width
            visible: bar.all && field.text !== "" && bar.others !== undefined && bar.others.length === 0
            leftPadding: 16
            rightPadding: 16
            bottomPadding: 12
            horizontalAlignment: Text.AlignLeft
            color: Look.dim
            font.pixelSize: 15
            text: qsTr("In no other session")
        }
        ListView {
            id: places

            objectName: "findOthers"
            width: parent.width
            visible: bar.all && places.count > 0
            height: visible ? Math.min(places.count, 5) * 36 + 8 : 0
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            keyNavigationEnabled: true
            Keys.onReturnPressed: (currentItem as PopItem)?.clicked()
            Keys.onEnterPressed: (currentItem as PopItem)?.clicked()
            Keys.onEscapePressed: bar.close()
            Keys.onTabPressed: field.forceActiveFocus()
            Keys.onBacktabPressed: inAll.forceActiveFocus()
            model: bar.all ? bar.others ?? [] : []
            delegate: PopItem {
                id: other

                required property var modelData

                objectName: "findOther"
                x: 6
                width: places.width - 12
                text: modelData.name
                aside: modelData.count
                highlighted: hovered || ListView.isCurrentItem && places.activeFocus
                focusPolicy: Qt.NoFocus
                onClicked: bar.elsewhereRequested(modelData.session, field.text, bar.pattern)
            }
        }
        Item {
            width: parent.width
            height: 46
            visible: bar.claude

            Choice {
                objectName: "findOlder"
                x: 8
                width: parent.width - 16
                focusPolicy: Qt.NoFocus
                text: qsTr("Search older messages")
                onClicked: {
                    bar.close();
                    bar.everywhereRequested(field.text);
                }
            }
        }
    }
}
