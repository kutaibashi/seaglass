#include "starting.h"

#include <cstdio>

QStringList Starting::arguments(int argc, char *argv[])
{
    QStringList words;
    for (int i = 1; i < argc; ++i)
        words += QString::fromLocal8Bit(argv[i]);
    return words;
}

void Starting::say(const QString &words, bool fault)
{
    std::fputs((words.toLocal8Bit() + '\n').constData(), fault ? stderr : stdout);
}

void Starting::prepare(QGuiApplication &)
{
}

QStringList Starting::keepers()
{
    // The last is where Arch has such programs.
    return {QStringLiteral("seaglass-keeper"), QStringLiteral("../libexec/seaglass-keeper"), QStringLiteral("../lib/seaglass/seaglass-keeper")};
}
