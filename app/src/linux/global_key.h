#pragma once

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QDBusServiceWatcher>
#include <QObject>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

#include <functional>

/// One key that works wherever the person is. The desktop asks them for it and
/// keeps it (org.freedesktop.portal.GlobalShortcuts); we only suggest one.
class GlobalKey : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(bool wanted READ wanted WRITE setWanted NOTIFY wantedChanged)
    /// What the key does, for the question of the desktop.
    Q_PROPERTY(QString what MEMBER m_what NOTIFY whatChanged)
    /// Such as `LOGO+F12`.
    Q_PROPERTY(QString suggested MEMBER m_suggested NOTIFY whatChanged)

public:
    explicit GlobalKey(QObject *parent = nullptr);
    ~GlobalKey() override;

    bool wanted() const { return m_wanted; }
    void setWanted(bool wanted);

Q_SIGNALS:
    void wantedChanged();
    void whatChanged();
    /// The token lets a window come to the front.
    void pressed(const QString &token);
    /// The desktop gives no key, or the person wanted none.
    void refused();

private Q_SLOTS:
    void answered(uint result, const QVariantMap &answer);
    void activated(const QDBusObjectPath &session, const QString &key, qulonglong time, const QVariantMap &more);

private:
    void begin();
    void end();
    void bind();
    /// Asks the portal. Its answer comes in `answered`.
    void ask(QDBusMessage call, QVariantMap wishes);

    /// One of its own: when it goes, the desktop takes the key back.
    QDBusConnection m_bus;
    /// The desktop forgets the key when its part for this begins anew.
    QDBusServiceWatcher m_again;
    bool m_gone = false;
    bool m_wanted = false;
    QString m_what;
    QString m_suggested;
    QString m_request;
    QString m_session;
    /// What the next answer is for.
    std::function<void(const QVariantMap &)> m_next;
};
