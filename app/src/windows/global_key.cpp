#include "global_key.h"

#include <QCoreApplication>
#include <QTimer>

#include <windows.h>

#include <optional>

namespace {

constexpr int Number = 1;

struct Key
{
    UINT held = MOD_NOREPEAT;
    UINT code = 0;
};

/// Such as `LOGO+F12`.
std::optional<Key> keyOf(const QString &text)
{
    Key key;
    for (const QString &part : text.split(u'+')) {
        bool isNumber = false;
        const int number = part.sliced(1).toInt(&isNumber);
        if (part == QStringLiteral("LOGO"))
            key.held |= MOD_WIN;
        else if (part == QStringLiteral("CTRL"))
            key.held |= MOD_CONTROL;
        else if (part == QStringLiteral("ALT"))
            key.held |= MOD_ALT;
        else if (part == QStringLiteral("SHIFT"))
            key.held |= MOD_SHIFT;
        else if (part.startsWith(u'F') && isNumber && number >= 1 && number <= 24)
            key.code = VK_F1 + static_cast<UINT>(number) - 1;
        else
            return {};
    }
    return key.code ? std::optional(key) : std::nullopt;
}

} // namespace

GlobalKey::~GlobalKey()
{
    end();
}

void GlobalKey::setWanted(bool wanted)
{
    if (wanted == m_wanted)
        return;
    m_wanted = wanted;
    // The key may be set after this.
    if (wanted)
        QTimer::singleShot(0, this, [this] { if (m_wanted) begin(); });
    else
        end();
    Q_EMIT wantedChanged();
}

void GlobalKey::begin()
{
    if (m_held)
        return;
    const std::optional<Key> key = keyOf(m_suggested);
    m_held = key && RegisterHotKey(nullptr, Number, key->held, key->code);
    if (m_held)
        QCoreApplication::instance()->installNativeEventFilter(this);
    else
        Q_EMIT refused();
}

void GlobalKey::end()
{
    if (!m_held)
        return;
    m_held = false;
    UnregisterHotKey(nullptr, Number);
    QCoreApplication::instance()->removeNativeEventFilter(this);
}

bool GlobalKey::nativeEventFilter(const QByteArray &, void *message, qintptr *)
{
    const auto *press = static_cast<const MSG *>(message);
    if (press->message != WM_HOTKEY || press->hwnd || press->wParam != Number)
        return false;
    Q_EMIT pressed({});
    return true;
}
