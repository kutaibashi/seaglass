pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import Seaglass

/// One of many, in a menu. The keyboard opens it like any button.
Choice {
    id: chooser

    required property string name
    /// What there is: `value`, `text` and perhaps `family`, the font of the word, or
    /// `ground` and `inks`, colours to show beside it.
    required property var choices
    required property var value

    readonly property int at: choices.findIndex(choice => choice.value === value)

    signal picked(var value)

    text: at >= 0 ? choices[at].text : String(value)
    rightPadding: mirrored ? 0 : 20
    leftPadding: mirrored ? 20 : 0
    activeFocusOnTab: false
    Accessible.role: Accessible.ComboBox
    Accessible.name: name + ": " + text
    onClicked: {
        forceActiveFocus();
        menu.popup(chooser, mirrored ? width - menu.width : 0, height + 4, menu.itemAt(Math.max(0, at)));
    }

    Shape {
        x: chooser.mirrored ? 12 : chooser.width - width - 12
        y: (chooser.height - height) / 2
        width: 10
        height: 6
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeColor: Look.dim
            strokeWidth: 1.8
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg {
                path: "M1 1l4 4l4 -4"
            }
        }
    }
    PopMenu {
        id: menu

        objectName: "chooserMenu"

        Instantiator {
            model: chooser.choices
            delegate: PopItem {
                required property int index
                required property var modelData

                text: modelData.text
                font.family: modelData.family ?? Application.font.family
                ground: modelData.ground ?? "transparent"
                inks: modelData.inks ?? []
                checkable: true
                checked: index === chooser.at
                onTriggered: chooser.picked(modelData.value)
            }
            onObjectAdded: (index, object) => menu.insertItem(index, object)
            onObjectRemoved: (index, object) => menu.removeItem(object)
        }
    }
}
