#pragma once

#include <QLocale>
#include <QStringList>

#include <optional>

class QCoreApplication;
class QGuiApplication;

/// Gives the window its letters, and its words and direction as in the
/// language of the system.
void prepareInterface(QGuiApplication &app, const QLocale &system);

/// Only the words, for a start without a window.
void prepareWords(QCoreApplication &app, const QLocale &system);

/// Takes the words and the direction of a language, or those of the system.
/// Returns whether they are others now.
bool speak(std::optional<QLocale::Language> chosen);

/// The first language of a list that has words here. Without one, English.
QLocale::Language firstKnown(const QStringList &languages);

/// What stands in the code, in Arabic, whatever the window speaks.
QString inArabic(const char *context, const char *words);

/// The fonts for Arabic text, the chosen one first.
QStringList arabicFamilies(bool naskh);
