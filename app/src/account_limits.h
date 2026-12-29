#pragma once

#include <QDate>
#include <QList>
#include <QObject>
#include <QString>
#include <QtQml/qqmlregistration.h>

#include "bridge/src/lib.rs.h"
#include "rust/cxx.h"

/// How much of its limits an account of Claude Code has used, in percent.
struct AccountLimits
{
    Q_GADGET
    QML_VALUE_TYPE(accountLimits)
    /// Empty where there is only one.
    Q_PROPERTY(QString name MEMBER name)
    /// Of the five hours, or -1.
    Q_PROPERTY(int session MEMBER session)
    /// Of the week, or -1.
    Q_PROPERTY(int week MEMBER week)
    /// All of it, with the times.
    Q_PROPERTY(QString words MEMBER words)

public:
    QString name;
    int session = -1;
    int week = -1;
    QString words;

    bool operator==(const AccountLimits &) const = default;
};

/// One for each account.
QList<AccountLimits> limitsOf(const rust::Vec<core::LimitData> &limits);

/// When a limit begins anew, from Claude Code's words for it: the time, and the
/// day unless that is today.
QString resetWords(const QString &told, QDate today);
