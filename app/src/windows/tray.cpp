#include "tray.h"

#include <QImage>
#include <QPainter>

#include <windows.h>
// After the one above.
#include <shellapi.h>

#include <algorithm>

namespace {

constexpr UINT Told = WM_APP + 1;
constexpr UINT Number = 1;

/// The taskbar has begun anew and forgotten every sign.
UINT begunAnew()
{
    static const UINT message = RegisterWindowMessageW(L"TaskbarCreated");
    return message;
}

LRESULT CALLBACK hear(HWND window, UINT message, WPARAM first, LPARAM second)
{
    if (message == Told || message == begunAnew()) {
        if (auto *tray = reinterpret_cast<Tray *>(GetWindowLongPtrW(window, GWLP_USERDATA)))
            tray->told(message, message == Told ? LOWORD(second) : 0);
        return 0;
    }
    return DefWindowProcW(window, message, first, second);
}

HWND madeFor(Tray *tray)
{
    const wchar_t *name = L"SeaglassTray";
    const HINSTANCE own = GetModuleHandleW(nullptr);
    WNDCLASSW kind{};
    kind.lpfnWndProc = hear;
    kind.hInstance = own;
    kind.lpszClassName = name;
    RegisterClassW(&kind);
    HWND window = CreateWindowExW(WS_EX_TOOLWINDOW, name, L"", WS_POPUP, 0, 0, 0, 0, nullptr, nullptr, own, nullptr);
    SetWindowLongPtrW(window, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(tray));
    return window;
}

/// With a spot when somebody waits.
HICON picture(bool waits)
{
    const int size = GetSystemMetrics(SM_CXSMICON);
    const auto fits = [size](int known) { return known >= size; };
    constexpr int Sizes[] = {16, 24, 32, 48, 64};
    const auto *found = std::ranges::find_if(Sizes, fits);
    const int known = found == std::end(Sizes) ? 64 : *found;
    QImage image(QStringLiteral(":/logo/seaglass-%1.png").arg(known));
    image = image.convertToFormat(QImage::Format_ARGB32_Premultiplied).scaled(size, size, Qt::KeepAspectRatio, Qt::SmoothTransformation);
    if (waits) {
        QPainter painter(&image);
        painter.setRenderHint(QPainter::Antialiasing);
        painter.setPen(Qt::NoPen);
        painter.setBrush(QColor(0xff, 0xb5, 0x2e));
        const double spot = size * 0.45;
        painter.drawEllipse(QRectF(size - spot, 0, spot, spot));
    }
    return image.toHICON();
}

NOTIFYICONDATAW sign(void *window)
{
    NOTIFYICONDATAW data{};
    data.cbSize = sizeof data;
    data.hWnd = static_cast<HWND>(window);
    data.uID = Number;
    return data;
}

} // namespace

Tray::Tray(QObject *parent)
    : QObject(parent)
{
}

Tray::~Tray()
{
    setShown(false);
}

void Tray::setShown(bool shown)
{
    if (m_shown == shown)
        return;
    m_shown = shown;
    if (shown) {
        m_window = madeFor(this);
        put(true);
    } else {
        NOTIFYICONDATAW data = sign(m_window);
        Shell_NotifyIconW(NIM_DELETE, &data);
        DestroyWindow(static_cast<HWND>(m_window));
        DestroyIcon(static_cast<HICON>(m_icon));
        m_window = m_icon = nullptr;
    }
    Q_EMIT shownChanged();
}

void Tray::setWaits(const QString &waits)
{
    if (m_waits == waits)
        return;
    m_waits = waits;
    if (m_shown)
        put(false);
    Q_EMIT waitsChanged();
}

void Tray::put(bool anew)
{
    HICON icon = picture(!m_waits.isEmpty());
    NOTIFYICONDATAW data = sign(m_window);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = Told;
    data.hIcon = icon;
    const QString tip = m_waits.isEmpty() ? QStringLiteral("Seaglass") : QStringLiteral("Seaglass\n") + m_waits;
    constexpr qsizetype Room = std::size(data.szTip) - 1;
    tip.left(Room).toWCharArray(data.szTip);
    Shell_NotifyIconW(anew ? NIM_ADD : NIM_MODIFY, &data);
    if (anew) {
        data.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &data);
    }
    DestroyIcon(static_cast<HICON>(m_icon));
    m_icon = icon;
}

void Tray::told(quint32 message, qintptr what)
{
    if (message == begunAnew())
        put(true);
    else if (what == NIN_SELECT || what == NIN_KEYSELECT || what == WM_CONTEXTMENU)
        Q_EMIT clicked({});
}
