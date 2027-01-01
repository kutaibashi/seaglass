#include "call_count.h"

#include <QCoreApplication>
#include <QStringList>

#include "words.h"

QString callsInWords(int count)
{
    return count == 1 ? QCoreApplication::translate("Calls", "1 call")
                      : QCoreApplication::translate("Calls", "%n calls", nullptr, count);
}

QString shortName(const QString &assistant, const QString &name)
{
    return assistant == QStringLiteral("claude") ? QStringLiteral("Claude") : name;
}

QString CallCount::words() const
{
    QStringList parts{callsInWords(all)};
    if (running > 0)
        parts += QCoreApplication::translate("Calls", "%n running", nullptr, running);
    if (failed > 0)
        parts += QCoreApplication::translate("Calls", "%n failed", nullptr, failed);
    const QString told = parts.join(QCoreApplication::translate("Calls", ", "));
    return QCoreApplication::translate("Calls", "%1: %2").arg(isolated(name), told);
}

QList<CallCount> callCountsOf(const rust::Vec<core::CountData> &counts)
{
    QList<CallCount> found;
    for (const core::CountData &count : counts) {
        const QString assistant = toQt(count.assistant);
        found += {assistant, shortName(assistant, toQt(count.name)), static_cast<int>(count.all),
                  static_cast<int>(count.running), static_cast<int>(count.failed)};
    }
    return found;
}
