#include "alerts.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>

namespace {

QDBusMessage call(const QString &method)
{
    const QString service = QStringLiteral("org.freedesktop.Notifications");
    return QDBusMessage::createMethodCall(service, QStringLiteral("/org/freedesktop/Notifications"), service, method);
}

} // namespace

void Alerts::listen()
{
    QDBusConnection bus = QDBusConnection::sessionBus();
    const auto listen = [&](const QString &signal, const char *slot) {
        const QString name = QStringLiteral("org.freedesktop.Notifications");
        bus.connect(name, QStringLiteral("/org/freedesktop/Notifications"), name, signal, this, slot);
    };
    listen(QStringLiteral("ActionInvoked"), SLOT(acted(uint, QString)));
    listen(QStringLiteral("ActivationToken"), SLOT(tokenCame(uint, QString)));
    listen(QStringLiteral("NotificationClosed"), SLOT(closed(uint)));
}

void Alerts::show(int session, const QString &head, const QString &body, bool stays, bool heard)
{
    QDBusMessage message = call(QStringLiteral("Notify"));
    QVariantMap hints{{QStringLiteral("desktop-entry"), QStringLiteral("seaglass")}};
    if (heard)
        // A name that every desktop has a sound for.
        hints.insert(QStringLiteral("sound-name"), QStringLiteral("message-new-instant"));
    else
        hints.insert(QStringLiteral("suppress-sound"), true);
    message << QStringLiteral("Seaglass") << m_shown.value(session).id << QStringLiteral("utilities-terminal") << head
            // The desktop reads the body as a kind of HTML, and programs wrote it.
            << body.toHtmlEscaped() << QStringList{QStringLiteral("default"), tr("Show")}
            << hints
            << (stays ? 0 : -1);
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(message), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher, session] {
        watcher->deleteLater();
        const QDBusPendingReply<uint> reply = *watcher;
        const auto shown = m_shown.find(session);
        if (reply.isError() || shown == m_shown.end())
            return;
        if (shown->over) {
            close(reply.value());
            m_shown.erase(shown);
        } else {
            shown->id = reply.value();
        }
    });
}

void Alerts::close(uint id)
{
    QDBusMessage message = call(QStringLiteral("CloseNotification"));
    message << id;
    QDBusConnection::sessionBus().send(message);
}
