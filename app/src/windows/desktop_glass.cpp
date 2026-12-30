#include "desktop_glass.h"

#include <QAbstractNativeEventFilter>
#include <QCoreApplication>
#include <QCursor>
#include <QGuiApplication>
#include <QOperatingSystemVersion>
#include <QPointer>
#include <QRegion>
#include <QScreen>
#include <QSettings>
#include <QWindow>

#include <dwmapi.h>
#include <windows.h>

#include <algorithm>
#include <vector>

namespace {

// Newer than the headers of some compilers.
constexpr DWORD DarkMode = 20;
constexpr DWORD CornerPreference = 33;
constexpr DWORD BorderColour = 34;
constexpr DWORD BackdropType = 38;

/// The glass covers the whole window, so the window has no frame. Without the
/// parts of one, Windows neither puts it at the side of the screen nor lets it
/// grow from there.
class Frames : public QAbstractNativeEventFilter
{
public:
    Frames() { QCoreApplication::instance()->installNativeEventFilter(this); }

    void add(HWND window)
    {
        std::erase_if(m_windows, [](HWND known) { return !IsWindow(known); });
        m_windows.push_back(window);
        // Without the menu of the system there are no buttons drawn either.
        const LONG_PTR style = GetWindowLongPtrW(window, GWL_STYLE);
        SetWindowLongPtrW(window, GWL_STYLE, (style | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX) & ~static_cast<LONG_PTR>(WS_SYSMENU));
        SetWindowLongPtrW(window, GWL_EXSTYLE, GetWindowLongPtrW(window, GWL_EXSTYLE));
        SetWindowPos(window, nullptr, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    bool has(HWND window) const { return std::ranges::find(m_windows, window) != m_windows.end(); }

    bool nativeEventFilter(const QByteArray &, void *what, qintptr *result) override
    {
        const auto *message = static_cast<const MSG *>(what);
        if (!has(message->hwnd))
            return false;
        switch (message->message) {
        case WM_NCCALCSIZE:
            if (!message->wParam)
                return false;
            // One that fills the screen sticks out of it by its frame.
            if (IsZoomed(message->hwnd)) {
                MONITORINFO screen{};
                screen.cbSize = sizeof screen;
                if (GetMonitorInfoW(MonitorFromWindow(message->hwnd, MONITOR_DEFAULTTONEAREST), &screen))
                    reinterpret_cast<NCCALCSIZE_PARAMS *>(message->lParam)->rgrc[0] = screen.rcWork;
            }
            *result = 0;
            return true;
        case WM_NCACTIVATE:
            // The desktop makes the glass of others solid.
            *result = DefWindowProcW(message->hwnd, WM_NCACTIVATE, TRUE, -1);
            return true;
        case WM_STYLECHANGING:
            // Qt draws windows that let light through by a way of its own, and an
            // older one of Windows gets in between.
            if (static_cast<int>(message->wParam) == GWL_EXSTYLE)
                reinterpret_cast<STYLESTRUCT *>(message->lParam)->styleNew &= ~static_cast<DWORD>(WS_EX_LAYERED);
            return false;
        default:
            return false;
        }
    }

private:
    std::vector<HWND> m_windows;
};

Frames &frames()
{
    static Frames frames;
    return frames;
}

HWND handleOf(QWindow *window)
{
    return reinterpret_cast<HWND>(window->winId());
}

template <typename Value>
void set(HWND window, DWORD what, Value value)
{
    // An older Windows doesn't know it, and looks as it always did.
    DwmSetWindowAttribute(window, what, &value, sizeof value);
}

} // namespace

bool DesktopGlass::blurs()
{
    // The first that blurs behind any window that asks.
    if (QOperatingSystemVersion::current() < QOperatingSystemVersion(QOperatingSystemVersion::Windows, 10, 0, 22621))
        return false;
    const QSettings person(QStringLiteral("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                           QSettings::NativeFormat);
    return person.value(QStringLiteral("EnableTransparency"), 1).toInt() != 0;
}

void DesktopGlass::prepare(QWindow *window)
{
    const HWND handle = handleOf(window);
    if (frames().has(handle))
        return;
    frames().add(handle);
    constexpr DWORD Round = 2;
    constexpr COLORREF None = 0xFFFFFFFE;
    set(handle, CornerPreference, Round);
    // The window draws its own edge.
    set(handle, BorderColour, None);
    constexpr MARGINS Everywhere{-1, -1, -1, -1};
    DwmExtendFrameIntoClientArea(handle, &Everywhere);
}

void DesktopGlass::blur(QWindow *window, const QRegion &region, bool night)
{
    prepare(window);
    const HWND handle = handleOf(window);
    constexpr DWORD Nothing = 1;
    constexpr DWORD Acrylic = 3;
    set(handle, DarkMode, static_cast<BOOL>(night));
    set(handle, BackdropType, !region.isEmpty() && blurs() ? Acrylic : Nothing);
}

void DesktopGlass::hang(QWindow *window)
{
    // On the screen where the person is.
    QObject::connect(window, &QWindow::visibleChanged, window, [window](bool visible) {
        QScreen *screen = QGuiApplication::screenAt(QCursor::pos());
        if (visible && screen && screen != window->screen())
            window->setScreen(screen);
    });
}
