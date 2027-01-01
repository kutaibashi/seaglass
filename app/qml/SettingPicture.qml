pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import Seaglass

/// A small drawing of the window with what a setting does in it: grey while that is
/// off, in colour while it is on. It can play how the thing comes.
Item {
    id: picture

    /// Which one, see `drawings`.
    required property string of
    required property bool on
    readonly property var drawing: drawings[of] ?? null

    /// Shows how it comes.
    function play() {
        if (Look.moves && drawing)
            comes.restart();
    }

    // Everything is drawn in 96 by 60. A part is a box, a line, a path or a word.
    function box(x: real, y: real, w: real, h: real, fill: string, radius = 2, line = "", share = 1): var {
        return {
            x: x,
            y: y,
            w: w,
            h: h,
            fill: fill,
            radius: radius,
            line: line,
            share: share
        };
    }
    /// A line of text.
    function words(x: real, y: real, w: real, ink = "dim"): var {
        return box(x, y, w, 3, ink, 1.5, "", ink === "dim" ? 0.5 : 1);
    }
    function path(way: string, ink: string, wide = 1.5, fill = ""): var {
        return {
            way: way,
            ink: ink,
            wide: wide,
            fill: fill,
            share: 1
        };
    }
    function word(text: string, x: real, y: real, ink = "inkOnFocus", size = 9): var {
        return {
            text: text,
            x: x,
            y: y,
            ink: ink,
            size: size,
            share: 1
        };
    }
    /// The window: its sidebar, and the page beside it.
    function room(side = [words(5, 12, 14), words(5, 20, 11), words(5, 28, 14)]): var {
        return [box(0, 0, 96, 60, "side", 5, "rim"), ...side, box(24, 6, 68, 50, "session", 3)];
    }
    readonly property var text: [words(30, 14, 40), words(30, 22, 52), words(30, 30, 34), words(30, 38, 46)]

    /// Of each: `base` is always there, `new` is what the setting brings and comes from
    /// `from`, and `old` was in its place. `asIs` is the same in both directions.
    readonly property var drawings: ({
            solid: {
                base: [...room(), path("M24 53V43l10-11 8 8 13-15v31H27a3 3 0 0 1-3-3z", "finished", 0, "finished"), box(32, 12, 8, 8, "waits", 4), words(30, 25, 16, "text")],
                new: [box(58, 6, 34, 50, "session", 3), words(64, 14, 22, "text"), words(64, 22, 16), words(64, 30, 20)],
                from: 0
            },
            arrows: {
                base: [...room(), word("سلام", 76, 20, "text", 12)],
                new: [path("M80 42H50m7-6-7 6 7 6", "focus")],
                from: 0,
                asIs: true
            },
            voice: {
                base: [...room(), words(30, 14, 5, "focus")],
                new: [words(38, 14, 34, "text"), ...[4, 9, 15, 7, 18, 11, 16, 6, 10, 4].map((tall, at) => box(38 + at * 4, 36 - tall / 2, 2, tall, "focus", 1))],
                from: 0
            },
            alerts: {
                base: [...room(), ...text],
                new: [box(50, 3, 43, 17, "notice", 3, "rim"), box(54, 8.5, 6, 6, "waits", 3), words(64, 7, 22, "text"), words(64, 13, 15)],
                from: -8
            },
            remind: {
                base: [...room(), ...text, box(50, 3, 43, 17, "notice", 3, "rim", 0.5), words(64, 10, 18)],
                new: [box(44, 24, 43, 17, "notice", 3, "rim"), box(48, 29.5, 6, 6, "waits", 3), words(58, 28, 22, "text"), words(58, 34, 15)],
                from: -8
            },
            sound: {
                base: [...room(), box(34, 14, 48, 32, "notice", 3, "rim"), path("M42 27h4l6-5v16l-6-5h-4z", "dim", 0, "text")],
                new: [path("M58 25a7 7 0 0 1 0 10M63 21a13 13 0 0 1 0 18", "focus", 2)],
                from: 0
            },
            clean: {
                base: room(),
                old: [words(36, 14, 40), words(36, 21, 34), words(36, 28, 40), words(36, 35, 26)],
                new: [words(28, 14, 60, "text"), words(28, 21, 60, "text"), words(28, 28, 22, "text"), box(28, 37, 16, 7, "", 1, "focus"), box(46, 37, 16, 7, "", 1, "focus"), box(64, 37, 16, 7, "", 1, "focus")],
                from: 0
            },
            shorter: {
                base: [...room(), ...text],
                new: [box(34, 42, 50, 11, "notice", 5, "rim"), box(38, 44.5, 14, 6, "focus"), words(56, 46, 22, "text")],
                from: 5
            },
            servers: {
                base: room(),
                new: [box(30, 11, 56, 38, "notice", 3, "rim"), path("M35 17h9v5h-9zM35 24h9v5h-9z", "focus", 1.2), words(49, 21, 24, "text"), path("M35 34h9v5h-9zM35 41h9v5h-9z", "dim", 1.2), words(49, 38, 30)],
                from: 5
            },
            keepRunning: {
                base: [box(20, 4, 72, 38, "side", 4, "rim", 0.5), path("M82 9l5 5m0-5-5 5", "dim")],
                new: [box(4, 26, 58, 30, "session", 4, "focus"), words(11, 34, 30, "text"), words(11, 42, 22), path("M50 44a5 5 0 1 1-5-5", "finished")],
                from: 5
            },
            output: {
                base: [...room(), words(30, 42, 6, "focus"), words(39, 42, 24, "text")],
                new: [words(30, 12, 40), words(30, 19, 50), words(30, 26, 30), path("M30 35h56", "focus", 1)],
                from: -5
            },
            away: {
                base: [...room(), words(30, 34, 40), words(30, 42, 52)],
                new: [box(27, 9, 62, 18, "notice", 3, "rim"), words(32, 13, 24, "text"), words(32, 19, 44)],
                from: -6
            },
            limits: {
                base: [...room([words(5, 12, 14), words(5, 20, 11)]), ...text],
                new: [words(4, 41, 16), words(4, 41, 10, "focus"), words(4, 48, 16), words(4, 48, 13, "focus")],
                from: 5
            },
            calls: {
                base: [...room(), words(29, 14, 24), words(29, 22, 20), words(29, 30, 25)],
                new: [box(58, 6, 34, 50, "session", 3, "rim"), box(62, 12, 5, 5, "focus", 2.5), words(70, 13, 17, "text"), box(62, 23, 5, 5, "finished", 2.5), words(70, 24, 13, "text"), box(62, 34, 5, 5, "focus", 2.5), words(70, 35, 16, "text")],
                from: 5
            },
            answers: {
                base: [...room(), words(30, 12, 40, "text")],
                new: [box(28, 20, 60, 9, "", 2, "rim"), box(30, 22, 5, 5, "focus", 1), words(38, 23, 30), box(28, 31, 60, 9, "", 2, "rim"), box(30, 33, 5, 5, "dim", 1), words(38, 34, 36), box(28, 42, 60, 9, "", 2, "rim"), box(30, 44, 5, 5, "dim", 1), words(38, 45, 20)],
                from: 0
            },
            awake: {
                base: [...room(), words(30, 12, 5, "focus"), words(38, 12, 30, "text"), path("M62 23a13 13 0 1 0 11 20 11 11 0 0 1-11-20z", "dim", 0, "dim")],
                new: [path("M45 22l30 28", "session", 6), path("M45 22l30 28", "focus", 2.5)],
                from: 0
            },
            guide: {
                base: [...room(), words(30, 14, 6, "focus"), words(39, 14, 26, "text")],
                new: [box(24, 44, 68, 12, "notice", 3, "rim"), words(30, 48.5, 46, "text")],
                from: 5
            },
            careful: {
                base: [...room(), words(30, 14, 6, "focus"), words(39, 14, 30, "failed")],
                new: [box(34, 26, 48, 24, "notice", 3, "rim"), words(40, 31, 34, "text"), box(40, 39, 15, 6, "focus"), box(58, 39, 15, 6, "dim", 2, "", 0.5)],
                from: 5
            },
            copy: {
                base: [...room(), ...text],
                new: [box(38, 24, 17, 14, "focus", 3), word("C", 46.5, 31), box(60, 24, 17, 14, "focus", 3), word("V", 68.5, 31)],
                from: 5,
                asIs: true
            },
            tasks: {
                base: room(),
                new: [box(30, 11, 56, 38, "notice", 3, "rim"), words(35, 16, 34, "text"), path("M31 23.5h54", "rim", 1), words(35, 29, 40), words(35, 37, 6, "focus"), words(44, 37, 26, "focus")],
                from: 5
            },
            onTop: {
                base: [...room(), words(30, 24, 40), words(30, 31, 52), words(30, 38, 34), words(30, 45, 46)],
                new: [box(26, 8, 64, 11, "notice", 2, "rim"), words(30, 12, 5, "focus"), words(38, 12, 28, "text")],
                from: -7
            },
            easyWidth: {
                base: room(),
                old: [words(28, 14, 60), words(28, 22, 54), words(28, 30, 60), words(28, 38, 40)],
                new: [words(41, 14, 34, "text"), words(41, 22, 30), words(41, 30, 34), words(41, 38, 32), words(41, 46, 20), path("M35 11v40M81 11v40", "focus", 1)],
                from: 0
            },
            fold: {
                base: room(),
                old: [words(30, 12, 26, "text"), words(30, 18, 50), words(30, 24, 40), words(30, 30, 52), words(30, 36, 26, "text"), words(30, 42, 46), words(30, 48, 30)],
                new: [path("M31 12l3 3-3 3M31 26l3 3-3 3M31 40l3 3-3 3", "focus"), words(39, 13.5, 30, "text"), words(80, 13.5, 6), words(39, 27.5, 22, "text"), words(80, 27.5, 6), words(39, 41.5, 36, "text"), words(80, 41.5, 6)],
                from: 0
            },
            select: {
                base: [...room(), words(30, 14, 52), words(30, 34, 46), box(36, 21, 30, 8, "focus", 1.5), words(39, 23.5, 24, "session")],
                new: [box(66, 34, 13, 15, "notice", 2, "rim"), box(71, 38, 13, 15, "notice", 2, "rim"), words(74, 42, 7, "dim"), words(74, 47, 5, "dim")],
                from: 5
            },
            hints: {
                base: [...room(), ...text],
                new: [box(28, 11, 10, 9, "focus"), word("a", 33, 15), box(28, 27, 10, 9, "focus"), word("s", 33, 31), box(58, 35, 10, 9, "focus"), word("d", 63, 39)],
                from: 0
            },
            commandBox: {
                base: [...room(), words(30, 12, 40), words(30, 19, 30)],
                new: [box(28, 24, 40, 14, "notice", 2, "rim"), words(32, 28, 26, "focus"), words(32, 33, 20), box(28, 41, 60, 11, "notice", 3, "rim"), words(32, 45, 16, "text")],
                from: 5
            },
            fixes: {
                base: [...room(), words(30, 13, 5, "focus"), words(38, 13, 16, "failed"), words(30, 21, 40)],
                new: [box(29, 32, 56, 15, "notice", 3, "rim"), box(33, 35.5, 15, 8, "focus"), word("Tab", 40.5, 39.3, "inkOnFocus", 7), words(52, 38, 26, "finished")],
                from: 5
            },
            windows: {
                base: [box(0, 6, 63, 47, "side", 4, "rim"), words(5, 14, 10), words(5, 21, 8), box(18, 11, 41, 38, "session", 3), words(23, 18, 26), words(23, 25, 20)],
                new: [box(48, 20, 46, 34, "session", 4, "focus"), words(54, 28, 26, "text"), words(54, 35, 32)],
                from: 5
            },
            drop: {
                base: [box(0, 0, 96, 60, "session", 5, "rim"), box(14, 30, 44, 24, "side", 3, "rim", 0.5), words(20, 44, 28)],
                new: [box(12, 1, 72, 31, "notice", 4, "rim"), box(13, 1, 70, 6, "notice", 0), words(19, 10, 5, "focus"), words(27, 10, 30, "text"), words(19, 18, 42)],
                from: -16
            },
            tray: {
                base: [box(0, 0, 96, 60, "session", 5, "rim"), box(1, 1, 94, 13, "button", 4), words(74, 6, 15, "text"), box(12, 24, 60, 30, "side", 4, "rim", 0.5), words(18, 32, 34), words(18, 40, 26)],
                new: [box(60, 3.5, 8, 8, "focus"), box(65.5, 2, 5, 5, "waits", 2.5)],
                from: -6
            },
            lines1: {
                base: [...room([words(5, 11, 14, "text"), words(5, 20, 12, "text"), words(5, 29, 14, "text"), words(5, 38, 10, "text"), words(5, 47, 13, "text")]), ...text],
                new: [],
                from: 0
            },
            lines2: {
                base: [...room([words(5, 11, 14, "text"), words(5, 26, 12, "text"), words(5, 41, 14, "text")]), ...text],
                new: [words(5, 17, 11, "focus"), words(5, 32, 14, "focus"), words(5, 47, 10, "focus")],
                from: 0
            },
            lines3: {
                base: [...room([words(5, 11, 14, "text"), words(5, 34, 12, "text")]), ...text],
                new: [words(5, 17, 14, "focus"), words(5, 23, 9, "focus"), words(5, 40, 14, "focus"), words(5, 46, 11, "focus")],
                from: 0
            },
            fromInside: {
                base: [...room([words(5, 12, 14), words(5, 20, 11)]), words(30, 14, 40), words(30, 22, 30)],
                new: [box(3, 33, 18, 11, "focus"), words(6, 37, 11, "session"), path("M46 38.5H28m5-4.5-5 4.5 5 4.5", "focus")],
                from: 0
            },
            helper: {
                base: [...room(), words(30, 12, 5, "focus"), words(38, 12, 20, "failed"), words(30, 19, 34)],
                new: [box(29, 27, 58, 24, "notice", 3, "rim"), words(34, 32, 40, "text"), words(34, 38, 46), words(34, 44, 30)],
                from: 5
            }
        })

    /// The colour of a part. While the setting is off, nothing in it speaks.
    function ink(name: string): color {
        const speaks = ["focus", "waits", "finished", "failed", "text"].includes(name);
        return name === "" ? "transparent" : !on && speaks ? Look.dim : Look[name];
    }

    /// In Arabic the sidebar is on the other side.
    readonly property bool mirrored: Application.layoutDirection === Qt.RightToLeft && !(drawing?.asIs ?? false)

    objectName: "settingPicture"
    implicitWidth: 96
    implicitHeight: 60
    // It says nothing that the words beside it don't.
    Accessible.ignored: true
    opacity: on || shines ? 1 : 0.62

    /// The mouse is on the setting.
    property bool shines: false

    Behavior on opacity {
        enabled: Look.moves

        NumberAnimation {
            duration: 170
        }
    }

    component Part: Item {
        id: part

        required property var modelData
        readonly property bool isPath: modelData.way !== undefined
        readonly property bool isWord: modelData.text !== undefined

        anchors.fill: parent
        opacity: modelData.share

        Rectangle {
            visible: !part.isPath && !part.isWord
            x: part.modelData.x ?? 0
            y: part.modelData.y ?? 0
            width: part.modelData.w ?? 0
            height: part.modelData.h ?? 0
            radius: part.modelData.radius ?? 0
            color: picture.ink(part.modelData.fill ?? "")
            border.width: (part.modelData.line ?? "") === "" ? 0 : 1
            border.color: picture.ink(part.modelData.line ?? "")
        }
        Loader {
            active: part.isPath
            sourceComponent: Shape {
                preferredRendererType: Shape.CurveRenderer

                ShapePath {
                    strokeColor: part.modelData.wide > 0 ? picture.ink(part.modelData.ink) : "transparent"
                    strokeWidth: part.modelData.wide
                    fillColor: picture.ink(part.modelData.fill)
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathSvg {
                        path: part.modelData.way
                    }
                }
            }
        }
        Loader {
            active: part.isWord
            sourceComponent: Text {
                id: letters

                x: part.modelData.x - width / 2
                y: part.modelData.y - height / 2
                // Letters stay as they are read.
                transform: Scale {
                    origin.x: letters.width / 2
                    xScale: picture.mirrored ? -1 : 1
                }
                color: picture.ink(part.modelData.ink)
                font.pixelSize: part.modelData.size
                font.weight: Font.DemiBold
                text: part.modelData.text
            }
        }
    }
    component Parts: Item {
        id: parts

        property var what: []

        width: 96
        height: 60

        Repeater {
            model: parts.what
            delegate: Part {}
        }
    }

    Item {
        width: 96
        height: 60
        transform: Scale {
            origin.x: 48
            xScale: picture.mirrored ? -1 : 1
        }

        Parts {
            what: picture.drawing?.base ?? []
        }
        Parts {
            id: old

            opacity: 0
            what: picture.drawing?.old ?? []
        }
        Parts {
            id: fresh

            what: picture.drawing?.new ?? []
        }
    }
    SequentialAnimation {
        id: comes

        // For a moment as it is without it.
        PropertyAction {
            target: fresh
            property: "opacity"
            value: 0
        }
        PropertyAction {
            target: old
            property: "opacity"
            value: 1
        }
        PauseAnimation {
            duration: 130
        }
        ParallelAnimation {
            NumberAnimation {
                target: old
                property: "opacity"
                to: 0
                duration: 140
            }
            NumberAnimation {
                target: fresh
                property: "opacity"
                to: 1
                duration: 170
            }
            NumberAnimation {
                target: fresh
                property: "y"
                from: picture.drawing?.from ?? 0
                to: 0
                duration: 300
                easing.type: Easing.OutCubic
            }
        }
    }
}
