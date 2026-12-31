pragma Singleton

import QtQuick

/// Joins the buttons for speaking, wherever they are, with what listens in their
/// window.
QtObject {
    /// Where the text goes that is being spoken, or nothing.
    property Item into: null

    /// A button is pressed, whose text goes there, and let go again.
    signal pressed(place: Item)
    signal released
}
