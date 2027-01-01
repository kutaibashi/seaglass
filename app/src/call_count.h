#pragma once

#include <QList>
#include <QObject>
#include <QString>
#include <QtQml/qqmlregistration.h>

#include "bridge/src/lib.rs.h"

/// How often a conversation called one AI.
struct CallCount
{
    Q_GADGET
    QML_VALUE_TYPE(callCount)
    /// The command that starts it, which its mark goes by.
    Q_PROPERTY(QString assistant MEMBER assistant)
    Q_PROPERTY(QString name MEMBER name)
    Q_PROPERTY(int all MEMBER all)
    Q_PROPERTY(int running MEMBER running)
    /// Those that ended without an answer.
    Q_PROPERTY(int failed MEMBER failed)
    /// All of it: "Codex: 6 calls, 1 running".
    Q_PROPERTY(QString words READ words)

public:
    QString assistant;
    QString name;
    int all = 0;
    int running = 0;
    int failed = 0;

    QString words() const;

    bool operator==(const CallCount &) const = default;
};

/// One for each AI.
QList<CallCount> callCountsOf(const rust::Vec<core::CountData> &counts);

/// "1 call" or "12 calls".
QString callsInWords(int count);

/// How an AI is called in a sentence.
QString shortName(const QString &assistant, const QString &name);
