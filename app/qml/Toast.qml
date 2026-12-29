import QtQuick
import Seaglass

/// A few words about what was just done. They go away by themselves.
Rectangle {
    id: toast

    function say(words: string, time = 2200) {
        away.interval = time;
        what.text = words;
        visible = true;
        away.restart();
    }

    objectName: "toast"
    visible: false
    width: Math.min(what.implicitWidth + 32, parent.width - 48)
    height: what.implicitHeight + 18
    radius: height / 2
    color: Look.notice
    border.color: Look.rim

    Text {
        id: what

        objectName: "toastText"
        anchors.centerIn: parent
        width: Math.min(implicitWidth, toast.width - 32)
        elide: Text.ElideRight
        textFormat: Text.PlainText
        color: Look.text
        Accessible.role: Accessible.AlertMessage
        Accessible.name: text
    }
    Timer {
        id: away

        onTriggered: toast.visible = false
    }
}
