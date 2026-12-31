pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// How much of Claude's limits each account in use has used up, except those
/// that a page tells.
Column {
    id: limits

    required property Workspace workspace
    /// The accounts that a page tells.
    property var told: []
    readonly property bool hasAny: workspace.limits.some(limits => !told.includes(limits.name))

    LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
    LayoutMirroring.childrenInherit: true
    spacing: 8

    component Meter: Item {
        id: meter

        required property int used
        required property string label
        readonly property color ink: used >= 95 ? Look.sideFailed : used >= 80 ? Look.text : Look.sideDim

        visible: used >= 0
        implicitHeight: 28

        Text {
            anchors.left: parent.left
            anchors.right: share.left
            anchors.rightMargin: 4
            elide: Text.ElideRight
            color: Look.sideDim
            font.pixelSize: 14
            text: meter.label
        }
        Text {
            id: share

            anchors.right: parent.right
            color: meter.ink
            font.pixelSize: 14
            font.weight: meter.used >= 80 ? Font.DemiBold : Font.Normal
            text: meter.used + "%"
        }
        Rectangle {
            id: way

            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 4
            radius: 2
            color: Look.sideDim
            opacity: 0.25
        }
        Rectangle {
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            // Even a little shows as a dot.
            width: meter.used <= 0 ? 0 : Math.max(4, way.width * meter.used / 100)
            height: 4
            radius: 2
            color: meter.ink
        }
    }

    Repeater {
        model: limits.workspace.limits

        Item {
            id: account

            required property accountLimits modelData

            objectName: "limits"
            visible: !limits.told.includes(modelData.name)
            width: limits.width
            height: meters.y + meters.height
            Accessible.role: Accessible.StaticText
            Accessible.name: (modelData.name ? modelData.name + ", " : "") + modelData.words

            AssistantIcon {
                id: icon

                objectName: "limitsIcon"
                anchors.left: parent.left
                anchors.verticalCenter: name.verticalCenter
                width: 16
                height: 16
                visible: name.visible
                assistant: "claude"
            }
            Text {
                id: name

                objectName: "limitsAccount"
                visible: text !== ""
                anchors.left: icon.right
                anchors.leftMargin: 8
                anchors.right: parent.right
                elide: Text.ElideRight
                textFormat: Text.PlainText
                horizontalAlignment: Text.AlignLeft
                color: Look.sideDim
                font.pixelSize: 14
                font.weight: Font.DemiBold
                text: account.modelData.name
            }
            Row {
                id: meters

                y: name.visible ? name.height + 2 : 0
                width: parent.width
                spacing: 14

                Meter {
                    objectName: "sessionLimit"
                    width: (meters.width - meters.spacing) / 2
                    used: account.modelData.session
                    label: qsTr("5 hours")
                }
                Meter {
                    objectName: "weekLimit"
                    width: (meters.width - meters.spacing) / 2
                    used: account.modelData.week
                    label: qsTr("Week")
                }
            }
            Ground {
                anchors.fill: parent
                anchors.margins: -5
                z: -1
                over: hover.hovered
                ink: Look.mark(1)
                light: 0.32
            }
            Hand {
                id: hover
            }
            TapHandler {
                onTapped: limits.workspace.refreshLimits()
            }
            Tip {
                objectName: "limitsTip"
                visible: hover.hovered
                z: 5
                longest: 420
                anchors.left: parent.left
                anchors.bottom: parent.top
                anchors.bottomMargin: 8
                text: account.modelData.words
            }
        }
    }
}
