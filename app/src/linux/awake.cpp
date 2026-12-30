#include "awake.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>

namespace {

QDBusMessage call(const QString &method)
{
    return QDBusMessage::createMethodCall(QStringLiteral("org.freedesktop.PowerManagement"),
                                          QStringLiteral("/org/freedesktop/PowerManagement/Inhibit"),
                                          QStringLiteral("org.freedesktop.PowerManagement.Inhibit"), method);
}

} // namespace

void Awake::ask()
{
    m_asking = true;
    QDBusMessage message = call(QStringLiteral("Inhibit"));
    message << QStringLiteral("Seaglass") << tr("Claude is working");
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(message), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher] {
        watcher->deleteLater();
        m_asking = false;
        // A desktop without this service keeps its own ways.
        const QDBusPendingReply<uint> reply = *watcher;
        if (reply.isError())
            return;
        m_cookie = reply.value();
        if (!m_wanted)
            letGo();
    });
}

void Awake::letGo()
{
    if (!m_cookie)
        return;
    QDBusMessage message = call(QStringLiteral("UnInhibit"));
    message << *m_cookie;
    QDBusConnection::sessionBus().send(message);
    m_cookie.reset();
}
