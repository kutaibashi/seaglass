import QtQuick
import Seaglass

/// The window in small, in the colours of a tint by night or day.
Item {
    id: small

    /// See `Look.coloursOf`.
    required property var colours

    component Bar: Rectangle {
        height: 4
        radius: 2
    }

    clip: true

    Rectangle {
        // It is drawn 160 wide, and as high as there is room.
        width: 160
        height: 84
        radius: 5
        color: small.colours.side
        border.color: small.colours.edge

        Bar {
            x: 9
            y: 16
            width: 24
            color: small.colours.sideDim
        }
        Rectangle {
            x: 7
            y: 26
            width: 30
            height: 12
            radius: 3
            color: small.colours.session

            Bar {
                x: 4
                y: 4
                width: 18
                color: small.colours.text
            }
        }
        Bar {
            x: 11
            y: 46
            width: 20
            color: small.colours.sideDim
        }
        Rectangle {
            x: 43
            y: 10
            width: 109
            height: 66
            radius: 4
            color: small.colours.session
            border.color: small.colours.edge

            Bar {
                x: 10
                y: 12
                width: 6
                height: 5
                color: small.colours.focus
            }
            Bar {
                x: 21
                y: 12
                width: 50
                height: 5
                color: small.colours.text
            }
            Bar {
                x: 10
                y: 25
                width: 84
                color: small.colours.dim
                opacity: 0.6
            }
            Bar {
                x: 10
                y: 37
                width: 60
                color: small.colours.finished
            }
            Bar {
                x: 10
                y: 49
                width: 38
                color: small.colours.waits
            }
        }
    }
}
