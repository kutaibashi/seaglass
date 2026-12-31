pragma Singleton

import QtQuick
import Seaglass

/// The colours and sizes of everything around the terminal.
QtObject {
    id: look

    /// Without word from the desktop, it is night.
    property bool night: Application.styleHints.colorScheme !== Qt.ColorScheme.Light
    /// The person wants nothing to be seen through.
    property bool solid: false
    property int tint: Workspace.Tint.Smoke

    readonly property int gap: 10
    /// How round the window is now, which has no corners when it is maximised.
    property int corner: body
    // The window, a page on it, and what is pressed.
    /// Windows rounds its windows itself, and less.
    readonly property int body: onWindows ? 8 : 14
    readonly property bool onWindows: Qt.platform.os === "windows"
    readonly property int page: 10
    readonly property int control: 6

    /// The colours of one tint by night or day.
    component Tinted: QtObject {
        // On a page.
        required property color session
        required property color text
        required property color dim
        required property color failed
        required property color waits
        required property color finished
        required property color working
        required property color focus
        required property color inkOnFocus
        required property color button
        required property color buttonHovered
        /// What lies above a page.
        required property color notice
        required property color rim
        required property color edge
        // On the glass, through which more of the desktop comes.
        required property color side
        required property color sideDim
        required property color sideFailed
        required property color sideWaits
        required property color sideFinished
        required property color sideWorking
        required property color sideFocus
    }
    readonly property list<Tinted> nights: [
        Tinted {
            session: "#0f0e10"
            text: "#f4f0ea"
            dim: "#bcb6ae"
            failed: "#ff9f8c"
            waits: "#ffc65c"
            finished: "#98d8a4"
            working: "#f4f0ea"
            focus: "#e6e0d7"
            inkOnFocus: "#1c1a18"
            button: "#363338"
            buttonHovered: "#454147"
            notice: "#252326"
            rim: "#5a555c"
            edge: "#48444a"
            side: "#2a272c"
            sideDim: "#d0cac2"
            sideFailed: "#ffc3b7"
            sideWaits: "#ffd07a"
            sideFinished: "#aee6b8"
            sideWorking: "#f4f0ea"
            sideFocus: "#f1ece4"
        },
        Tinted {
            session: "#0b1128"
            text: "#eef2fc"
            dim: "#afbbd8"
            failed: "#ff9f98"
            waits: "#ffc65c"
            finished: "#92dbb0"
            working: "#c4d3ff"
            focus: "#b9ccff"
            inkOnFocus: "#0b1128"
            button: "#263365"
            buttonHovered: "#334279"
            notice: "#18224a"
            rim: "#4a5c94"
            edge: "#384879"
            side: "#182347"
            sideDim: "#c8d2ea"
            sideFailed: "#ffc4bf"
            sideWaits: "#ffd07a"
            sideFinished: "#a6e8c0"
            sideWorking: "#cbdaff"
            sideFocus: "#cddaff"
        },
        Tinted {
            session: "#0c181d"
            text: "#e9f0f1"
            dim: "#a3b5b9"
            failed: "#ff9384"
            waits: "#ffc24d"
            finished: "#7fe0aa"
            working: "#7fd4ff"
            focus: "#8be3f0"
            inkOnFocus: "#06262c"
            button: "#22353c"
            buttonHovered: "#2e454e"
            notice: "#16272e"
            rim: "#4a5f67"
            edge: "#345059"
            side: "#142a33"
            sideDim: "#c9d5d8"
            sideFailed: "#ffc4bb"
            sideWaits: "#ffcf70"
            sideFinished: "#93ecba"
            sideWorking: "#a3e0ff"
            sideFocus: "#9feaf5"
        }
    ]
    readonly property list<Tinted> days: [
        Tinted {
            session: "#fffefc"
            text: "#1c1a18"
            dim: "#57514a"
            failed: "#b02a17"
            waits: "#7d4800"
            finished: "#1d6b38"
            working: "#1c1a18"
            focus: "#4a4239"
            inkOnFocus: "#fffefc"
            button: "#ebe7e1"
            buttonHovered: "#dfdad2"
            notice: "#fffefc"
            rim: "#b9b2a8"
            edge: "#c9c3ba"
            side: "#dedad4"
            sideDim: "#403b35"
            sideFailed: "#7f1a0c"
            sideWaits: "#5f3500"
            sideFinished: "#124d27"
            sideWorking: "#1c1a18"
            sideFocus: "#383128"
        },
        Tinted {
            session: "#fcfdff"
            text: "#131b38"
            dim: "#4b5778"
            failed: "#b0232a"
            waits: "#7d4800"
            finished: "#156a45"
            working: "#26408f"
            focus: "#26408f"
            inkOnFocus: "#fcfdff"
            button: "#e2e9f7"
            buttonHovered: "#d2dcf0"
            notice: "#fcfdff"
            rim: "#a3b2d4"
            edge: "#b4c1de"
            side: "#d2dbf0"
            sideDim: "#333e5e"
            sideFailed: "#7d151a"
            sideWaits: "#5f3500"
            sideFinished: "#0c4b2f"
            sideWorking: "#1b3079"
            sideFocus: "#1b3079"
        },
        Tinted {
            session: "#f8fcfc"
            text: "#12262b"
            dim: "#476067"
            failed: "#b3271a"
            waits: "#7d4800"
            finished: "#0f6b41"
            working: "#0b5f91"
            focus: "#0c5c69"
            inkOnFocus: "#f2fbfc"
            button: "#e0ecee"
            buttonHovered: "#cfe0e3"
            notice: "#f7fcfc"
            rim: "#9fb8bd"
            edge: "#adc7cb"
            side: "#d2e4e6"
            sideDim: "#2f484f"
            sideFailed: "#801509"
            sideWaits: "#5f3500"
            sideFinished: "#064a2b"
            sideWorking: "#06446b"
            sideFocus: "#07485a"
        }
    ]
    readonly property Tinted now: coloursOf(night, tint)

    function coloursOf(night: bool, tint: int): Tinted {
        return (night ? nights : days)[tint];
    }

    /// Things may move, as the desktop is set.
    property bool moves: false
    /// How many signs turn now, and how far. All of them take a step together, so
    /// that the window is drawn once for it, however many sessions work.
    property int turning: 0
    property real turn: 0
    readonly property Timer turner: Timer {
        interval: 40
        repeat: true
        running: look.turning > 0
        onTriggered: look.turn = (look.turn + 12) % 360
    }
    /// The colours before the last change of the tint, and how much of the new ones is
    /// there already.
    property Tinted before: now
    property real arrived: 1
    readonly property NumberAnimation arrival: NumberAnimation {
        target: look
        property: "arrived"
        from: 0
        to: 1
        duration: 190
    }
    /// The next change of the tint comes slowly.
    function blend() {
        if (!moves)
            return;
        before = now;
        arrived = 0;
        arrival.restart();
    }
    function between(old: color, fresh: color): color {
        if (arrived >= 1)
            return fresh;
        const part = (a, b) => a + (b - a) * arrived;
        return Qt.rgba(part(old.r, fresh.r), part(old.g, fresh.g), part(old.b, fresh.b), 1);
    }

    /// The ground of a session in the colours that the person chose.
    property color session: now.session
    Behavior on session {
        enabled: look.arrived < 1

        ColorAnimation {
            duration: 190
        }
    }
    readonly property color text: between(before.text, now.text)
    readonly property color dim: between(before.dim, now.dim)
    readonly property color failed: between(before.failed, now.failed)
    readonly property color waits: between(before.waits, now.waits)
    readonly property color finished: between(before.finished, now.finished)
    readonly property color working: between(before.working, now.working)
    readonly property color focus: between(before.focus, now.focus)
    readonly property color inkOnFocus: between(before.inkOnFocus, now.inkOnFocus)
    readonly property color button: between(before.button, now.button)
    readonly property color buttonHovered: between(before.buttonHovered, now.buttonHovered)
    readonly property color notice: between(before.notice, now.notice)
    readonly property color rim: between(before.rim, now.rim)
    readonly property color edge: between(before.edge, now.edge)
    readonly property color side: between(before.side, now.side)
    readonly property color sideDim: between(before.sideDim, now.sideDim)
    /// For the name of what rests: less than the others, and still a name.
    readonly property color sideQuiet: Qt.rgba((text.r + sideDim.r) / 2, (text.g + sideDim.g) / 2, (text.b + sideDim.b) / 2, 1)
    readonly property color sideFailed: between(before.sideFailed, now.sideFailed)
    readonly property color sideWaits: between(before.sideWaits, now.sideWaits)
    readonly property color sideFinished: between(before.sideFinished, now.sideFinished)
    readonly property color sideWorking: between(before.sideWorking, now.sideWorking)
    readonly property color sideFocus: between(before.sideFocus, now.sideFocus)
    readonly property real sessionSolid: night ? 0.85 : 0.90
    readonly property real sideSolid: 0.82

    /// Over what waits behind a panel.
    readonly property color veil: Qt.rgba(0, 0, 0, night ? 0.5 : 0.24)

    /// It is the person's turn. Nothing else around the terminal has this colour.
    readonly property color waiting: "#ffb52e"
    readonly property color inkOnWaiting: "#1f1400"

    /// So much of the second colour on the first.
    function mix(from: color, to: color, share: real): color {
        return Qt.tint(from, Qt.alpha(to, share));
    }
    /// A colour over the desktop, or solid where nothing blurs it.
    function glass(colour: color, share: real, blurred: bool): color {
        return Qt.rgba(colour.r, colour.g, colour.b, blurred && !solid ? share : 1);
    }
    /// What is marked or under the mouse on the glass takes something of the
    /// colour of a page. That way the words on it only get clearer.
    function mark(share: real): color {
        return Qt.rgba(now.session.r, now.session.g, now.session.b, share);
    }

    /// The colours a project can have, from 1. Its name always stands beside it.
    function ofProject(colour: int): color {
        const colours = night ? ["#ff9384", "#f2dc9b", "#7fe0aa", "#7fd4ff", "#cdb0ff", "#ffa6dc"] : ["#b3271a", "#7a5a00", "#0f6b41", "#0b5f91", "#6638b0", "#a02670"];
        return colours[colour - 1] ?? "transparent";
    }
    /// The colour of a session's state, on the glass or on its own page.
    function ofState(state: int, onSide: bool): color {
        switch (state) {
        case Workspace.State.NeedsYou:
            return onSide ? sideWaits : waits;
        case Workspace.State.Failed:
            return onSide ? sideFailed : failed;
        case Workspace.State.Finished:
            return onSide ? sideFinished : finished;
        case Workspace.State.Working:
            return onSide ? sideWorking : working;
        default:
            return onSide ? sideDim : dim;
        }
    }
}
