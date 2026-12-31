import QtQuick
import QtQuick.Templates as T
import Seaglass

/// One line of a small menu.
T.MenuItem {
    id: item

    /// Stands at the other end.
    property string aside
    /// Colours that are shown before the text, on their ground.
    property color ground: "transparent"
    property var inks: []

    objectName: "menuItem"
    implicitWidth: 248
    implicitHeight: visible ? 36 : 0
    leftPadding: 12
    rightPadding: 12
    Accessible.name: aside ? text + ", " + aside : text
    background: Ground {
        id: ground_

        over: item.highlighted
        ink: Look.focus
    }

    Hand {}
    contentItem: Item {
        ColourStrip {
            id: strip

            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            ground: item.ground
            inks: item.inks
        }
        Text {
            anchors.left: strip.visible ? strip.right : parent.left
            anchors.leftMargin: strip.visible ? 10 : 0
            anchors.right: more.left
            anchors.rightMargin: more.text ? 12 : 0
            height: parent.height
            text: item.text
            font: item.font
            textFormat: Text.PlainText
            elide: Text.ElideRight
            horizontalAlignment: item.aside ? Text.AlignLeft : undefined
            verticalAlignment: Text.AlignVCenter
            color: !item.enabled ? Look.dim : Look.mix(Look.text, Look.inkOnFocus, ground_.share)
        }
        Text {
            id: more

            anchors.right: parent.right
            height: parent.height
            text: item.aside
            textFormat: Text.PlainText
            verticalAlignment: Text.AlignVCenter
            color: Look.mix(Look.dim, Look.inkOnFocus, ground_.share)
        }
    }
    indicator: StateSign {
        x: item.mirrored ? 12 : item.width - width - 12
        y: (item.height - height) / 2
        visible: item.checkable && item.checked
        state_: Workspace.State.Finished
        colour: Look.mix(Look.focus, Look.inkOnFocus, ground_.share)
    }
}
