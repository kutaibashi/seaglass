#pragma once

#include <QObject>
#include <QString>
#include <QtQml/qqmlregistration.h>

#include "call_count.h"
#include "talk.h"

/// A conversation that is not open now.
struct Earlier
{
    Q_GADGET
    QML_VALUE_TYPE(earlier)
    Q_PROPERTY(Talk talk MEMBER talk)
    Q_PROPERTY(QString title MEMBER title)
    /// How long ago somebody said something there, in words.
    Q_PROPERTY(QString since MEMBER since)
    /// That of the project it belongs to, or 0.
    Q_PROPERTY(int colour MEMBER colour)
    /// Whom it called.
    Q_PROPERTY(QList<CallCount> calls MEMBER calls)

public:
    Talk talk;
    QString title;
    QString since;
    int colour = 0;
    QList<CallCount> calls;

    bool operator==(const Earlier &) const = default;
};
