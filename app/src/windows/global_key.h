#pragma once

#include <QAbstractNativeEventFilter>
#include <QObject>
#include <QtQml/qqmlregistration.h>

/// One key that works wherever the person is. Windows gives it to the first
/// program that asks.
class GlobalKey : public QObject, public QAbstractNativeEventFilter
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(bool wanted READ wanted WRITE setWanted NOTIFY wantedChanged)
    /// What the key does. Windows doesn't ask.
    Q_PROPERTY(QString what MEMBER m_what NOTIFY whatChanged)
    /// Such as `LOGO+F12`.
    Q_PROPERTY(QString suggested MEMBER m_suggested NOTIFY whatChanged)

public:
    using QObject::QObject;
    ~GlobalKey() override;

    bool wanted() const { return m_wanted; }
    void setWanted(bool wanted);

    bool nativeEventFilter(const QByteArray &kind, void *message, qintptr *result) override;

Q_SIGNALS:
    void wantedChanged();
    void whatChanged();
    /// The token is for other systems.
    void pressed(const QString &token);
    /// Another program has the key.
    void refused();

private:
    void begin();
    void end();

    bool m_wanted = false;
    bool m_held = false;
    QString m_what;
    QString m_suggested;
};
