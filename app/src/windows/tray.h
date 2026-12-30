#pragma once

#include <QObject>
#include <QtQml/qqmlregistration.h>

/// The sign beside the clock.
class Tray : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(bool shown READ shown WRITE setShown NOTIFY shownChanged)
    /// Who waits for the person, or empty.
    Q_PROPERTY(QString waits READ waits WRITE setWaits NOTIFY waitsChanged)

public:
    explicit Tray(QObject *parent = nullptr);
    ~Tray() override;

    bool shown() const { return m_shown; }
    void setShown(bool shown);
    QString waits() const { return m_waits; }
    void setWaits(const QString &waits);

    /// What Windows tells the window behind the sign. For no one else.
    void told(quint32 message, qintptr what);

Q_SIGNALS:
    void shownChanged();
    void waitsChanged();
    /// The person clicked it. The token is for other systems.
    void clicked(const QString &token);

private:
    /// Puts it there, or changes it.
    void put(bool anew);

    /// Windows speaks only to windows. Nobody sees this one.
    void *m_window = nullptr;
    void *m_icon = nullptr;
    bool m_shown = false;
    QString m_waits;
};
