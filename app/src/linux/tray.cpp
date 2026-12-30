#include "tray.h"

#include <QDBusArgument>
#include <QDBusMessage>
#include <QDBusMetaType>

#include <utility>

namespace {

QString path()
{
    return QStringLiteral("/StatusNotifierItem");
}

/// Keeps the signs of all programs.
QString keeper()
{
    return QStringLiteral("org.kde.StatusNotifierWatcher");
}

QString connectionName()
{
    return QStringLiteral("seaglass-tray");
}

} // namespace

QDBusArgument &operator<<(QDBusArgument &to, const TrayPicture &picture)
{
    to.beginStructure();
    to << picture.width << picture.height << picture.pixels;
    to.endStructure();
    return to;
}

const QDBusArgument &operator>>(const QDBusArgument &from, TrayPicture &picture)
{
    from.beginStructure();
    from >> picture.width >> picture.height >> picture.pixels;
    from.endStructure();
    return from;
}

QDBusArgument &operator<<(QDBusArgument &to, const TrayTip &tip)
{
    to.beginStructure();
    to << tip.icon << tip.pictures << tip.head << tip.text;
    to.endStructure();
    return to;
}

const QDBusArgument &operator>>(const QDBusArgument &from, TrayTip &tip)
{
    from.beginStructure();
    from >> tip.icon >> tip.pictures >> tip.head >> tip.text;
    from.endStructure();
    return from;
}

Tray::Tray(QObject *parent)
    : QObject(parent)
    , m_bus(QString())
{
    qDBusRegisterMetaType<TrayPicture>();
    qDBusRegisterMetaType<QList<TrayPicture>>();
    qDBusRegisterMetaType<TrayTip>();
    // It may begin later than we do, or begin again.
    m_desktop.setWatchMode(QDBusServiceWatcher::WatchForRegistration);
    m_desktop.addWatchedService(keeper());
    connect(&m_desktop, &QDBusServiceWatcher::serviceRegistered, this, &Tray::announce);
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
        m_bus = QDBusConnection::connectToBus(QDBusConnection::SessionBus, connectionName());
        m_bus.registerObject(path(), this,
                             QDBusConnection::ExportScriptableProperties | QDBusConnection::ExportScriptableSlots
                                 | QDBusConnection::ExportScriptableSignals);
        m_desktop.setConnection(m_bus);
        announce();
    } else {
        // The desktop takes the sign of a program that is gone away.
        m_bus.unregisterObject(path());
        m_desktop.setConnection(QDBusConnection(QString()));
        m_bus = QDBusConnection(QString());
        QDBusConnection::disconnectFromBus(connectionName());
    }
    Q_EMIT shownChanged();
}

void Tray::announce()
{
    if (!m_shown)
        return;
    QDBusMessage call = QDBusMessage::createMethodCall(keeper(), QStringLiteral("/StatusNotifierWatcher"), keeper(),
                                                       QStringLiteral("RegisterStatusNotifierItem"));
    call << m_bus.baseService();
    m_bus.send(call);
}

void Tray::setWaits(const QString &waits)
{
    if (m_waits == waits)
        return;
    m_waits = waits;
    Q_EMIT waitsChanged();
    Q_EMIT NewStatus(status());
    Q_EMIT NewToolTip();
    Q_EMIT NewOverlayIcon();
}

TrayTip Tray::tip() const
{
    // The desktop reads the text as a kind of HTML.
    return {icon(), {}, title(), m_waits.toHtmlEscaped()};
}

void Tray::Activate(int, int)
{
    Q_EMIT clicked(std::exchange(m_token, {}));
}
