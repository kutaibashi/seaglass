#pragma once

#include <QStringList>

class QGuiApplication;

/// What every system does its own way when the program starts.
namespace Starting
{

/// What stands behind the name of the program.
QStringList arguments(int argc, char *argv[]);
/// Says something where the program was started, as a fault or not.
void say(const QString &words, bool fault);
/// Before the first window: the letters and signs that the system lacks.
void prepare(QGuiApplication &app);
/// Where the program that keeps sessions may be, seen from this one.
QStringList keepers();

} // namespace Starting
