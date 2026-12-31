#include "alerts.h"

#include <QCoreApplication>
#include <QHash>
#include <QPointer>

#include <roapi.h>
#include <windows.data.xml.dom.h>
#include <windows.ui.notifications.h>
#include <wrl/client.h>
#include <wrl/wrappers/corewrappers.h>

#include <atomic>
#include <functional>
#include <utility>

#include "one_window.h"

namespace Toasts = ABI::Windows::UI::Notifications;
namespace Xml = ABI::Windows::Data::Xml::Dom;
using ABI::Windows::Foundation::ITypedEventHandler;
using Microsoft::WRL::ComPtr;
using Microsoft::WRL::Wrappers::HString;
using Microsoft::WRL::Wrappers::HStringReference;

namespace {

using Clicked = ITypedEventHandler<Toasts::ToastNotification *, IInspectable *>;
using Gone = ITypedEventHandler<Toasts::ToastNotification *, Toasts::ToastDismissedEventArgs *>;

/// Hears of one toast, on whatever thread Windows says it.
template <typename Kind, typename About>
class Hearer final : public Kind
{
public:
    explicit Hearer(std::function<void(About *)> told)
        : m_told(std::move(told))
    {
    }

    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID wanted, void **found) override
    {
        const bool known = wanted == __uuidof(IUnknown) || wanted == __uuidof(IAgileObject) || wanted == __uuidof(Kind);
        *found = known ? this : nullptr;
        if (known)
            AddRef();
        return known ? S_OK : E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return ++m_users; }
    ULONG STDMETHODCALLTYPE Release() override
    {
        const ULONG left = --m_users;
        if (left == 0)
            delete this;
        return left;
    }
    HRESULT STDMETHODCALLTYPE Invoke(Toasts::IToastNotification *, About *about) override
    {
        m_told(about);
        return S_OK;
    }

private:
    std::function<void(About *)> m_told;
    std::atomic<ULONG> m_users = 0;
};

/// Those that Windows shows or keeps for later.
QHash<uint, ComPtr<Toasts::IToastNotification>> &toasts()
{
    static QHash<uint, ComPtr<Toasts::IToastNotification>> toasts;
    return toasts;
}

/// Keeps the text for as long as it is used.
class Wide
{
public:
    explicit Wide(const QString &text)
    {
        m_text.Set(reinterpret_cast<const wchar_t *>(text.utf16()), static_cast<unsigned int>(text.size()));
    }
    HSTRING get() const { return m_text.Get(); }

private:
    HString m_text;
};

/// Whoever shows them. Nothing where Windows has none, as on some servers.
ComPtr<Toasts::IToastNotifier> notifier()
{
    ComPtr<Toasts::IToastNotificationManagerStatics> manager;
    ComPtr<Toasts::IToastNotifier> found;
    const HStringReference kind(RuntimeClass_Windows_UI_Notifications_ToastNotificationManager);
    if (SUCCEEDED(RoGetActivationFactory(kind.Get(), IID_PPV_ARGS(&manager))))
        manager->CreateToastNotifierWithId(Wide(OneWindow::name()).get(), &found);
    return found;
}

ComPtr<Toasts::IToastNotification> made(const QString &head, const QString &body, bool stays, bool heard)
{
    // Programs wrote the words, so none of them may be a sign of this language.
    // All at once: a word may look like the place of the next one.
    const QString text = QStringLiteral("<toast%1><visual><binding template=\"ToastGeneric\"><text>%2</text><text>%3</text></binding>"
                                        "</visual>%4</toast>")
                             .arg(stays ? QStringLiteral(" duration=\"long\"") : QString(), head.toHtmlEscaped(), body.toHtmlEscaped(),
                                  // Without a word about it, Windows plays its own.
                                  heard ? QString() : QStringLiteral("<audio silent=\"true\"/>"));
    ComPtr<IInspectable> plain;
    ComPtr<Xml::IXmlDocument> document;
    ComPtr<Xml::IXmlDocumentIO> reader;
    ComPtr<Toasts::IToastNotificationFactory> factory;
    ComPtr<Toasts::IToastNotification> toast;
    const HStringReference pages(RuntimeClass_Windows_Data_Xml_Dom_XmlDocument);
    const HStringReference kind(RuntimeClass_Windows_UI_Notifications_ToastNotification);
    if (SUCCEEDED(RoActivateInstance(pages.Get(), &plain)) && SUCCEEDED(plain.As(&document)) && SUCCEEDED(plain.As(&reader))
        && SUCCEEDED(reader->LoadXml(Wide(text).get())) && SUCCEEDED(RoGetActivationFactory(kind.Get(), IID_PPV_ARGS(&factory))))
        factory->CreateToastNotification(document.Get(), &toast);
    return toast;
}

/// Without the signs that no page may hold.
QString cleaned(QString text)
{
    text.removeIf([](QChar letter) { return letter < u' ' && letter != u'\n'; });
    return text;
}

} // namespace

void Alerts::listen()
{
}

void Alerts::show(int session, const QString &head, const QString &body, bool stays, bool heard)
{
    static uint last = 0;
    if (const uint before = m_shown.value(session).id)
        close(before);
    const auto shows = notifier();
    const auto toast = shows ? made(cleaned(head), cleaned(body), stays, heard) : nullptr;
    if (!toast) {
        m_shown.remove(session);
        return;
    }
    const uint id = ++last;
    // Windows calls from a thread of its own.
    const auto later = [alerts = QPointer(this)](auto what) {
        QMetaObject::invokeMethod(qApp, [alerts, what] { if (alerts) what(*alerts); }, Qt::QueuedConnection);
    };
    EventRegistrationToken token{};
    const ComPtr<Clicked> clicked = new Hearer<Clicked, IInspectable>([later, id](IInspectable *) {
        later([id](Alerts &alerts) { alerts.acted(id, QStringLiteral("default")); });
    });
    const ComPtr<Gone> gone = new Hearer<Gone, Toasts::IToastDismissedEventArgs>([later, id, stays](Toasts::IToastDismissedEventArgs *how) {
        Toasts::ToastDismissalReason reason{};
        how->get_Reason(&reason);
        // Windows keeps one that nobody touched. A question may wait there, the
        // others are over.
        if (!stays || reason != Toasts::ToastDismissalReason_TimedOut)
            later([id](Alerts &alerts) {
                close(id);
                alerts.closed(id);
            });
    });
    toast->add_Activated(clicked.Get(), &token);
    toast->add_Dismissed(gone.Get(), &token);
    if (FAILED(shows->Show(toast.Get()))) {
        m_shown.remove(session);
        return;
    }
    m_shown[session].id = id;
    toasts().insert(id, toast);
}

void Alerts::close(uint id)
{
    const auto toast = toasts().take(id);
    const auto shows = toast ? notifier() : nullptr;
    if (shows)
        shows->Hide(toast.Get());
}
