#pragma once

#include <QString>

#include <vector>

/// What a session says to a screen reader: what is in sight, in the order it is
/// read, and where the cursor stands in it.
struct Spoken
{
    struct Change
    {
        int at = 0;
        QString removed;
        QString added;
    };

    QString text;
    int cursor = 0;

    /// What to do to the one text to get the other, from the top. Lines that
    /// only moved up are no news.
    static std::vector<Change> changes(const QString &before, const QString &after);
    /// Lets screen readers find the sessions.
    static void install();
};
