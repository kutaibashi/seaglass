#pragma once

#include <QByteArray>
#include <QDateTime>
#include <QDir>
#include <QString>

#include "rust/cxx.h"

/// Only as long as `utf8` lives.
inline rust::Str toRust(const QByteArray &utf8)
{
    return {utf8.constData(), static_cast<std::size_t>(utf8.size())};
}

inline rust::String toRustString(const QString &text)
{
    const QByteArray utf8 = text.toUtf8();
    return {utf8.constData(), static_cast<std::size_t>(utf8.size())};
}

inline QString toQt(const rust::String &text)
{
    return QString::fromUtf8(text.data(), static_cast<qsizetype>(text.size()));
}

/// A folder or file that the core names, as the rest of the window writes them.
inline QString pathOf(const rust::String &place)
{
    return QDir::fromNativeSeparators(toQt(place));
}

/// When something was, short. Digits stay Western in every language.
inline QString timeOf(std::int64_t seconds)
{
    if (seconds <= 0)
        return {};
    const QDateTime at = QDateTime::fromSecsSinceEpoch(seconds);
    return at.date() == QDate::currentDate() ? at.toString(QStringLiteral("HH:mm")) : at.toString(QStringLiteral("yyyy-MM-dd"));
}

/// A line that is mostly Arabic reads from the right, also if it begins with a
/// Latin word.
inline QString fromItsSide(const QString &text)
{
    qsizetype arabic = 0;
    qsizetype others = 0;
    for (const QChar letter : text) {
        if (letter.isLetter())
            ++(letter.script() == QChar::Script_Arabic ? arabic : others);
    }
    return arabic > others && !text.isRightToLeft() ? QChar(0x200f) + text : text;
}

/// A name or path inside a sentence, so that neither turns the other around.
inline QString isolated(const QString &text)
{
    return QChar(0x2068) + text + QChar(0x2069);
}
