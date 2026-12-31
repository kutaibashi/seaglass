import QtQuick
import QtQuick.Templates as T
import Seaglass

/// A small menu in the colours of the window.
T.Menu {
    id: menu

    implicitWidth: 260
    implicitHeight: contentItem.implicitHeight + topPadding + bottomPadding
    padding: 6
    margins: 8
    // Close to the pointer, but never outside the window.
    overlap: 1

    delegate: PopItem {}
    contentItem: ListView {
        implicitHeight: contentHeight
        model: menu.contentModel
        // The window may have no room for all of a long one.
        interactive: contentHeight > height
        clip: interactive
        currentIndex: menu.currentIndex
    }
    enter: Transition {
        enabled: Look.moves

        NumberAnimation {
            property: "opacity"
            from: 0
            to: 1
            duration: 80
        }
    }
    background: Rectangle {
        objectName: "menuGround"
        radius: Look.page
        color: Look.notice
        border.color: Look.rim
    }
}
