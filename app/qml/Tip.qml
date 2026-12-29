import QtQuick
import Seaglass

/// A few words about something, next to it while the mouse is there.
Rectangle {
    id: tip

    property alias text: words.text
    /// No line gets longer.
    property real longest: 320

    width: Math.min(words.implicitWidth, longest - 24) + 24
    height: words.height + 16
    radius: Look.control
    color: Look.notice
    border.color: Look.rim

    Text {
        id: words

        x: 12
        y: 8
        width: tip.width - 24
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        horizontalAlignment: Text.AlignLeft
        color: Look.text
        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
    }
}
