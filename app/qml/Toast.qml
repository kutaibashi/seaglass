import QtQuick
import Seaglass

/// A few words about what was just done, perhaps with a button that undoes it. They
/// go away by themselves.
Rectangle {
    id: toast

    /// What the button says. Without words there is none.
    property string action

    signal acted

    function say(words: string, time = 2200, does = "") {
        away.interval = time;
        what.text = words;
        action = does;
        visible = true;
        away.restart();
    }

    objectName: "toast"
    visible: false
    width: Math.min(what.implicitWidth + 32 + (does.visible ? does.width + 8 : 0), parent.width - 48)
    height: what.implicitHeight + 18
    // With something to press in it, it is no longer only words.
    radius: action !== "" ? Look.page : height / 2
    color: Look.notice
    border.color: Look.rim

    Text {
        id: what

        objectName: "toastText"
        anchors.left: parent.left
        anchors.leftMargin: 16
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(implicitWidth, toast.width - 32 - (does.visible ? does.width + 8 : 0))
        elide: Text.ElideRight
        textFormat: Text.PlainText
        color: Look.text
        Accessible.role: Accessible.AlertMessage
        Accessible.name: text
    }
    Choice {
        id: does

        objectName: "toastAction"
        anchors.right: parent.right
        anchors.rightMargin: 4
        anchors.verticalCenter: parent.verticalCenter
        visible: toast.action !== ""
        implicitHeight: parent.height - 8
        focusPolicy: Qt.NoFocus
        text: toast.action
        onClicked: {
            toast.visible = false;
            toast.acted();
        }
    }
    // It stays while the mouse is there.
    HoverHandler {
        cursorShape: Qt.ArrowCursor
        onHoveredChanged: {
            if (hovered)
                away.stop();
            else if (toast.visible)
                away.restart();
        }
    }
    Timer {
        id: away

        onTriggered: toast.visible = false
    }
}
