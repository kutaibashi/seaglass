#pragma once

#include <QDBusConnection>
#include <QDBusContext>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QUrl>

/// The desktop's window for choosing a folder, made up.
class Portal : public QObject, protected QDBusContext
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.portal.FileChooser")

public:
    QString folder;
    QVariantMap wishes;

public Q_SLOTS:
    Q_SCRIPTABLE QDBusObjectPath SaveFile(const QString &parent, const QString &title, const QVariantMap &options)
    {
        return OpenFile(parent, title, options);
    }
    Q_SCRIPTABLE QDBusObjectPath OpenFile(const QString &, const QString &, const QVariantMap &options)
    {
        wishes = options;
        QString who = message().service().mid(1);
        who.replace(u'.', u'_');
        const QString path = QStringLiteral("/org/freedesktop/portal/desktop/request/%1/%2")
                                 .arg(who, options.value(QStringLiteral("handle_token")).toString());
        QDBusMessage answer = QDBusMessage::createSignal(path, QStringLiteral("org.freedesktop.portal.Request"),
                                                         QStringLiteral("Response"));
        const QStringList places{QUrl::fromLocalFile(folder).toString(QUrl::FullyEncoded)};
        answer << (folder.isEmpty() ? 1U : 0U) << QVariantMap{{QStringLiteral("uris"), places}};
        connection().send(answer);
        return QDBusObjectPath(path);
    }
};
