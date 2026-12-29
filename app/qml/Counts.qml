import QtQuick
import Seaglass

/// Lines that are new and lines that are gone.
Row {
    id: counts

    required property int added
    required property int removed
    /// Keeps a sign before its number, whatever stands around it.
    readonly property string fromLeft: "\u200e"

    // A sign stands before its number in every language.
    LayoutMirroring.enabled: false
    spacing: 8
    baselineOffset: more.baselineOffset

    Text {
        id: more

        visible: counts.added > 0
        color: Look.finished
        font.pixelSize: 14
        text: counts.fromLeft + "+" + counts.added
    }
    Text {
        visible: counts.removed > 0
        color: Look.failed
        font.pixelSize: 14
        text: counts.fromLeft + "\u2212" + counts.removed
    }
}
