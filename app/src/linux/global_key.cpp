#include "global_key.h"

#include <QDBusArgument>
#include <QDBusMetaType>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QGuiApplication>
#include <QRandomGenerator>
#include <QTimer>

#include <utility>

namespace {

/// A key as the portal wants to hear of it.
struct Wish
{
    QString id;
    QVariantMap about;
};

QDBusArgument &operator<<(QDBusArgument &to, const Wish &wish)
{
    to.beginStructure();
    to << wish.id << wish.about;
    to.endStructure();
    return to;
}

const QDBusArgument &operator>>(const QDBusArgument &from, Wish &wish)
{
    from.beginStructure();
    from >> wish.id >> wish.about;
    from.endStructure();
    return from;
}

QString connectionName()
{
    return QStringLiteral("seaglass-key");
}

QString portal()
{
    return QStringLiteral("org.freedesktop.portal.Desktop");
}

QString place()
{
    return QStringLiteral("/org/freedesktop/portal/desktop");
}

QString shortcuts()
{
    return QStringLiteral("org.freedesktop.portal.GlobalShortcuts");
}

QString keyName()
{
    return QStringLiteral("drop-down");
}

QString newToken()
{
    return QStringLiteral("key%1").arg(QRandomGenerator::global()->generate());
}

} // namespace

Q_DECLARE_METATYPE(Wish)

GlobalKey::GlobalKey(QObject *parent)
    : QObject(parent)
    , m_bus(QString())
{
    qDBusRegisterMetaType<Wish>();
    qDBusRegisterMetaType<QList<Wish>>();
    m_again.setWatchedServices({portal()});
    m_again.setWatchMode(QDBusServiceWatcher::WatchForOwnerChange);
    connect(&m_again, &QDBusServiceWatcher::serviceOwnerChanged, this, [this](const QString &, const QString &before, const QString &now) {
        // At first it may only start because we ask.
        if (!m_wanted || (before.isEmpty() && !m_gone))
            return;
        m_gone = now.isEmpty();
        if (m_gone)
            return;
        end();
        begin();
    });
}

GlobalKey::~GlobalKey()
{
    end();
}

void GlobalKey::setWanted(bool wanted)
{
    if (wanted == m_wanted)
        return;
    m_wanted = wanted;
    // The words for the question may be set after this.
    if (wanted)
        QTimer::singleShot(0, this, [this] { if (m_wanted) begin(); });
    else
        end();
    Q_EMIT wantedChanged();
}

void GlobalKey::begin()
{
    if (m_bus.isConnected())
        return;
    m_bus = QDBusConnection::connectToBus(QDBusConnection::SessionBus, connectionName());
    m_gone = false;
    m_again.setConnection(m_bus);
    m_bus.connect(portal(), place(), shortcuts(), QStringLiteral("Activated"), this,
                  SLOT(activated(QDBusObjectPath, QString, qulonglong, QVariantMap)));
    // So that the desktop knows whose key it is. An old one doesn't have this.
    QDBusMessage name = QDBusMessage::createMethodCall(portal(), place(),
                                                       QStringLiteral("org.freedesktop.host.portal.Registry"),
                                                       QStringLiteral("Register"));
    name << QGuiApplication::desktopFileName() << QVariantMap();
    m_bus.asyncCall(name);

    m_next = [this](const QVariantMap &answer) {
        m_session = answer.value(QStringLiteral("session_handle")).toString();
        bind();
    };
    ask(QDBusMessage::createMethodCall(portal(), place(), shortcuts(), QStringLiteral("CreateSession")),
        {{QStringLiteral("session_handle_token"), newToken()}});
}

void GlobalKey::bind()
{
    QDBusMessage call = QDBusMessage::createMethodCall(portal(), place(), shortcuts(), QStringLiteral("BindShortcuts"));
    const Wish wish{keyName(),
                    {{QStringLiteral("description"), m_what}, {QStringLiteral("preferred_trigger"), m_suggested}}};
    call << QVariant::fromValue(QDBusObjectPath(m_session)) << QVariant::fromValue(QList<Wish>{wish}) << QString();
    m_next = [this](const QVariantMap &answer) {
        QList<Wish> given;
        answer.value(QStringLiteral("shortcuts")).value<QDBusArgument>() >> given;
        if (given.isEmpty())
            Q_EMIT refused();
    };
    ask(std::move(call), {});
}

void GlobalKey::ask(QDBusMessage call, QVariantMap wishes)
{
    // The answer may come before the reply that names its place, so the place
    // is worked out first, as the portal describes it.
    const QString token = newToken();
    QString name = m_bus.baseService().mid(1);
    name.replace(u'.', u'_');
    m_request = place() + QStringLiteral("/request/%1/%2").arg(name, token);
    m_bus.connect(portal(), m_request, QStringLiteral("org.freedesktop.portal.Request"), QStringLiteral("Response"),
                  this, SLOT(answered(uint, QVariantMap)));
    wishes.insert(QStringLiteral("handle_token"), token);
    call << wishes;
    auto *watcher = new QDBusPendingCallWatcher(m_bus.asyncCall(call), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher] {
        watcher->deleteLater();
        const QDBusPendingReply<QDBusObjectPath> reply = *watcher;
        if (reply.isError() && m_wanted)
            answered(2, {});
    });
}

void GlobalKey::answered(uint result, const QVariantMap &answer)
{
    m_bus.disconnect(portal(), m_request, QStringLiteral("org.freedesktop.portal.Request"),
                     QStringLiteral("Response"), this, SLOT(answered(uint, QVariantMap)));
    const auto next = std::exchange(m_next, {});
    if (!next)
        return;
    if (result == 0)
        next(answer);
    else
        Q_EMIT refused();
}

void GlobalKey::activated(const QDBusObjectPath &session, const QString &key, qulonglong, const QVariantMap &more)
{
    if (m_wanted && session.path() == m_session && key == keyName())
        Q_EMIT pressed(more.value(QStringLiteral("activation_token")).toString());
}

void GlobalKey::end()
{
    m_next = {};
    m_session.clear();
    if (!m_bus.isConnected())
        return;
    m_again.setConnection(QDBusConnection(QString()));
    m_bus = QDBusConnection(QString());
    QDBusConnection::disconnectFromBus(connectionName());
}
