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

QString programOf(const QString &assistant)
{
    return shortName(assistant, toQt(core::assistant_name(toRust(assistant.toUtf8()))));
}

} // namespace

class LimitWords
{
    Q_DECLARE_TR_FUNCTIONS(LimitWords)

public:
    static QString of(const QString &name, int used, const QString &resets);
    /// How old the numbers are of a program that isn't asked.
    static QString asOf(const QString &when, const QString &program);
};

QString LimitWords::of(const QString &name, int used, const QString &resets)
{
    const QString all = QStringLiteral("week (all models)");
    const QString which = name == QStringLiteral("session") ? tr("Five hours")
        : name == all || name == QStringLiteral("week")     ? tr("Week")
        : name.startsWith(QStringLiteral("week ("))         ? tr("Week, %1").arg(isolated(name.sliced(6).chopped(1)))
                                                            : isolated(name);
    const QString share = QString::number(used) + QLatin1Char('%');
    return resets.isEmpty() ? tr("%1: %2 used").arg(which, isolated(share))
                            : tr("%1: %2 used, begins anew: %3").arg(which, isolated(share), isolated(resets));
}

QString LimitWords::asOf(const QString &when, const QString &program)
{
    return tr("As of %1, when %2 last answered").arg(isolated(when), isolated(program));
}

QString momentWords(const QDateTime &moment, QDate today)
{
    const QString clock = moment.toString(QStringLiteral("HH:mm"));
    const QDate date = moment.date();
    if (date == today)
        return clock;
    const QLocale language(QGuiApplication::isRightToLeft() ? QLocale::Arabic : QLocale::English);
    // A week away, the day has the same name as today.
    const QString day = qAbs(today.daysTo(date)) < 7 ? language.dayName(date.dayOfWeek())
                                                     : QString::number(date.day()) + QLatin1Char(' ') + language.monthName(date.month());
    return day + QLatin1Char(' ') + clock;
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
    return momentWords(QDateTime(date, time), today);
}

QList<AccountLimits> limitsOf(const rust::Vec<core::LimitData> &limits)
{
    const QDate today = QDate::currentDate();
    const auto moment = [&](qint64 seconds) { return momentWords(QDateTime::fromSecsSinceEpoch(seconds), today); };
    QList<AccountLimits> accounts;
    qint64 told = 0;
    const auto finish = [&] {
        if (told > 0)
            accounts.last().words += QLatin1Char('\n') + LimitWords::asOf(moment(told), programOf(accounts.constLast().assistant));
    };
    for (const core::LimitData &limit : limits) {
        const QString assistant = toQt(limit.assistant);
        const QString account = Workspace::accountName(toQt(limit.account), assistant);
        if (accounts.isEmpty() || accounts.constLast().assistant != assistant || accounts.constLast().account != account) {
            if (!accounts.isEmpty())
                finish();
            accounts += AccountLimits{assistant, account, account, -1, -1, {}};
            told = limit.told;
        }
        AccountLimits &now = accounts.last();
        const QString name = toQt(limit.name);
        if (name == QStringLiteral("session"))
            now.session = limit.used;
        else if (now.week < 0 && name.startsWith(QStringLiteral("week")))
            now.week = limit.used;
        const QString anew = limit.renews > 0 ? moment(limit.renews) : resetWords(toQt(limit.resets), today);
        const QString words = LimitWords::of(name, limit.used, anew);
        now.words += now.words.isEmpty() ? words : QLatin1Char('\n') + words;
    }
    if (!accounts.isEmpty())
        finish();
    // Claude alone needs no name.
    const bool several = accounts.size() > 1;
    for (AccountLimits &one : accounts) {
        if (one.name.isEmpty() && (several || one.assistant != QStringLiteral("claude")))
            one.name = programOf(one.assistant);
    }
    return accounts;
}
