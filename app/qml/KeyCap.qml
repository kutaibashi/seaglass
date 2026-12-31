import QtQuick
import Seaglass

/// Keys as they are on a keyboard. Nothing without any.
Rectangle {
    id: cap

    property alias keys: words.text

    visible: keys !== ""
    implicitWidth: words.implicitWidth + 16
    implicitHeight: 24
    radius: 4
    color: Look.button
    border.color: Look.rim

    Text {
        id: words

        anchors.centerIn: parent
        // They are read from the left in every language.
        textFormat: Text.PlainText
        color: Look.text
        font.pixelSize: 14
    }
}
