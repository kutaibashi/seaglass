import QtQuick
import Seaglass

/// A share that follows the mouse: it comes fast and goes slowly.
QtObject {
    id: fade

    required property real to
    property real share: to

    Behavior on share {
        id: change

        enabled: Look.moves

        NumberAnimation {
            duration: change.targetValue > fade.share ? 80 : 190
            easing.type: Easing.OutCubic
        }
    }
}
