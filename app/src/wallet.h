#pragma once

#include <QObject>
#include <QString>

#include <functional>

/// The place where the desktop keeps secrets. The person opens it, and may say
/// no.
class Wallet : public QObject
{
    Q_OBJECT

public:
    using QObject::QObject;

    /// Empty when it isn't there, or the wallet stayed shut.
    void read(const QString &entry, std::function<void(const QString &)> then);
    void write(const QString &entry, const QString &secret, std::function<void(bool)> then);
    void forget(const QString &entry);

private:
    /// With a handle, or with -1.
    void open(std::function<void(int)> then);
};
