#pragma once

#include <QObject>
#include <QString>

#include <functional>

/// The place where Windows keeps secrets of the person (Credential Manager).
class Wallet : public QObject
{
    Q_OBJECT

public:
    using QObject::QObject;

    /// Empty when it isn't there. The answers come later, as on other systems.
    void read(const QString &entry, std::function<void(const QString &)> then);
    void write(const QString &entry, const QString &secret, std::function<void(bool)> then);
    void forget(const QString &entry);
};
