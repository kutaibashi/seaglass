#include "keyboard.h"

#include <algorithm>
#include <array>

namespace {

/// The place of a key for events that name only the key, as those of
/// on-screen keyboards do. 0 when it is not one that writes nothing.
quint32 placeOf(int key)
{
    switch (key) {
    case Qt::Key_Escape:
        return 1;
    case Qt::Key_Backspace:
        return 14;
    case Qt::Key_Tab:
    case Qt::Key_Backtab:
        return 15;
    case Qt::Key_Return:
    case Qt::Key_Enter:
        return 28;
    case Qt::Key_Home:
        return 102;
    case Qt::Key_Up:
        return 103;
    case Qt::Key_PageUp:
        return 104;
    case Qt::Key_Left:
        return 105;
    case Qt::Key_Right:
        return 106;
    case Qt::Key_End:
        return 107;
    case Qt::Key_Down:
        return 108;
    case Qt::Key_PageDown:
        return 109;
    case Qt::Key_Insert:
        return 110;
    case Qt::Key_Delete:
        return 111;
    default:
        return 0;
    }
}

} // namespace

core::KeyPress keyPress(const QKeyEvent &event)
{
    // The desktop counts eight higher than Linux does.
    constexpr quint32 Offset = 8;
    const quint32 code = event.nativeScanCode();
    const Qt::KeyboardModifiers held = event.modifiers();
    core::KeyPress press{};
    press.position = code > Offset ? code - Offset : placeOf(event.key());
    press.shift = held.testFlag(Qt::ShiftModifier);
    press.ctrl = held.testFlag(Qt::ControlModifier);
    press.alt = held.testFlag(Qt::AltModifier);
    press.meta = held.testFlag(Qt::MetaModifier);
    press.repeat = event.isAutoRepeat();
    press.release = event.type() == QEvent::KeyRelease;
    const QByteArray text = event.text().toUtf8();
    press.text = rust::String(text.constData(), static_cast<std::size_t>(text.size()));
    return press;
}

core::ActKind actOf(const core::KeyPress &press, const core::Desk *desk)
{
    return desk ? desk->act(press.position, press.shift, press.ctrl, press.alt, press.meta)
                : core::usual_act(press.position, press.shift, press.ctrl, press.alt, press.meta);
}

bool isModifier(const core::KeyPress &press)
{
    // Ctrl, Shift, Alt, the logo keys and the locks.
    constexpr std::array<quint32, 11> Places = {29, 42, 54, 56, 58, 69, 70, 97, 100, 125, 126};
    return std::ranges::find(Places, press.position) != Places.end();
}
