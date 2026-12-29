#include "account_limits.h"

#include <QGuiApplication>
#include <QLocale>
#include <QTime>

#include "words.h"
#include "workspace.h"

namespace {

QTime timeIn(const QString &text)
{
    for (const auto &form : {QStringLiteral("h:mmap"), QStringLiteral("hap")}) {
        if (const QTime time = QLocale::c().toTime(text, form); time.isValid())
            return time;
    }
    return {};
}

} // namespace

class LimitWords
{
    Q_DECLARE_TR_FUNCTIONS(LimitWords)

public:
    static QString of(const QString &name, int used, const QString &resets);
};

QString LimitWords::of(const QString &name, int used, const QString &resets)
{
    const QString all = QStringLiteral("week (all models)");
    const QString which = name == QStringLiteral("session") ? tr("Five hours")
        : name == all                                       ? tr("Week")
        : name.startsWith(QStringLiteral("week ("))         ? tr("Week, %1").arg(isolated(name.sliced(6).chopped(1)))
                                                            : isolated(name);
    const QString share = QString::number(used) + QLatin1Char('%');
    return resets.isEmpty() ? tr("%1: %2 used").arg(which, isolated(share))
                            : tr("%1: %2 used, begins anew: %3").arg(which, isolated(share), isolated(resets));
}

QString resetWords(const QString &told, QDate today)
{
    // The zone is the one of this computer.
    const QString text = told.section(QStringLiteral(" ("), 0, 0);
    const QTime time = timeIn(text.section(QStringLiteral(", "), -1));
    if (!time.isValid())
        return told;
    const QString clock = time.toString(QStringLiteral("HH:mm"));
    if (!text.contains(QStringLiteral(", ")))
        return clock;
    const QString day = text.section(QStringLiteral(", "), 0, -2);
    QDate date;
    // It names no year: this one, or the next in the last days of December.
    for (const int year : {today.year(), today.year() + 1}) {
        date = QLocale::c().toDate(day + QLatin1Char(' ') + QString::number(year), QStringLiteral("MMM d yyyy"));
        if (date.isValid() && date >= today)
            break;
    }
    if (!date.isValid())
        return told;
    const QLocale language(QGuiApplication::isRightToLeft() ? QLocale::Arabic : QLocale::English);
    return date == today ? clock : language.dayName(date.dayOfWeek()) + QLatin1Char(' ') + clock;
}

QList<AccountLimits> limitsOf(const rust::Vec<core::LimitData> &limits)
{
    QList<AccountLimits> accounts;
    QString account;
    for (const core::LimitData &limit : limits) {
        const QString its = toQt(limit.account);
        if (accounts.isEmpty() || its != account) {
            account = its;
            accounts += AccountLimits{Workspace::accountName(its), -1, -1, {}};
        }
        AccountLimits &now = accounts.last();
        const QString name = toQt(limit.name);
        if (name == QStringLiteral("session"))
            now.session = limit.used;
        else if (now.week < 0 && name.startsWith(QStringLiteral("week")))
            now.week = limit.used;
        const QString words = LimitWords::of(name, limit.used, resetWords(toQt(limit.resets), QDate::currentDate()));
        now.words += now.words.isEmpty() ? words : QLatin1Char('\n') + words;
    }
    return accounts;
}
