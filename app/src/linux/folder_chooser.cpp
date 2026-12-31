#include "folder_chooser.h"

#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusMetaType>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QRandomGenerator>

namespace {

QString portal()
{
    return QStringLiteral("org.freedesktop.portal.Desktop");
}

/// How the portal wants to hear which files there are.
struct Pattern
{
    uint kind = 0;
    QString names;
};
struct Filter
{
    QString name;
    QList<Pattern> patterns;
};

QDBusArgument &operator<<(QDBusArgument &out, const Pattern &pattern)
{
    out.beginStructure();
    out << pattern.kind << pattern.names;
    out.endStructure();
    return out;
}
const QDBusArgument &operator>>(const QDBusArgument &in, Pattern &pattern)
{
    in.beginStructure();
    in >> pattern.kind >> pattern.names;
    in.endStructure();
    return in;
}
QDBusArgument &operator<<(QDBusArgument &out, const Filter &filter)
{
    out.beginStructure();
    out << filter.name << filter.patterns;
    out.endStructure();
    return out;
}
const QDBusArgument &operator>>(const QDBusArgument &in, Filter &filter)
{
    in.beginStructure();
    in >> filter.name >> filter.patterns;
    in.endStructure();
    return in;
}

} // namespace

Q_DECLARE_METATYPE(Pattern)
Q_DECLARE_METATYPE(Filter)

void FolderChooser::listenAt(const QString &path)
{
    if (path == m_request)
        return;
    QDBusConnection bus = QDBusConnection::sessionBus();
    const QString interface = QStringLiteral("org.freedesktop.portal.Request");
    const QString answer = QStringLiteral("Response");
    if (!m_request.isEmpty())
        bus.disconnect(portal(), m_request, interface, answer, this, SLOT(answered(uint, QVariantMap)));
    m_request = path;
    if (!path.isEmpty())
        bus.connect(portal(), path, interface, answer, this, SLOT(answered(uint, QVariantMap)));
}

void FolderChooser::open()
{
    QDBusConnection bus = QDBusConnection::sessionBus();
    // The answer may come before the reply that names its place, so the place
    // is worked out first, as the portal describes it.
    const QString token = QStringLiteral("folder%1").arg(QRandomGenerator::global()->generate());
    QString name = bus.baseService().mid(1);
    name.replace(u'.', u'_');
    listenAt(QStringLiteral("/org/freedesktop/portal/desktop/request/%1/%2").arg(name, token));

    QDBusMessage call = QDBusMessage::createMethodCall(portal(), QStringLiteral("/org/freedesktop/portal/desktop"),
                                                       QStringLiteral("org.freedesktop.portal.FileChooser"),
                                                       m_suggested.isEmpty() ? QStringLiteral("OpenFile") : QStringLiteral("SaveFile"));
    QVariantMap wishes{{QStringLiteral("handle_token"), token}};
    if (m_suggested.isEmpty())
        wishes.insert(QStringLiteral("directory"), m_filter.isEmpty());
    else
        wishes.insert(QStringLiteral("current_name"), m_suggested);
    if (!m_filter.isEmpty()) {
        qDBusRegisterMetaType<Pattern>();
        qDBusRegisterMetaType<QList<Pattern>>();
        qDBusRegisterMetaType<Filter>();
        qDBusRegisterMetaType<QList<Filter>>();
        Filter filter{m_filter, {}};
        for (const QString &ending : m_endings) {
            // In small letters or capitals.
            QString names = QStringLiteral("*.");
            for (const QChar letter : ending)
                names += u'[' + letter.toLower() + letter.toUpper() + u']';
            filter.patterns += {0, names};
        }
        wishes.insert(QStringLiteral("filters"), QVariant::fromValue(QList<Filter>{filter}));
    }
    if (!m_folder.isEmpty())
        wishes.insert(QStringLiteral("current_folder"), m_folder.toUtf8() + '\0');
    call << QString() << m_title << wishes;
    auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(call), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher] {
        watcher->deleteLater();
        const QDBusPendingReply<QDBusObjectPath> reply = *watcher;
        if (reply.isError()) {
            listenAt({});
            Q_EMIT unavailable();
        } else if (!m_request.isEmpty()) {
            listenAt(reply.value().path());
        }
    });
}

void FolderChooser::answered(uint result, const QVariantMap &answer)
{
    listenAt({});
    const QStringList folders = answer.value(QStringLiteral("uris")).toStringList();
    if (result == 0 && !folders.isEmpty())
        Q_EMIT chosen(QUrl(folders.constFirst()));
}
