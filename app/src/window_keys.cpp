#include "window_keys.h"

#include <QKeyEvent>
#include <QQuickWindow>

#include <utility>

#include "keyboard.h"
#include "words.h"

WindowKeys::WindowKeys(QQuickItem *parent)
    : QQuickItem(parent)
{
    setFlag(ItemIsFocusScope);
    constexpr int LongEnough = 350;
    m_held.setSingleShot(true);
    m_held.setInterval(LongEnough);
    connect(&m_held, &QTimer::timeout, this, [this] { showNumbers(true); });
    connect(this, &QQuickItem::windowChanged, this, [this](QQuickWindow *window) {
        if (window)
            window->installEventFilter(this);
    });
}

void WindowKeys::holdEnter()
{
    m_enter.start();
}

bool WindowKeys::eventFilter(QObject *, QEvent *event)
{
    switch (event->type()) {
    case QEvent::KeyPress:
    case QEvent::KeyRelease: {
        const auto &key = *static_cast<QKeyEvent *>(event);
        watchHeld(key);
        return m_enter.isValid() && swallows(key);
    }
    case QEvent::FocusOut:
        // The keys are let go somewhere else.
        showNumbers(false);
        return false;
    default:
        return false;
    }
}

bool WindowKeys::swallows(const QKeyEvent &key)
{
    if (key.key() != Qt::Key_Return && key.key() != Qt::Key_Enter) {
        // Whoever types on means the next Enter.
        if (key.type() == QEvent::KeyPress)
            m_enter.invalidate();
        return false;
    }
    constexpr qint64 Together = 400;
    if (key.type() == QEvent::KeyRelease || key.isAutoRepeat() || m_enter.elapsed() < Together)
        return true;
    m_enter.invalidate();
    return false;
}

void WindowKeys::watchHeld(const QKeyEvent &key)
{
    if (key.isAutoRepeat())
        return;
    const auto modifier = [&] {
        switch (key.key()) {
        case Qt::Key_Shift:
            return Qt::ShiftModifier;
        case Qt::Key_Control:
            return Qt::ControlModifier;
        case Qt::Key_Alt:
            return Qt::AltModifier;
        case Qt::Key_Meta:
            return Qt::MetaModifier;
        default:
            return Qt::NoModifier;
        }
    }();
    // Any other key says what they are held for.
    if (modifier == Qt::NoModifier || !m_workspace)
        return showNumbers(false);
    // What the event says is from before it.
    Qt::KeyboardModifiers held = key.modifiers();
    held.setFlag(modifier, key.type() == QEvent::KeyPress);
    constexpr quint32 One = 2;
    const core::ActKind act = m_workspace->desk().act(One, held.testFlag(Qt::ShiftModifier), held.testFlag(Qt::ControlModifier),
                                                      held.testFlag(Qt::AltModifier), held.testFlag(Qt::MetaModifier));
    if (act != core::ActKind::Go1)
        showNumbers(false);
    else if (!m_showsNumbers)
        m_held.start();
}

void WindowKeys::showNumbers(bool show)
{
    m_held.stop();
    if (std::exchange(m_showsNumbers, show) != show)
        Q_EMIT showsNumbersChanged();
}

void WindowKeys::keyPressEvent(QKeyEvent *event)
{
    const auto act = m_workspace ? static_cast<Workspace::Act>(actOf(keyPress(*event), &m_workspace->desk()))
                                 : Workspace::Act::None;
    if (act == Workspace::Act::None) {
        event->ignore();
        return;
    }
    // Held down, a key must not open one session after the other.
    const bool again = act == Workspace::Act::Bigger || act == Workspace::Act::Smaller || act == Workspace::Act::Next
        || act == Workspace::Act::Previous || act == Workspace::Act::CommandBefore || act == Workspace::Act::CommandAfter;
    if (event->isAutoRepeat() && !again)
        return;
    Q_EMIT acting(act);
    if (m_onlyAsks || !m_workspace->act(act))
        Q_EMIT asked(act);
}

void KeyCatcher::keyPressEvent(QKeyEvent *event)
{
    const core::KeyPress press = keyPress(*event);
    if (!m_workspace || event->isAutoRepeat() || isModifier(press))
        return;
    if (!press.shift && !press.ctrl && !press.alt && !press.meta) {
        if (event->key() == Qt::Key_Escape)
            return gaveUp();
        if (event->key() == Qt::Key_Delete)
            return cleared();
        if (event->key() == Qt::Key_Backspace)
            return usual();
    }
    const QString keys = toQt(core::key_name(press.position, press.shift, press.ctrl, press.alt, press.meta));
    Q_EMIT caught(keys, static_cast<Workspace::Act>(actOf(press, &m_workspace->desk())));
}
