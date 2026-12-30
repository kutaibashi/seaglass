#pragma once

#include <QDBusConnection>
#include <QDBusObjectPath>
#include <QDBusServiceWatcher>
#include <QObject>
#include <QtQml/qqmlregistration.h>

/// A picture in one of the sizes the desktop may want. We only name icons.
struct TrayPicture
{
    int width = 0;
    int height = 0;
    QByteArray pixels;
};

/// What the desktop shows when the mouse rests on the sign.
struct TrayTip
{
    QString icon;
    QList<TrayPicture> pictures;
    QString head;
    QString text;
};

/// The sign among those of other programs, as KDE and others show them
/// (org.kde.StatusNotifierItem).
class Tray : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_CLASSINFO("D-Bus Interface", "org.kde.StatusNotifierItem")
    Q_PROPERTY(bool shown READ shown WRITE setShown NOTIFY shownChanged)
    /// Who waits for the person, or empty.
    Q_PROPERTY(QString waits READ waits WRITE setWaits NOTIFY waitsChanged)
    // The desktop reads these.
    Q_PROPERTY(QString Category READ category CONSTANT SCRIPTABLE true)
    Q_PROPERTY(QString Id READ id CONSTANT SCRIPTABLE true)
    Q_PROPERTY(QString Title READ title CONSTANT SCRIPTABLE true)
    Q_PROPERTY(QString Status READ status NOTIFY waitsChanged SCRIPTABLE true)
    Q_PROPERTY(QString IconName READ icon CONSTANT SCRIPTABLE true)
    Q_PROPERTY(QString AttentionIconName READ icon CONSTANT SCRIPTABLE true)
    Q_PROPERTY(QString OverlayIconName READ overlay NOTIFY waitsChanged SCRIPTABLE true)
    Q_PROPERTY(TrayTip ToolTip READ tip NOTIFY waitsChanged SCRIPTABLE true)
    Q_PROPERTY(bool ItemIsMenu READ isMenu CONSTANT SCRIPTABLE true)

public:
    explicit Tray(QObject *parent = nullptr);
    ~Tray() override;

    bool shown() const { return m_shown; }
    void setShown(bool shown);
    QString waits() const { return m_waits; }
    void setWaits(const QString &waits);

    QString category() const { return QStringLiteral("ApplicationStatus"); }
    QString id() const { return QStringLiteral("seaglass"); }
    QString title() const { return QStringLiteral("Seaglass"); }
    QString icon() const { return QStringLiteral("seaglass"); }
    QString overlay() const { return m_waits.isEmpty() ? QString() : QStringLiteral("emblem-important"); }
    QString status() const { return m_waits.isEmpty() ? QStringLiteral("Active") : QStringLiteral("NeedsAttention"); }
    TrayTip tip() const;
    bool isMenu() const { return false; }

public Q_SLOTS:
    Q_SCRIPTABLE void ProvideXdgActivationToken(const QString &token) { m_token = token; }
    Q_SCRIPTABLE void Activate(int x, int y);
    Q_SCRIPTABLE void SecondaryActivate(int x, int y) { Activate(x, y); }
    Q_SCRIPTABLE void ContextMenu(int x, int y) { Activate(x, y); }
    Q_SCRIPTABLE void Scroll(int, const QString &) {}

Q_SIGNALS:
    void shownChanged();
    void waitsChanged();
    /// The person clicked it. The token lets the window come to the front.
    void clicked(const QString &token);
    Q_SCRIPTABLE void NewStatus(const QString &status);
    Q_SCRIPTABLE void NewToolTip();
    Q_SCRIPTABLE void NewOverlayIcon();

private:
    void announce();

    /// One of its own, so that taking the sign away leaves the rest alone.
    QDBusConnection m_bus;
    QDBusServiceWatcher m_desktop;
    bool m_shown = false;
    QString m_waits;
    QString m_token;
};
